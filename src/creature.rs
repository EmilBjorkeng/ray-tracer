use glam::DVec3;
use std::f64::consts::{PI, TAU};

use crate::object::Object;
use crate::scene::{Scene, View};
use crate::debug::DebugDraw;
use crate::player::Player;
use crate::physics::{self, Capsule, GRAVITY, MAX_SLOPE_COS, MAX_SUBSTEPS};
use crate::pathfinding::{PathFollower, Pathfinder};
use crate::body::{Body, BodyPlan, Pose};
use crate::entity::EntityId;
use crate::sight::{Eyesight, SightTarget, light_targets, visibility};

#[allow(dead_code)]
pub struct Senses<'a> {
    pub player_pos: DVec3,
    pub seen_by_player: bool,
    pub sees_player: bool,
    pub time: f64,
    pub dt: f64,
    pub pathfinder: &'a Pathfinder,
}

pub struct Intent {
    pub target: Option<DVec3>,
    pub move_dir: DVec3,
    pub look_at: Option<DVec3>,
}

pub struct Motion {
    pub position: DVec3,
    pub velocity: DVec3,
    pub on_ground: bool,
    pub yaw: f64,
    pub speed: f64,
    pub distance: f64,
}

pub trait CreatureKind {
    fn build(&mut self) -> BodyPlan;
    fn think(&mut self, motion: &Motion, current_intent: &Intent, senses: &Senses) -> Intent;
    fn animate(&mut self, motion: &Motion, senses: &Senses, pose: &mut Pose);

    fn hitbox(&self) -> Capsule;
    fn max_speed(&self) -> f64;
    fn view_range(&self) -> f64;
    fn fov(&self) -> f64;
    fn eyesight(&self) -> Eyesight;
}

pub struct Creature {
    pub id: EntityId,
    kind: Box<dyn CreatureKind>,
    body: Body,
    pub motion: Motion,
    pub current_intent: Intent,
    path: PathFollower,
}

impl Creature {
    const TURN_SHARPNESS: f64 = 10.0;

    pub fn new(id: EntityId, mut kind: Box<dyn CreatureKind>, objects: &mut Vec<Object>, position: DVec3) -> Self {
        let plan = kind.build();
        let body = Body::new(id, plan, objects, position);

        Creature {
            id, kind, body,
            motion: Motion {
                position,
                velocity: DVec3::ZERO,
                on_ground: false,
                yaw: 0.0,
                speed: 0.0,
                distance: 0.0,
            },
            current_intent: Intent {
                target: None,
                move_dir: DVec3::ZERO,
                look_at: None
            },
            path: PathFollower::default(),
        }
    }

    pub fn update(&mut self, scene: &mut Scene, senses: &Senses) {
        self.step(scene, senses);
        self.animate(senses);
        self.body.write(&mut scene.objects, self.motion.position);
    
        light_targets(self.body.sight_targets_mut(), self.motion.position, scene, |obj| obj.owner == Some(self.id));
    }

    pub fn step(&mut self, scene: &Scene, senses: &Senses) {
        self.current_intent = self.kind.think(&self.motion, &self.current_intent, senses);

        match self.current_intent.target {
            Some(goal) => {
                self.current_intent.move_dir = self.path.steer(self.motion.position, goal, senses.pathfinder, senses.time);
                if self.current_intent.look_at.is_none() {
                    self.current_intent.look_at = self.path.next_waypoint();
                }
            }
            None => self.path.clear(),
        }

        let walk = self.current_intent.move_dir.clamp_length_max(1.0) * self.kind.max_speed();
        self.motion.velocity.x = walk.x;
        self.motion.velocity.z = walk.z;
        self.motion.velocity.y -= GRAVITY * senses.dt;

        let hitbox = self.kind.hitbox();
        let old_pos = self.motion.position;

        let step = self.motion.velocity * senses.dt;
        let substeps = ((step.length() / (hitbox.radius * 0.5)).ceil() as usize).clamp(1, MAX_SUBSTEPS);
        let sub = step / substeps as f64;

        self.motion.on_ground = false;
        for _ in 0..substeps {
            self.motion.position += sub;

            let grounded = physics::resolve_collisions(
                scene,
                &hitbox,
                &mut self.motion.position,
                &mut self.motion.velocity,
                MAX_SLOPE_COS,
                |obj| obj.owner.is_some(),
            );
            if grounded {
                self.motion.on_ground = true;
            }
        }

        let mut moved = self.motion.position - old_pos;
        moved.y = 0.0;
        let moved = moved.length();
        self.motion.speed = if senses.dt > 0.0 { moved / senses.dt } else { 0.0 };
        self.motion.distance += moved;

        // Lerp
        if let Some(target) = self.current_intent.look_at {
            let d = target - self.motion.position;
            if d.x * d.x + d.z * d.z > 1e-9 {
                let desired = d.x.atan2(d.z);

                let delta = (desired - self.motion.yaw + PI).rem_euclid(TAU) - PI;
                let t = 1.0 - (-Self::TURN_SHARPNESS * senses.dt).exp();

                self.motion.yaw = (self.motion.yaw + delta * t + PI).rem_euclid(TAU) - PI;
            }
        }
    }

