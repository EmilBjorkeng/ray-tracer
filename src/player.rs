use glam::{DVec3, DVec2, DMat3, DMat4};
use std::f64::consts::TAU;

use crate::render::Camera;
use crate::physics::{self, GRAVITY};
use crate::scene::Scene;
use crate::ray::Ray;

pub struct Player {
    pub position: DVec3,
    pub velocity: DVec3,
    pub yaw: f64,
    pub pitch: f64,
    on_ground: bool,
}

impl Default for Player {
    fn default() -> Self {
        Player {
            position: DVec3::ZERO,
            velocity: DVec3::ZERO,
            yaw: 0.0,
            pitch: 0.0,
            on_ground: false,
        }
    }
}

impl Player {
    const EYE_HEIGHT: f64 = 1.7;
    const SPEED: f64 = 3.0;
    const JUMP_SPEED: f64 = 6.0;
    const TERMINAL_SPEED: f64 = 50.0;
    const DRAG: f64 = GRAVITY / (Self::TERMINAL_SPEED * Self::TERMINAL_SPEED);

    pub fn new(position: DVec3, yaw: f64, pitch: f64) -> Self {
        Player {
            position,
            yaw,
            pitch,
            ..Default::default()
        }
    }

    pub fn on_ground(&self) -> bool {
        self.on_ground
    }

    pub fn eye(&self) -> DVec3 {
        self.position + DVec3::Y * Self::EYE_HEIGHT
    }

    pub fn walk(&mut self, input: DVec2, dt: f64) {
        let input = input.clamp_length_max(1.0);
        let flat_fwd = DVec3::new(self.yaw.sin(), 0.0, -self.yaw.cos());
        let flat_right = DVec3::new(self.yaw.cos(), 0.0, self.yaw.sin());
        self.position += (flat_right * input.x + flat_fwd * input.y) * Self::SPEED * dt;
    }

    pub fn turn(&mut self, yaw: f64, pitch: f64) {
        self.yaw = (self.yaw + yaw).rem_euclid(TAU);
        self.pitch = (self.pitch + pitch).clamp(-1.5, 1.5);
    }

    pub fn jump(&mut self) {
        if !self.on_ground { return; }
        self.velocity.y += Self::JUMP_SPEED;
    }

    pub fn update(&mut self, scene: &Scene, dt: f64) {
        const SKIN: f64 = 0.05;
        self.on_ground = false;

        self.velocity.y -= GRAVITY * dt;
        self.velocity = physics::apply_drag(self.velocity, Self::DRAG, dt);
    
        // Ground collition
        let step = self.velocity * dt;
        let ground = if self.velocity.y <= 0.0 {
            let ray = Ray {
                origin: self.position + DVec3::new(step.x, SKIN, step.z),
                direction: -DVec3::Y,
            };
            scene.closest_hit(&ray, 0.0, SKIN - step.y)
        } else {
            None
        };

        // Update position
        self.position += step;
        if let Some((hit, _)) = ground {
            self.position.y = self.position.y - step.y + SKIN - hit.t;
            self.velocity.y = 0.0;
            self.on_ground = true;
        }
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
            pos: self.eye(),
            cam_to_world: DMat4::from_mat3(DMat3::from_cols(right, up, -forward)),
            half_w,
            half_h,
        }
    }
}
