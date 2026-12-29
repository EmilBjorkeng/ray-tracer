use glam::DVec3;

use crate::geometry::Aabb;
use crate::ray::Ray;
use crate::debug::DebugDraw;

const LEAF_SIZE: usize = 4;
const STACK_SIZE: usize = 64;

const DEBUG_COLOURS: [u32; 6] = [0xFF4040, 0xFFA020, 0xFFFF40, 0x40FF40, 0x40C0FF, 0xC060FF];

#[derive(Debug, Clone, Copy)]
enum Kind {
    Leaf { start: u32, count: u32 },
    Interior { left: u32, right: u32 },
}

#[derive(Debug, Clone, Copy)]
struct Node {
    bounds: Aabb,
    kind: Kind,
}

#[derive(Debug, Clone)]
pub struct Bvh {
    nodes: Vec<Node>,
    indices: Vec<u32>,
}

impl Bvh {
    pub fn build(prim_bounds: &[Aabb]) -> Self {
        assert!(!prim_bounds.is_empty(), "cannot build a BVH with no primitives");

        let centroids: Vec<DVec3> = prim_bounds.iter().map(|b| (b.min + b.max) * 0.5).collect();
        let mut indices: Vec<u32> = (0..prim_bounds.len() as u32).collect();
        let mut nodes = Vec::with_capacity(2 * prim_bounds.len() / LEAF_SIZE + 1);

        build_node(&mut nodes, prim_bounds, &centroids, &mut indices, 0, prim_bounds.len());
        Self { nodes, indices }
    }

    pub fn bounds(&self) -> Aabb {
        self.nodes[0].bounds
    }

    pub fn intersect<H>(&self, ray: &Ray, t_min: f64, t_max: f64, mut test: impl FnMut(usize, f64) -> Option<(f64, H)>) -> Option<(f64, H)> {
        let inv_dir = ray.direction.recip();
        let mut closest = t_max;
        let mut best = None;

        let mut stack = [0u32; STACK_SIZE];
        let mut sp = 1;

        while sp > 0 {
            sp -= 1;
            let node = &self.nodes[stack[sp] as usize];
            if !hit_box(&node.bounds, ray.origin, inv_dir, t_min, closest) {
                continue;
            }
            match node.kind {
                Kind::Leaf { start, count } => {
                    for &i in &self.indices[start as usize..(start + count) as usize] {
                        if let Some((t, data)) = test(i as usize, closest) {
                            closest = t;
                            best = Some((t, data));
                        }
                    }
                }
                Kind::Interior { left, right } => {
                    stack[sp] = left;
                    stack[sp + 1] = right;
                    sp += 2;
                }
            }
        }
        best
    }

    pub fn closest<P>(&self, p: DVec3, mut test: impl FnMut(usize) -> (f64, P)) -> Option<(f64, P)> {
        let mut best_d2 = f64::INFINITY;
        let mut best = None;

        let mut stack = [0u32; STACK_SIZE];
        let mut sp = 1;

        while sp > 0 {
            sp -= 1;
            let node = &self.nodes[stack[sp] as usize];
            let d = (node.bounds.min - p).max(DVec3::ZERO).max(p - node.bounds.max);
            if d.length_squared() >= best_d2 {
                continue;
            }
            match node.kind {
                Kind::Leaf { start, count } => {
                    for &i in &self.indices[start as usize..(start + count) as usize] {
                        let (d2, data) = test(i as usize);
                        if d2 < best_d2 {
                            best_d2 = d2;
                            best = Some((d2, data));
                        }
                    }
                }
                Kind::Interior { left, right } => {
                    stack[sp] = left;
                    stack[sp + 1] = right;
                    sp += 2;
                }
            }
        }
        best
    }

    pub fn any_hit(&self, ray: &Ray, t_min: f64, t_max: f64, mut test: impl FnMut(usize) -> bool) -> bool {
        let inv_dir = ray.direction.recip();
        let mut stack = [0u32; STACK_SIZE];
        let mut sp = 1;

        while sp > 0 {
            sp -= 1;
            let node = &self.nodes[stack[sp] as usize];
            if !hit_box(&node.bounds, ray.origin, inv_dir, t_min, t_max) {
                continue;
            }
            match node.kind {
                Kind::Leaf { start, count } => {
                    for &i in &self.indices[start as usize..(start + count) as usize] {
                        if test(i as usize) {
                            return true;
                        }
                    }
                }
                Kind::Interior { left, right } => {
                    stack[sp] = left;
                    stack[sp + 1] = right;
                    sp += 2;
                }
            }
        }
        false
    }