    pub fn animate(&mut self, senses: &Senses) {
        self.kind.animate(&self.motion, senses, &mut self.body.pose);
    }

    pub fn hitbox(&self) -> Capsule {
        self.kind.hitbox()
    }

    #[allow(dead_code)]
    pub fn eye_position(&self) -> DVec3 {
        self.body.eye_position()
    }

    pub fn sight_targets(&self) -> &[SightTarget] {
        self.body.sight_targets()
    }

    fn forward(&self) -> DVec3 {
        DVec3::new(self.motion.yaw.sin(), 0.0, self.motion.yaw.cos())
    }

    pub fn visibility_of(&self, targets: &[SightTarget], owner: EntityId, owner_position: DVec3, scene: &Scene) -> f64 {
        let view = View {
            eye: self.body.eye_position(),
            forward: self.forward(),
            fov: self.kind.fov(),
            max_range: self.kind.view_range(),
        };
        visibility(&view, &self.kind.eyesight(), targets, owner_position, scene, |obj| {
            obj.owner == Some(owner) || obj.owner == Some(self.id)
        })
    }

    pub fn can_see_player(&self, player: &Player, scene: &Scene) -> bool {
        self.visibility_of(player.sight_targets(), player.id, player.position, scene)
            > self.kind.eyesight().threshold
    }

    pub fn draw_debug(&self, debug: &mut DebugDraw, sees_player: bool) {
        self.body.draw_debug(debug, self.motion.position);

        // Eye and view direction (red while it sees the player)
        let colour = if sees_player { 0xFF0000 } else { 0x00FF00 };
        let eye = self.body.eye_position();
        debug.point(eye, colour);
        debug.line(eye, eye + self.forward() * 2.0, colour);

        // Target
        if let Some(target) = self.current_intent.target {
            debug.point(target, 0xFF0000);
        }

        // Hitbox
        let hitbox = self.kind.hitbox();
        debug.capsule(self.motion.position, hitbox.radius, hitbox.height, 0xFF00FF);

        // Path
        let mut prev = self.motion.position;
        for &wp in self.path.waypoints() {
            debug.line(prev, wp, 0x0000FF);
            prev = wp;
        }
    }

    pub fn draw_sight_debug(&self, debug: &mut DebugDraw, sees: f64, seen: f64) {
        let side = DVec3::new(self.motion.yaw.cos(), 0.0, -self.motion.yaw.sin());
        let base = self.motion.position + DVec3::Y * 2.2;

        Self::draw_bar(debug, base - side * 0.27, side, sees, self.kind.eyesight().threshold, 0xFF2020);
        Self::draw_bar(debug, base + side * 0.27, side, seen, Eyesight::PLAYER.threshold, 0x2060FF);
    }

    fn draw_bar(debug: &mut DebugDraw, base: DVec3, side: DVec3, value: f64, threshold: f64, colour: u32) {
        let top = base + DVec3::Y;
        let filled = base + DVec3::Y * value;
        debug.line(base, filled, colour);
        debug.line(filled, top, 0x404040);

        let mark = base + DVec3::Y * threshold;
        debug.line(mark - side * 0.1, mark + side * 0.1, 0xFFFFFF);
    }
}
