use glam::{DVec3, DVec2, DMat3, DMat4};
use std::f64::consts::TAU;

use crate::render::Camera;
use crate::physics::{self, Capsule, GRAVITY, FRICTION, AIR_FRICTION, MAX_SLOPE_COS};
use crate::scene::Scene;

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
    const CAPSULE: Capsule = Capsule { radius: 0.35, height: 1.8 };
    const EYE_HEIGHT: f64 = 1.7;

    const SPEED: f64 = 4.0;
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

        let friction = if self.on_ground { FRICTION } else { AIR_FRICTION };
        let accel = Self::SPEED * friction;
        self.velocity += (flat_right * input.x + flat_fwd * input.y) * accel * dt;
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
        self.velocity.y -= GRAVITY * dt;
        self.velocity = physics::apply_drag(self.velocity, Self::DRAG, dt);

        let friction = if self.on_ground { FRICTION } else { AIR_FRICTION };
        let damping = (-friction * dt).exp();
        self.velocity.x *= damping;
        self.velocity.z *= damping;

        let step = self.velocity * dt;
        let substeps = (step.length() / (Self::CAPSULE.radius * 0.5)).ceil().max(1.0) as usize;
        let sub = step / substeps as f64;

        self.on_ground = false;
        for _ in 0..substeps {
            self.position += sub;

            let grounded = physics::resolve_collisions(
                scene,
                &Self::CAPSULE,
                &mut self.position,
                &mut self.velocity,
                MAX_SLOPE_COS,
            );
            if grounded {
                self.on_ground = true;
            }
        }
    }

    #[allow(dead_code)]
    pub fn forward(&self) -> DVec3 {
        DVec3::new(
            self.pitch.cos() * self.yaw.sin(),
            self.pitch.sin(),
            -self.pitch.cos() * self.yaw.cos(),
        )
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
