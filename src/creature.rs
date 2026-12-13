use glam::{DQuat, DVec3};
use std::f64::consts::{PI, TAU};
use rand::RngExt;

use crate::geometry::Geometry;
use crate::material::{Material, hex};
use crate::object::Object;
use crate::scene::Scene;
use crate::debug::DebugDraw;

#[allow(dead_code)]
pub struct Senses {
    pub player_pos: DVec3,
    pub time: f64,
    pub dt: f64,
}

pub struct Intent {
    pub move_to: Option<DVec3>,
    pub move_dir: DVec3,
    pub look_at: Option<DVec3>,
}

pub struct Motion {
    pub pos: DVec3,
    pub velocity: DVec3,
    pub yaw: f64,
    pub speed: f64,
    pub distance: f64,
}

pub trait CreatureKind {
    fn build(&mut self) -> BodyPlan;
    fn think(&mut self,  motion: &Motion, current_intent: &Intent, senses: &Senses) -> Intent;
    fn animate(&mut self, motion: &Motion, senses: &Senses, pose: &mut Pose);
    fn eye(&self) -> (usize, DVec3);
    fn max_speed(&self) -> f64;
}

pub struct Creature {
    kind: Box<dyn CreatureKind>,
    body: Body,
    pose: Pose,
    pub motion: Motion,
    pub current_intent: Intent,
    eye_position: DVec3,
}

impl Creature {
    const TURN_SHARPNESS: f64 = 10.0;

    pub fn new(mut kind: Box<dyn CreatureKind>, objects: &mut Vec<Object>, pos: DVec3) -> Self {
        let plan = kind.build();
        let mut body = Body::spawn(plan, objects);
        let mut pose = Pose::rest(body.bone_count());

        pose.root_pos = pos;
        body.apply(&pose, objects);

        let mut creature = Creature {
            kind, body, pose,
            motion: Motion {
                pos,
                velocity: DVec3::ZERO,
                yaw: 0.0,
                speed: 0.0,
                distance: 0.0,
            },
            eye_position: pos,
            current_intent: Intent { move_to: None, move_dir: DVec3::ZERO, look_at: None },
        };
        creature.update_eye_position();
        creature
    }

    pub fn update(&mut self, scene: &mut Scene, senses: &Senses) {
        self.step(senses);
        self.apply(&mut scene.objects, senses);
    }

    pub fn step(&mut self, senses: &Senses) {
        self.current_intent = self.kind.think(&self.motion, &self.current_intent, senses);

        let walk = self.current_intent.move_dir.clamp_length_max(1.0) * self.kind.max_speed();
        self.motion.velocity.x = walk.x;
        self.motion.velocity.z = walk.z;

        let old_pos = self.motion.pos;
        self.motion.pos += self.motion.velocity * senses.dt;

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

    pub fn apply(&mut self, objects: &mut [Object], senses: &Senses) {
        self.kind.animate(&self.motion, senses, &mut self.pose);
        self.body.apply(&self.pose, objects);
        self.update_eye_position();
    }

    #[allow(dead_code)]
    pub fn eye_position(&self) -> DVec3 {
        self.eye_position
    }

    fn update_eye_position(&mut self) {
        let (bone, offset) = self.kind.eye();
        let (pos, rot) = self.body.joint_transform(bone);
        self.eye_position = pos + rot * offset;
    }

    pub fn draw_debug(&self, debug: &mut DebugDraw) {
        self.body.draw_debug(debug);

        // Eye and view direction
        let forward = DVec3::new(self.motion.yaw.sin(), 0.0, self.motion.yaw.cos());
        debug.point(self.eye_position, 0x00FF00);
        debug.line(self.eye_position, self.eye_position + forward * 2.0, 0x00FF00);

        // target
        if let Some(target ) = self.current_intent.move_to {
            debug.point(target, 0xFF0000);
        }
    }
}


pub struct Bone {
    pub parent: Option<usize>,
    pub offset: DVec3,
}

pub struct Part {
    pub bone: usize,
    pub geometry: Geometry,
    pub material: Material,
    pub offset: DVec3,
    pub scale: DVec3,
}

#[derive(Default)]
pub struct BodyPlan {
    pub bones: Vec<Bone>,
    pub parts: Vec<Part>,
}

impl BodyPlan {
    pub fn bone(&mut self, parent: Option<usize>, offset: DVec3) -> usize {
        if let Some(p) = parent {
            assert!(p < self.bones.len(), "parent bone must be added before its children");
        }
        self.bones.push(Bone { parent, offset });
        self.bones.len() - 1
    }

