use glam::{DVec3, DVec2, DMat3, DMat4};
use std::f64::consts::TAU;

use crate::render::Camera;
use crate::physics::{
    self, Capsule,
    GRAVITY, FRICTION,
    AIR_FRICTION, MAX_SLOPE_COS,
    MAX_SUBSTEPS,
};
use crate::scene::{Scene, View};
use crate::entity::EntityId;
use crate::sight::{Eyesight, SightTarget, light_targets, visibility};

pub struct Player {
    pub id: EntityId,
    pub position: DVec3,
    pub velocity: DVec3,
    pub yaw: f64,
    pub pitch: f64,
    on_ground: bool,
    pub sight_targets: Vec<SightTarget>,
}

impl Player {
    const CAPSULE: Capsule = Capsule { radius: 0.35, height: 1.8 };
    const EYE_HEIGHT: f64 = 1.7;

    const SPEED: f64 = 4.0;
    const JUMP_SPEED: f64 = 6.0;

    const TERMINAL_SPEED: f64 = 50.0;
    const DRAG: f64 = GRAVITY / (Self::TERMINAL_SPEED * Self::TERMINAL_SPEED);

    pub fn new(id: EntityId, position: DVec3, yaw: f64, pitch: f64) -> Self {
        Player {
            id, position,
            velocity: DVec3::ZERO,
            yaw, pitch,
            on_ground: false,
            sight_targets: vec![
                SightTarget::new(DVec3::new(0.0, 0.2, 0.0)),
                SightTarget::new(DVec3::new(0.0, 0.9, 0.0)),
                SightTarget::new(DVec3::new(0.0, 1.6, 0.0)),
            ],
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

    pub fn fly(&mut self, input: DVec2, vertical: f64, speed: f64, dt: f64) {
        let direction = self.forward() * input.y
            + self.right() * input.x
            + DVec3::Y * vertical;

        self.position += direction.normalize_or_zero() * speed * dt;
        self.velocity = DVec3::ZERO;
    }

    pub fn update(&mut self, scene: &Scene, creatures: &[(DVec3, Capsule)], dt: f64) {
        self.velocity.y -= GRAVITY * dt;
        self.velocity = physics::apply_drag(self.velocity, Self::DRAG, dt);

        let friction = if self.on_ground { FRICTION } else { AIR_FRICTION };
        let damping = (-friction * dt).exp();
        self.velocity.x *= damping;
        self.velocity.z *= damping;

        let step = self.velocity * dt;
        let substeps = ((step.length() / (Self::CAPSULE.radius * 0.5)).ceil() as usize).clamp(1, MAX_SUBSTEPS);
        let sub = step / substeps as f64;

        self.on_ground = false;
        for _ in 0..substeps {
            self.position += sub;

            for (pos, capsule) in creatures {
                if physics::push_out_of_capsule(&mut self.position, &mut self.velocity, &Self::CAPSULE, *pos, capsule, MAX_SLOPE_COS) {
                    self.on_ground = true;
                }
            }

            let grounded = physics::resolve_collisions(
                scene,
                &Self::CAPSULE,
                &mut self.position,
                &mut self.velocity,
                MAX_SLOPE_COS,
                |obj| obj.owner.is_some(),
            );
            if grounded {
                self.on_ground = true;
            }
        }

        light_targets(&mut self.sight_targets, self.position, scene, |obj| obj.owner == Some(self.id));
    }

    pub fn update_sight_targets(&mut self, scene: &Scene) {
        light_targets(&mut self.sight_targets, self.position, scene, |obj| obj.owner == Some(self.id));
    }

    pub fn forward(&self) -> DVec3 {
        DVec3::new(
            self.pitch.cos() * self.yaw.sin(),
            self.pitch.sin(),
            -self.pitch.cos() * self.yaw.cos(),
        )
    }

    pub fn right(&self) -> DVec3 {
        DVec3::new(self.yaw.cos(), 0.0, self.yaw.sin())
    }

    pub fn camera(&self, half_w: f64, half_h: f64) -> Camera {
        let forward = self.forward();
        let right = forward.cross(DVec3::Y).normalize();
        let up = right.cross(forward);

        Camera {
            pos: self.eye(),
            cam_to_world: DMat4::from_mat3(DMat3::from_cols(right, up, -forward)),
            half_w,
            half_h,
        }
    }

    pub fn sight_targets(&self) -> &[SightTarget] {
        &self.sight_targets
    }

    pub fn visibility_of(&self, targets: &[SightTarget], owner: EntityId, owner_position: DVec3, scene: &Scene, fov: f64) -> f64 {
        let view = View {
            eye: self.eye(),
            forward: self.forward(),
            fov,
            max_range: f64::INFINITY,
        };
        visibility(&view, &Eyesight::PLAYER, targets, owner_position, scene, |obj| {
            obj.owner == Some(owner) || obj.owner == Some(self.id)
        })
    }

    pub fn can_see(&self, targets: &[SightTarget], owner: EntityId, owner_position: DVec3, scene: &Scene, fov: f64) -> bool {
        self.visibility_of(targets, owner, owner_position, scene, fov) > Eyesight::PLAYER.threshold
    }
}