use glam::{DVec2, DVec3, IVec2};
use std::cmp::Ordering;
use std::collections::{BinaryHeap, VecDeque};
use std::ops::Range;

use crate::ray::Ray;
use crate::physics::{self, Capsule, MAX_SLOPE_COS};
use crate::scene::{Scene, EPS};
use crate::debug::DebugDraw;

const GRID_SPACING: f64 = 0.5;
const GROUND_CLEARANCE: f64 = 0.05;
const MAX_DROP: f64 = 1.8;
const SNAP_RADIUS: i32 = 3;
const SQRT2: f64 = std::f64::consts::SQRT_2;
const DIRS: [(i32, i32); 8] = [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)];

const STRAYED_RADIUS: f64 = 2.0;
const STRAYED_HEIGHT: f64 = 1.0;
const ARRIVE_RADIUS: f64 = 0.25;
const SLOW_RADIUS: f64 = 1.0;

struct Node {
    pos: DVec3,
    cell: IVec2,
    cos_slope: f64,
}

pub struct Pathfinder {
    min: DVec2,
    size: IVec2,
    step_height: f64,
    nodes: Vec<Node>,
    column_start: Vec<usize>,
}

impl Pathfinder {
    pub fn build(scene: &Scene, min: DVec2, max: DVec2, capsule: &Capsule) -> Self {
        let top = scene.static_bvh.as_ref()
            .map_or(f64::NEG_INFINITY, |bvh| bvh.bounds().max.y + 1.0);
        let size = ((max - min) / GRID_SPACING).ceil().as_ivec2();

        let mut nodes = Vec::new();
        let mut column_start = Vec::new();

        for cell_z in 0..size.y {
            for cell_x in 0..size.x {
                column_start.push(nodes.len());
                let cell = IVec2::new(cell_x, cell_z);
                let xz = min + (cell.as_dvec2() + 0.5) * GRID_SPACING;
                for (y, cos_slope) in surfaces_at(scene, xz, top) {
                    let lift = capsule.radius * (1.0 / cos_slope - 1.0) + GROUND_CLEARANCE;
                    let pos = DVec3::new(xz.x, y + lift, xz.y);

                    let mut blocked = false;
                    if let Some(bvh) = &scene.static_bvh {
                        bvh.for_each_overlap(&capsule.bounds(pos), |i| {
                            blocked = blocked
                                || physics::capsule_overlap(capsule, pos, &scene.static_objects[i]).is_some();
                        });
                    }

                    if !blocked {
                        nodes.push(Node { pos: DVec3::new(xz.x, y, xz.y), cell, cos_slope });
                    }
                }
            }
        }
        column_start.push(nodes.len());

        Pathfinder {
            min,
            size,
            step_height: capsule.radius * (1.0 - MAX_SLOPE_COS),
            nodes,
            column_start,
        }
    }

