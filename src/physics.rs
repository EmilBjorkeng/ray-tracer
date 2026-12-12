use glam::DVec3;

use crate::object::Object;
use crate::geometry::Aabb;
use crate::scene::Scene;

pub const GRAVITY: f64 = 12.0;
pub const FRICTION: f64 = 10.0;
pub const AIR_FRICTION: f64 = 2.0; // Controls air control
pub const MAX_SLOPE_COS: f64 = 0.6427; // 50 deg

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

pub fn resolve_collisions(scene: &Scene, capsule: &Capsule, position: &mut DVec3, velocity: &mut DVec3, max_slope_cos: f64) -> bool {
    let mut on_ground = false;

    for _ in 0..4 {
        let mut pushed = false;
        for obj in &scene.objects {
            if !capsule.bounds(*position).overlaps(&obj.bounds()) {
                continue;
            }
            let (a, b) = capsule.segment(*position);
            let (s, c) = capsule_contact(a, b, obj);

            let offset = s - c;
            let dist = offset.length();
            if dist < capsule.radius && dist > 1e-9 {
                let normal = offset / dist;
                *position += normal * (capsule.radius - dist);
                let into = velocity.dot(normal);
                if into < 0.0 {
                    *velocity -= normal * into;
                }
                if normal.y > max_slope_cos {
                    on_ground = true;
                }
                pushed = true;
            }
        }
        if !pushed {
            break;
        }
    }

    on_ground
}
