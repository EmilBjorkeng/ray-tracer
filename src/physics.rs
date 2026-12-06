use glam::DVec3;

use crate::object::Object;

pub const GRAVITY: f64 = 12.0;
pub const FRICTION: f64 = 10.0;
pub const AIR_FRICTION: f64 = 2.0; // Controls air control

// Quadratic air resistance
// k = GRAVITY / terminal_speed^2
pub fn apply_drag(velocity: DVec3, k: f64, dt: f64) -> DVec3 {
    velocity / (1.0 + k * velocity.length() * dt)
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