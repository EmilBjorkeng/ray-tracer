use glam::DVec3;
use std::f64::consts::{PI, TAU};

use crate::object::Object;
use crate::scene::{Scene, View};
use crate::debug::DebugDraw;
use crate::player::Player;
use crate::physics::{self, Capsule, GRAVITY, MAX_SLOPE_COS, MAX_SUBSTEPS};
use crate::pathfinding::{PathFollower, Pathfinder};
use crate::body::{BodyPlan, Skeleton, Pose};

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
    pub pos: DVec3,
    pub velocity: DVec3,
    pub on_ground: bool,
    pub yaw: f64,
    pub speed: f64,
    pub distance: f64,
}

pub trait CreatureKind: Send {
    fn build(&mut self) -> BodyPlan;
    fn think(&mut self,  motion: &Motion, current_intent: &Intent, senses: &Senses) -> Intent;
    fn animate(&mut self, motion: &Motion, senses: &Senses, pose: &mut Pose);

    fn hitbox(&self) -> Capsule;
    fn eye(&self) -> (usize, DVec3);
    fn sight_targets(&self) -> &[(usize, DVec3)];
    fn max_speed(&self) -> f64;
    fn view_range(&self) -> f64;
    fn fov(&self) -> f64;
}

pub struct Creature {
    pub id: u32,
    kind: Box<dyn CreatureKind>,
    skeleton: Skeleton,
    pose: Pose,
    pub motion: Motion,
    pub current_intent: Intent,
    eye_position: DVec3,
    sight_targets: Vec<DVec3>,
    path: PathFollower,
}

impl Creature {
    const TURN_SHARPNESS: f64 = 10.0;

    pub fn new(id: u32, mut kind: Box<dyn CreatureKind>, objects: &mut Vec<Object>, pos: DVec3) -> Self {
        let plan = kind.build();
        let mut skeleton = Skeleton::spawn(plan, objects, id);
        let mut pose = Pose::rest(skeleton.bone_count());

        pose.root_pos = pos;
        skeleton.apply(&pose, objects);

        let mut creature = Creature {
            id, kind, skeleton, pose,
            motion: Motion {
                pos,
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
            eye_position: pos,
            sight_targets: Vec::new(),
            path: PathFollower::default(),
        };
        creature.update_attachments();

        creature
    }

    pub fn update(&mut self, scene: &mut Scene, senses: &Senses) {
        self.step(scene, senses);
        self.animate(senses);
        self.write_body(&mut scene.objects);
    }

    pub fn step(&mut self, scene: &Scene, senses: &Senses) {
        self.current_intent = self.kind.think(&self.motion, &self.current_intent, senses);

        match self.current_intent.target {
            Some(goal) => {
                self.current_intent.move_dir = self.path.steer(self.motion.pos, goal, senses.pathfinder, senses.time);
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
        let old_pos = self.motion.pos;

        let step = self.motion.velocity * senses.dt;
        let substeps = ((step.length() / (hitbox.radius * 0.5)).ceil() as usize).clamp(1, MAX_SUBSTEPS);
        let sub = step / substeps as f64;

        self.motion.on_ground = false;
        for _ in 0..substeps {
            self.motion.pos += sub;

            let grounded = physics::resolve_collisions(
                scene,
                &hitbox,
                &mut self.motion.pos,
                &mut self.motion.velocity,
                MAX_SLOPE_COS,
                |obj| obj.owner == Some(self.id),
            );
            if grounded {
                self.motion.on_ground = true;
            }
        }

        let mut moved = self.motion.pos - old_pos;
        moved.y = 0.0;
        let moved = moved.length();
        self.motion.speed = if senses.dt > 0.0 { moved / senses.dt } else { 0.0 };
        self.motion.distance += moved;

        // Lerp
        if let Some(target) = self.current_intent.look_at {
            let d = target - self.motion.pos;
            if d.x * d.x + d.z * d.z > 1e-9 {
                let desired = d.x.atan2(d.z);

                let delta = (desired - self.motion.yaw + PI).rem_euclid(TAU) - PI;
                let t = 1.0 - (-Self::TURN_SHARPNESS * senses.dt).exp();

                self.motion.yaw = (self.motion.yaw + delta * t + PI).rem_euclid(TAU) - PI;
            }
        }
    }

    pub fn animate(&mut self, senses: &Senses) {
        self.kind.animate(&self.motion, senses, &mut self.pose);
    }

    pub fn write_body(&mut self, objects: &mut [Object]) {
        self.skeleton.apply(&self.pose, objects);
        self.update_attachments();
    }

    pub fn hitbox(&self) -> Capsule {
        self.kind.hitbox()
    }

    #[allow(dead_code)]
    pub fn eye_position(&self) -> DVec3 {
        self.eye_position
    }

    pub fn sight_targets(&self) -> &[DVec3] {
        &self.sight_targets
    }

    fn update_attachments(&mut self) {
        let (bone, offset) = self.kind.eye();
        let (pos, rot) = self.skeleton.joint_transform(bone);
        self.eye_position = pos + rot * offset;

        self.sight_targets.clear();
        for &(bone, offset) in self.kind.sight_targets() {
            let (pos, rot) = self.skeleton.joint_transform(bone);
            self.sight_targets.push(pos + rot * offset);
        }
    }

    pub fn can_see_player(&self, player: &Player, scene: &Scene) -> bool {
        let targets = player.sight_targets.iter().map(|&offset| player.position + offset);
        let view = View {
            eye: self.eye_position,
            forward: DVec3::new(self.motion.yaw.sin(), 0.0, self.motion.yaw.cos()),
            fov: self.kind.fov(),
            max_range: self.kind.view_range(),
        };
        scene.any_visible(&view, targets, |obj| obj.owner == Some(self.id))
    }

    pub fn draw_debug(&self, debug: &mut DebugDraw, sees_player: bool) {
        self.skeleton.draw_debug(debug);

        // Eye and view direction (red while it sees the player)
        let colour = if sees_player { 0xFF0000 } else { 0x00FF00 };
        let forward = DVec3::new(self.motion.yaw.sin(), 0.0, self.motion.yaw.cos());
        debug.point(self.eye_position, colour);
        debug.line(self.eye_position, self.eye_position + forward * 2.0, colour);

        // Target
        if let Some(target ) = self.current_intent.target {
            debug.point(target, 0xFF0000);
        }

        // Sight targets
        for &target in &self.sight_targets {
            debug.point(target, 0x00FFFF);
        }

        // Hitbox
        let hitbox = self.kind.hitbox();
        debug.capsule(self.motion.pos, hitbox.radius, hitbox.height, 0xFF00FF);

        // Path
        let mut prev = self.motion.pos;
        for &wp in self.path.waypoints() {
            debug.line(prev, wp, 0x0000FF);
            prev = wp;
        }
    }
}