    pub fn node_positions(&self) -> impl ExactSizeIterator<Item = DVec3> + '_ {
        self.nodes.iter().map(|node| node.pos)
    }

    pub fn node_pos(&self, node: usize) -> DVec3 {
        self.nodes[node].pos
    }

    fn cell_of(&self, p: DVec3) -> IVec2 {
        ((DVec2::new(p.x, p.z) - self.min) / GRID_SPACING).floor().as_ivec2()
    }
    fn column(&self, c: IVec2) -> Range<usize> {
        if c.x < 0 || c.y < 0 || c.x >= self.size.x || c.y >= self.size.y {
            return 0..0;
        }

        let i: usize = (c.y * self.size.x + c.x) as usize;
        self.column_start[i]..self.column_start[i + 1]
    }

    fn can_move(&self, a: usize, b: usize) -> bool {
        let na = &self.nodes[a];
        let nb = &self.nodes[b];

        let rise = nb.pos.y - na.pos.y;
        let run = DVec2::new(nb.pos.x - na.pos.x, nb.pos.z - na.pos.z).length();
        let cos = na.cos_slope.min(nb.cos_slope);
        let tan = (1.0 - cos * cos).max(0.0).sqrt() / cos;
        let allowed = self.step_height + run * tan;

        (rise <= allowed) && -rise <= MAX_DROP.max(allowed)
    }
    fn step_to(&self, from: usize, c: IVec2) -> Option<usize> {
        let node_from = &self.nodes[from];

        let mut best: Option<(usize, f64)> = None;
        for i in self.column(c) {
            if self.can_move(from, i) {
                let height = (self.nodes[i].pos.y - node_from.pos.y).abs();
                if best.is_none_or(|(_, h)| height < h) {
                    best = Some((i, height));
                }
            }
        }

        best.map(|(i, _)| i)
    }
    fn neighbours(&self, idx: usize) -> Vec<(usize, f64)> {
        let c = self.nodes[idx].cell;
        let mut result = Vec::new();

        for &(dx, dz) in DIRS.iter() {
            let Some(next) = self.step_to(idx, c + IVec2::new(dx, dz)) else {
                continue;
            };
            let diagonal = dx != 0 && dz != 0;
            if diagonal
                && (self.step_to(idx, c + IVec2::new(dx, 0)).is_none()
                    || self.step_to(idx, c + IVec2::new(0, dz)).is_none())
            {
                continue;
            }
            let cost = if diagonal { GRID_SPACING * SQRT2 } else { GRID_SPACING };
            result.push((next, cost));
        }
        result
    }

    // Searching
    pub fn node_near(&self, p: DVec3) -> Option<usize> {
        let c = self.cell_of(p);
        for r in 0..=SNAP_RADIUS {
            let mut best = None;
            let mut best_d = f64::INFINITY;
            for dz in -r..=r {
                for dx in -r..=r {
                    if dx.abs() != r && dz.abs() != r {
                        continue;
                    }
                    for n in self.column(c + IVec2::new(dx, dz)) {
                        let d = self.nodes[n].pos - p;
                        if d.y > 0.5 {
                            continue;
                        }
                        if d.length_squared() < best_d {
                            best_d = d.length_squared();
                            best = Some(n);
                        }
                    }
                }
            }
            if best.is_some() {
                return best;
            }
        }
        None
    }
    fn heuristic(&self, node: usize, goal: DVec3) -> f64 {
        let p = self.nodes[node].pos;
        let dx = (p.x - goal.x).abs();
        let dz = (p.z - goal.z).abs();
        (dx + dz) + (SQRT2 - 2.0) * dx.min(dz)
    }

    pub fn find_path(&self, from: DVec3, to: DVec3, extra_cost: impl Fn(usize) -> f64) -> Option<Vec<DVec3>> {
        let start = self.node_near(from)?;
        let goal = self.node_near(to)?;
        let goal_pos = self.nodes[goal].pos;

        let n = self.nodes.len();
        let mut g = vec![f64::INFINITY; n];
        let mut came_from = vec![usize::MAX; n];
        let mut closed = vec![false; n];
        let mut open = BinaryHeap::new();

        g[start] = 0.0;
        open.push(Open { f: self.heuristic(start, goal_pos), idx: start });

        while let Some(Open { idx, .. }) = open.pop() {
            if idx == goal {
                break;
            }
            if closed[idx] {
                continue;
            }
            closed[idx] = true;

            for (next, cost) in self.neighbours(idx) {
                let ng = g[idx] + cost * (1.0 + extra_cost(next));
                if ng < g[next] {
                    g[next] = ng;
                    came_from[next] = idx;
                    open.push(Open { f: ng + self.heuristic(next, goal_pos), idx: next });
                }
            }
        }

        if g[goal].is_infinite() {
            return None;
        }

        let mut path = vec![self.nodes[goal].pos];
        let mut cur = goal;
        while cur != start {
            cur = came_from[cur];
            path.push(self.nodes[cur].pos);
        }
        path.reverse();
        Some(path)
    }

    pub fn reachable_from(&self, from: DVec3) -> Vec<DVec3> {
        let Some(start) = self.node_near(from) else {
            return Vec::new();
        };
        let mut seen = vec![false; self.nodes.len()];
        let mut queue = VecDeque::from([start]);
        seen[start] = true;
        let mut out = Vec::new();

        while let Some(i) = queue.pop_front() {
            out.push(self.nodes[i].pos);
            for (next, _) in self.neighbours(i) {
                if !seen[next] {
                    seen[next] = true;
                    queue.push_back(next);
                }
            }
        }
        out
    }

    pub fn travel_costs(&self, from: DVec3, extra_cost: impl Fn(usize) -> f64) -> Vec<(usize, f64)> {
        let Some(start) = self.node_near(from) else {
            return Vec::new();
        };
        let n = self.nodes.len();
        let mut g = vec![f64::INFINITY; n];
        let mut closed = vec![false; n];
        let mut open = BinaryHeap::new();
        let mut out = Vec::new();

        g[start] = 0.0;
        open.push(Open { f: 0.0, idx: start });

        while let Some(Open { idx, .. }) = open.pop() {
            if closed[idx] {
                continue;
            }
            closed[idx] = true;
            out.push((idx, g[idx]));

            for (next, cost) in self.neighbours(idx) {
                let ng = g[idx] + cost * (1.0 + extra_cost(next));
                if ng < g[next] {
                    g[next] = ng;
                    open.push(Open { f: ng, idx: next });
                }
            }
        }
        out
    }

    // Debug
    pub fn draw_node_debug(&self, debug: &mut DebugDraw) {
        for node in &self.nodes {
            debug.point(node.pos + DVec3::Y * 0.05, 0x00FF00);
        }
    }
    pub fn draw_edge_debug(&self, debug: &mut DebugDraw, centre: DVec3, radius: f64) {
        let lift = DVec3::Y * 0.05;
        for (i, node) in self.nodes.iter().enumerate() {
            if node.pos.distance_squared(centre) > radius * radius {
                continue;
            }
            for (next, _) in self.neighbours(i) {
                let two_way = self.neighbours(next).into_iter().any(|(back, _)| back == i);
                let colour = if two_way { 0x00AAFF } else { 0xFF8800 };
                let mid = (node.pos + self.nodes[next].pos) * 0.5;
                debug.line(node.pos + lift, mid + lift, colour);
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PathStatus {
    NoPath,
    Following,
    Strayed,
    Arrived,
}

#[derive(Default)]
pub struct PathFollower {
    waypoints: VecDeque<DVec3>,
}

impl PathFollower {
    pub fn set_path(&mut self, path: Vec<DVec3>) {
        self.waypoints = path.into();
    }

    pub fn clear(&mut self) {
        self.waypoints.clear();
    }

    pub fn next_waypoint(&self) -> Option<DVec3> {
        self.waypoints.front().copied()
    }

    pub fn waypoints(&self) -> impl Iterator<Item = &DVec3> {
        self.waypoints.iter()
    }

    pub fn status(&self, pos: DVec3) -> PathStatus {
        let Some(&next) = self.waypoints.front() else {
            return PathStatus::NoPath;
        };
        let dist = flat(next - pos).length();
        if dist > STRAYED_RADIUS || next.y - pos.y > STRAYED_HEIGHT {
            PathStatus::Strayed
        } else if self.waypoints.len() == 1 && dist < ARRIVE_RADIUS {
            PathStatus::Arrived
        } else {
            PathStatus::Following
        }
    }

    pub fn steer(&mut self, pos: DVec3) -> DVec3 {
        while self.waypoints.len() > 1 {
            let reached = flat(self.waypoints[0] - pos).length() < ARRIVE_RADIUS;
            let past = flat(self.waypoints[1] - pos).length() < flat(self.waypoints[1] - self.waypoints[0]).length();
            if reached || past {
                self.waypoints.pop_front();
            } else {
                break;
            }
        }

        let Some(&target) = self.waypoints.front() else {
            return DVec3::ZERO;
        };
        let to = flat(target - pos);
        let dist = to.length();
        if self.waypoints.len() == 1 {
            if dist < ARRIVE_RADIUS {
                return DVec3::ZERO;
            }
            return to / dist * (dist / SLOW_RADIUS).min(1.0);
        }
        to / dist
    }
}

fn surfaces_at(scene: &Scene, xz: DVec2, top: f64) -> Vec<(f64, f64)> {
    let xz = xz + DVec2::new(1.1e-4, 1.7e-4);
    let direction = -DVec3::Y;

    let mut found = Vec::new();
    let mut start_y = top;

    loop {
        let origin = DVec3::new(xz.x, start_y, xz.y);
        let Some((hit, _obj)) = scene.closest_hit_filtered(
            &Ray { origin, direction }, EPS,
            f64::INFINITY, |obj| obj.owner.is_some()
        ) else {
            break;
        };

        let y = start_y - hit.t;
        // Stop on NaN, or if we are not moving down
        if !y.is_finite() || y >= start_y {
            break;
        }

        if hit.normal.y >= MAX_SLOPE_COS {
            found.push((y, hit.normal.y));
        }
        start_y = y - 1e-3;
    }

    found.reverse();
    found
}

fn flat(v: DVec3) -> DVec3 {
    DVec3::new(v.x, 0.0, v.z)
}

#[derive(Clone, Copy, PartialEq)]
struct Open {
    f: f64,
    idx: usize,
}

impl Eq for Open {}

impl Ord for Open {
    fn cmp(&self, other: &Self) -> Ordering {
        other.f.total_cmp(&self.f).then_with(|| self.idx.cmp(&other.idx))
    }
}

impl PartialOrd for Open {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