    pub fn for_each_overlap(&self, query: &Aabb, mut visit: impl FnMut(usize)) {
        let mut stack = [0u32; STACK_SIZE];
        let mut sp = 1;

        while sp > 0 {
            sp -= 1;
            let node = &self.nodes[stack[sp] as usize];
            if !node.bounds.overlaps(query) {
                continue;
            }
            match node.kind {
                Kind::Leaf { start, count } => {
                    for &i in &self.indices[start as usize..(start + count) as usize] {
                        visit(i as usize);
                    }
                }
                Kind::Interior { left, right } => {
                    stack[sp] = left;
                    stack[sp + 1] = right;
                    sp += 2;
                }
            }
        }
    }

    pub fn draw_debug(&self, debug: &mut DebugDraw) {
        let mut stack = vec![(0u32, 0usize)];

        while let Some((idx, depth)) = stack.pop() {
            let node = &self.nodes[idx as usize];
            draw_box(debug, &node.bounds, DEBUG_COLOURS[depth % DEBUG_COLOURS.len()]);

            if let Kind::Interior { left, right } = node.kind {
                stack.push((left, depth + 1));
                stack.push((right, depth + 1));
            }
        }
    }
}

fn build_node(nodes: &mut Vec<Node>, prim_bounds: &[Aabb], centroids: &[DVec3], indices: &mut [u32], start: usize, end: usize) -> u32 {
    let empty = (DVec3::splat(f64::INFINITY), DVec3::splat(f64::NEG_INFINITY));
    let grow = |(lo, hi): (DVec3, DVec3), i: u32| {
        let b = &prim_bounds[i as usize];
        (lo.min(b.min), hi.max(b.max))
    };
    let area = |(lo, hi): (DVec3, DVec3)| {
        let d = hi - lo;
        d.x * d.y + d.y * d.z + d.z * d.x
    };

    let (min, max) = indices[start..end].iter().fold(empty, |b, &i| grow(b, i));
    let idx = nodes.len() as u32;
    nodes.push(Node {
        bounds: Aabb { min, max },
        kind: Kind::Leaf { start: start as u32, count: (end - start) as u32 },
    });

    let n = end - start;
    if n <= LEAF_SIZE {
        return idx;
    }

    let sort = |slice: &mut [u32], axis: usize| {
        slice.sort_unstable_by(|&a, &b| {
            centroids[a as usize][axis]
                .total_cmp(&centroids[b as usize][axis])
                .then(a.cmp(&b))
        });
    };

    let mut best_cost = f64::INFINITY;
    let mut best_axis = 0;
    let mut best_left = n / 2;
    let mut right_area = vec![0.0; n];

    for axis in 0..3 {
        let slice = &mut indices[start..end];
        sort(slice, axis);

        let mut b = empty;
        for i in (1..n).rev() {
            b = grow(b, slice[i]);
            right_area[i] = area(b);
        }

        let mut b = empty;
        for i in 1..n {
            b = grow(b, slice[i - 1]);
            let cost = area(b) * i as f64 + right_area[i] * (n - i) as f64;
            if cost < best_cost {
                best_cost = cost;
                best_axis = axis;
                best_left = i;
            }
        }
    }

    sort(&mut indices[start..end], best_axis);
    let mid = start + best_left;

    let left = build_node(nodes, prim_bounds, centroids, indices, start, mid);
    let right = build_node(nodes, prim_bounds, centroids, indices, mid, end);
    nodes[idx as usize].kind = Kind::Interior { left, right };
    idx
}

pub fn hit_box(b: &Aabb, origin: DVec3, inv_dir: DVec3, t_min: f64, t_max: f64) -> bool {
    let t0 = (b.min - origin) * inv_dir;
    let t1 = (b.max - origin) * inv_dir;
    let near = t0.min(t1).max_element().max(t_min);
    let far = t0.max(t1).min_element().min(t_max);
    near <= far
}

fn draw_box(debug: &mut DebugDraw, b: &Aabb, colour: u32) {
    let corner = |i: u32| DVec3::new(
        if i & 1 == 0 { b.min.x } else { b.max.x },
        if i & 2 == 0 { b.min.y } else { b.max.y },
        if i & 4 == 0 { b.min.z } else { b.max.z },
    );
    for i in 0..8 {
        for bit in [1, 2, 4] {
            if i & bit == 0 {
                debug.line(corner(i), corner(i | bit), colour);
            }
        }
    }
}