    pub fn part(&mut self, bone: usize, geometry: Geometry, material: Material, offset: DVec3, scale: DVec3) {
        self.parts.push(Part { bone, geometry, material, offset, scale });
    }
}

pub struct Pose {
    pub root_pos: DVec3,
    pub root_rot: DQuat,
    pub bones: Vec<DQuat>,
}

impl Pose {
    pub fn rest(bone_count: usize) -> Self {
        Pose {
            root_pos: DVec3::ZERO,
            root_rot: DQuat::IDENTITY,
            bones: vec![DQuat::IDENTITY; bone_count],
        }
    }
}

pub struct Body {
    plan: BodyPlan,
    objects: Vec<usize>,
    world: Vec<(DVec3, DQuat)>,
}

impl Body {
    pub fn spawn(plan: BodyPlan, objects: &mut Vec<Object>) -> Self {
        let indices = plan
            .parts
            .iter()
            .map(|part| {
                let obj = Object::new(
                    part.geometry.clone(),
                    part.material.clone(),
                    DVec3::ZERO,
                    DQuat::IDENTITY,
                    part.scale,
                );
                objects.push(obj);
                objects.len() - 1
            })
            .collect();

        let bone_count = plan.bones.len();
        Body {
            plan,
            objects: indices,
            world: vec![(DVec3::ZERO, DQuat::IDENTITY); bone_count],
        }
    }

    pub fn bone_count(&self) -> usize {
        self.plan.bones.len()
    }

    pub fn apply(&mut self, pose: &Pose, objects: &mut [Object]) {
        for (i, bone) in self.plan.bones.iter().enumerate() {
            let (parent_pos, parent_rot) = match bone.parent {
                Some(p) => self.world[p],
                None => (pose.root_pos, pose.root_rot),
            };
            let pos = parent_pos + parent_rot * bone.offset;
            let rot = parent_rot * pose.bones[i];
            self.world[i] = (pos, rot);
        }

        for (part, &index) in self.plan.parts.iter().zip(&self.objects) {
            let (pos, rot) = self.world[part.bone];
            objects[index].set_transform(pos + rot * part.offset, rot, part.scale);
        }
    }

    pub fn joint_transform(&self, bone: usize) -> (DVec3, DQuat) {
        self.world[bone]
    }

    pub fn draw_debug(&self, debug: &mut DebugDraw) {
        for (i, bone) in self.plan.bones.iter().enumerate() {
            let pos = self.world[i].0;
            debug.point(pos, 0xFFFF00);
            if let Some(parent) = bone.parent {
                debug.line(self.world[parent].0, pos, 0xFFFF00);
            }
        }
    }
}

// Simple Creature
pub struct SimpleCreature {
    root: usize,
    legs_upper: [usize; 2],
    legs_lower: [usize; 2],
    arms_upper: [usize; 2],
    arms_lower: [usize; 2],
}

impl SimpleCreature {
    const STRIDE: f64 = 0.6;
    const STOP_DISTANCE: f64 = 0.1;

    const LEG: f64 = 0.45; // length of each leg segment
    const ARM: f64 = 0.28; // length of each arm segment

    pub fn new() -> Self {
        SimpleCreature {
            root: 0,
            legs_upper: [0; 2],
            legs_lower: [0; 2],
            arms_upper: [0; 2],
            arms_lower: [0; 2],
        }
    }

    fn limb(plan: &mut BodyPlan, bone: usize, material: &Material, length: f64, half_width: f64) {
        plan.part(
            bone,
            Geometry::Cube,
            material.clone(),
            DVec3::new(0.0, -length / 2.0, 0.0),
            DVec3::new(half_width, length / 2.0, half_width),
        );
    }

