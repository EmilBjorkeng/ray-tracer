use glam::{DMat3, DMat4, DVec3};
use minifb::{Key, Window};

pub struct Camera {
    pub pos: DVec3,
    pub cam_to_world: DMat4,
    pub half_w: f64,
    pub half_h: f64,
}

pub struct CameraController {
    pub pos: DVec3,
    pub yaw: f64,
    pub pitch: f64,
}

impl CameraController {
    pub fn update(&mut self, window: &Window, dt: f64) {
        let speed = 3.0 * dt;
        let turn = 1.5 * dt;

        if window.is_key_down(Key::Left) {
            self.yaw -= turn;
        }
        if window.is_key_down(Key::Right) {
            self.yaw += turn;
        }
        if window.is_key_down(Key::Up) {
            self.pitch += turn;
        }
        if window.is_key_down(Key::Down) {
            self.pitch -= turn;
        }
        self.pitch = self.pitch.clamp(-1.5, 1.5);

        let flat_fwd = DVec3::new(self.yaw.sin(), 0.0, -self.yaw.cos());
        let flat_right = DVec3::new(self.yaw.cos(), 0.0, self.yaw.sin());

        let mut movement = DVec3::ZERO;
        if window.is_key_down(Key::W) {
            movement += flat_fwd;
        }
        if window.is_key_down(Key::S) {
            movement -= flat_fwd;
        }
        if window.is_key_down(Key::D) {
            movement += flat_right;
        }
        if window.is_key_down(Key::A) {
            movement -= flat_right;
        }
        if window.is_key_down(Key::Space) {
            movement += DVec3::Y;
        }
        if window.is_key_down(Key::LeftShift) {
            movement -= DVec3::Y;
        }
        self.pos += movement.normalize_or_zero() * speed;
    }

    pub fn camera(&self, half_w: f64, half_h: f64) -> Camera {
        let forward = DVec3::new(
            self.pitch.cos() * self.yaw.sin(),
            self.pitch.sin(),
            -self.pitch.cos() * self.yaw.cos(),
        );
        let right = forward.cross(DVec3::Y).normalize();
        let up = right.cross(forward);

        Camera {
            pos: self.pos,
            cam_to_world: DMat4::from_mat3(DMat3::from_cols(right, up, -forward)),
            half_w,
            half_h,
        }
    }
}
