use glam::DVec3;

use crate::geometry::Aabb;
use crate::ray::Ray;

const LEAF_SIZE: usize = 4;
const STACK_SIZE: usize = 64;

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
}

fn build_node(nodes: &mut Vec<Node>, prim_bounds: &[Aabb], centroids: &[DVec3], indices: &mut [u32], start: usize, end: usize) -> u32 {
    let (min, max) = indices[start..end].iter().fold(
        (DVec3::splat(f64::INFINITY), DVec3::splat(f64::NEG_INFINITY)),
        |(lo, hi), &i| {
            let b = &prim_bounds[i as usize];
            (lo.min(b.min), hi.max(b.max))
        },
    );

    let idx = nodes.len() as u32;
    nodes.push(Node {
        bounds: Aabb { min, max },
        kind: Kind::Leaf { start: start as u32, count: (end - start) as u32 },
    });
    if end - start <= LEAF_SIZE {
        return idx;
    }

    // Median split along the longest axis
    let extent = max - min;
    let axis = if extent.x >= extent.y && extent.x >= extent.z {
        0
    } else if extent.y >= extent.z {
        1
    } else {
        2
    };
    let mid = (start + end) / 2;
    indices[start..end].select_nth_unstable_by(mid - start, |&a, &b| {
        centroids[a as usize][axis].total_cmp(&centroids[b as usize][axis])
    });

    let left = build_node(nodes, prim_bounds, centroids, indices, start, mid);
    let right = build_node(nodes, prim_bounds, centroids, indices, mid, end);
    nodes[idx as usize].kind = Kind::Interior { left, right };
    idx
}

fn hit_box(b: &Aabb, origin: DVec3, inv_dir: DVec3, t_min: f64, t_max: f64) -> bool {
    let t0 = (b.min - origin) * inv_dir;
    let t1 = (b.max - origin) * inv_dir;
    let near = t0.min(t1).max_element().max(t_min);
    let far = t0.max(t1).min_element().min(t_max);
    near <= far
}
