use glam::DVec3;

pub const GRAVITY: f64 = 12.0;

// Quadratic air resistance
// k = GRAVITY / terminal_speed^2
pub fn apply_drag(velocity: DVec3, k: f64, dt: f64) -> DVec3 {
    velocity / (1.0 + k * velocity.length() * dt)
}