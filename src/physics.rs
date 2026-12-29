use glam::DVec3;

use crate::object::Object;
use crate::geometry::Aabb;
use crate::scene::Scene;

pub const GRAVITY: f64 = 12.0;
pub const FRICTION: f64 = 10.0;
pub const AIR_FRICTION: f64 = 2.0; // Controls air control
pub const MAX_SLOPE_COS: f64 = 0.6427; // 50 deg
pub const MAX_SUBSTEPS: usize = 16;

// Quadratic air resistance
// k = GRAVITY / terminal_speed^2
pub fn apply_drag(velocity: DVec3, k: f64, dt: f64) -> DVec3 {
    velocity / (1.0 + k * velocity.length() * dt)
}

#[derive(Clone, Copy)]
pub struct Capsule {
    pub radius: f64,
    pub height: f64,
}

impl Capsule {
    pub fn bounds(&self, position: DVec3) -> Aabb {
        let r = DVec3::new(self.radius, 0.0, self.radius);
        Aabb {
            min: position - r,
            max: position + r + DVec3::Y * self.height,
        }
    }

    pub fn segment(&self, position: DVec3) -> (DVec3, DVec3) {
        let a = position + DVec3::Y * self.radius;
        let b = position + DVec3::Y * (self.height - self.radius);
        (a, b)
    }
}

pub fn closest_on_segment(a: DVec3, b: DVec3, p: DVec3) -> DVec3 {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0);
    a + ab * t
}

pub fn capsule_contact(a: DVec3, b: DVec3, obj: &Object) -> (DVec3, DVec3) {
    let mut s = (a + b) * 0.5;
    let mut c = obj.closest_point(s);
    for _ in 0..4 {
        s = closest_on_segment(a, b, c);
        c = obj.closest_point(s);
    }
    (s, c)
}

pub fn capsule_overlap(capsule: &Capsule, position: DVec3, obj: &Object) -> Option<(DVec3, DVec3)> {
    if !capsule.bounds(position).overlaps(&obj.bounds()) {
        return None;
    }
    let (a, b) = capsule.segment(position);
    let (s, c) = capsule_contact(a, b, obj);
    if s.distance_squared(c) < capsule.radius * capsule.radius {
        Some((s, c))
    } else {
        None
    }
}

fn resolve_contact(position: &mut DVec3, velocity: &mut DVec3, normal: DVec3, depth: f64, max_slope_cos: f64) -> bool {
    if normal.y > max_slope_cos {
        position.y += depth / normal.y;
        if velocity.y < 0.0 {
            velocity.y = 0.0;
        }
        true
    } else {
        *position += normal * depth;
        let into = velocity.dot(normal);
        if into < 0.0 {
            *velocity -= normal * into;
        }
        false
    }
}

pub fn resolve_collisions(scene: &Scene, capsule: &Capsule, position: &mut DVec3, velocity: &mut DVec3, max_slope_cos: f64, skip: impl Fn(&Object) -> bool) -> bool {
    let mut on_ground = false;

    for _ in 0..4 {
        let mut pushed = false;
        let query = capsule.bounds(*position);

        let mut resolve = |obj: &Object| {
            if skip(obj) {
                return;
            }
            let Some((s, c)) = capsule_overlap(capsule, *position, obj) else {
                return;
            };

            let offset = s - c;
            let dist = offset.length();
            if dist > 1e-9 {
                let normal = offset / dist;
                if resolve_contact(position, velocity, normal, capsule.radius - dist, max_slope_cos) {
                    on_ground = true;
                }
                pushed = true;
            }
        };

        if let Some(bvh) = &scene.static_bvh {
            bvh.for_each_overlap(&query, |i| resolve(&scene.static_objects[i]));
        }
        for group in &scene.dynamic_objects {
            for obj in &group.objects {
                resolve(obj);
            }
        }

        if !pushed {
            break;
        }
    }

    on_ground
}

pub fn push_out_of_capsule(
    a_pos: &mut DVec3,
    a_vel: &mut DVec3,
    a: &Capsule,
    b_pos: DVec3,
    b: &Capsule,
    max_slope_cos: f64,
) -> bool {
    let (a0, a1) = a.segment(*a_pos);
    let (b0, b1) = b.segment(b_pos);
    let (pa, pb) = closest_points_segments(a0, a1, b0, b1);

    let offset = pa - pb;
    let dist = offset.length();
    let min_dist = a.radius + b.radius;
    if dist >= min_dist {
        return false;
    }

    let normal = if dist > 1e-9 { offset / dist } else { DVec3::X };
    resolve_contact(a_pos, a_vel, normal, min_dist - dist, max_slope_cos)
}

pub fn closest_points_segments(p1: DVec3, q1: DVec3, p2: DVec3, q2: DVec3) -> (DVec3, DVec3) {
    const SMALL: f64 = 1e-12;

    let d1 = q1 - p1;
    let d2 = q2 - p2;
    let r = p1 - p2;
    let a = d1.dot(d1);
    let e = d2.dot(d2);
    let f = d2.dot(r);

    if a <= SMALL && e <= SMALL {
        return (p1, p2);
    }

    let (s, t);
    if a <= SMALL {
        s = 0.0;
        t = (f / e).clamp(0.0, 1.0);
    } else {
        let c = d1.dot(r);
        if e <= SMALL {
            t = 0.0;
            s = (-c / a).clamp(0.0, 1.0);
        } else {
            let b = d1.dot(d2);
            let denom = a * e - b * b;

            let mut s_tmp = if denom > SMALL { ((b * f - c * e) / denom).clamp(0.0, 1.0) } else { 0.0 };
            let mut t_tmp = (b * s_tmp + f) / e;

            if t_tmp < 0.0 {
                t_tmp = 0.0;
                s_tmp = (-c / a).clamp(0.0, 1.0);
            } else if t_tmp > 1.0 {
                t_tmp = 1.0;
                s_tmp = ((b - c) / a).clamp(0.0, 1.0);
            }
            s = s_tmp;
            t = t_tmp;
        }
    }

    (p1 + d1 * s, p2 + d2 * t)
}