    fn walk_to(motion: &Motion, target: DVec3) -> Intent {
        let mut to_target = target - motion.pos;
        to_target.y = 0.0;
        let dist = to_target.length();

        let move_dir = if dist > Self::STOP_DISTANCE { to_target / dist } else { DVec3::ZERO };

        Intent { move_to: Some(target), move_dir, look_at: Some(target) }
    }
}

impl CreatureKind for SimpleCreature {
    fn build(&mut self) -> BodyPlan {
        let mut plan = BodyPlan::default();

        let light = Material::solid(hex(0xB4B8BE));
        let dark = Material::solid(hex(0x5C6168));

        // Root sits at the hips
        self.root = plan.bone(None, DVec3::new(0.0, 2.0 * Self::LEG, 0.0));

        // Torso and head
        plan.part(self.root, Geometry::Cube, light.clone(), DVec3::new(0.0, 0.3, 0.0), DVec3::new(0.2, 0.3, 0.11));
        plan.part(self.root, Geometry::Cube, light.clone(), DVec3::new(0.0, 0.75, 0.0), DVec3::new(0.13, 0.13, 0.13));

        for (i, side) in [-1.0, 1.0].into_iter().enumerate() {
            self.legs_upper[i] = plan.bone(Some(self.root), DVec3::new(0.1 * side, 0.0, 0.0));
            Self::limb(&mut plan, self.legs_upper[i], &dark, Self::LEG, 0.07);
            self.legs_lower[i] = plan.bone(Some(self.legs_upper[i]), DVec3::new(0.0, -Self::LEG, 0.0));
            Self::limb(&mut plan, self.legs_lower[i], &dark, Self::LEG, 0.06);

            self.arms_upper[i] = plan.bone(Some(self.root), DVec3::new(0.27 * side, 0.56, 0.0));
            Self::limb(&mut plan, self.arms_upper[i], &dark, Self::ARM, 0.05);
            self.arms_lower[i] = plan.bone(Some(self.arms_upper[i]), DVec3::new(0.0, -Self::ARM, 0.0));
            Self::limb(&mut plan, self.arms_lower[i], &dark, Self::ARM, 0.045);
        }

        plan
    }

    fn think(&mut self, motion: &Motion, current_intent: &Intent, _senses: &Senses) -> Intent {
        let target = match current_intent.move_to {
            Some(t) if (t - motion.pos).with_y(0.0).length_squared() >= 0.2 * 0.2 => t,
            _ => {
                let mut rng = rand::rng();
                let x: f64 = rng.random_range(-10.0..10.0);
                let z: f64 = rng.random_range(-10.0..10.0);
                DVec3::new(x, 0.0, z)
            }
        };

        Self::walk_to(motion, target)
    }

    fn animate(&mut self, motion: &Motion, _senses: &Senses, pose: &mut Pose) {
        let phase = motion.distance / Self::STRIDE * PI;
        let bob = 0.03 * (2.0 * phase).cos();

        pose.root_pos = motion.pos + DVec3::Y * bob;
        pose.root_rot = DQuat::from_rotation_y(motion.yaw);

        for i in 0..2 {
            let leg = phase + PI * i as f64;
            let arm = leg + PI; // arms swing opposite to the leg on the same side

            pose.bones[self.legs_upper[i]] = DQuat::from_rotation_x(0.5 * leg.sin());
            pose.bones[self.legs_lower[i]] = DQuat::from_rotation_x(0.5 * leg.cos().max(0.0));

            pose.bones[self.arms_upper[i]] = DQuat::from_rotation_x(0.4 * arm.sin());
            pose.bones[self.arms_lower[i]] = DQuat::from_rotation_x(-0.4 * arm.cos().max(0.0));
        }
    }

    fn eye(&self) -> (usize, DVec3) {
        (self.root, DVec3::new(0.0, 0.78, 0.13))
    }

    fn max_speed(&self) -> f64 {
        1.5
    }
}
