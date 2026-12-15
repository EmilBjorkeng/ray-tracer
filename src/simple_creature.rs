use glam::{DQuat, DVec3};
use std::f64::consts::{PI};
use rand::RngExt;

use crate::creature::{BodyPlan, CreatureKind, Intent, Motion, Pose, Senses};
use crate::geometry::Geometry;
use crate::material::{Material, hex};
use crate::physics::Capsule;

pub struct SimpleCreature {
    root: usize,
    legs_upper: [usize; 2],
    legs_lower: [usize; 2],
    arms_upper: [usize; 2],
    arms_lower: [usize; 2],
    sight_targets: Vec<(usize, DVec3)>,
    picked_at: f64,
}

impl SimpleCreature {
    const STRIDE: f64 = 0.6;
    const ARRIVED: f64 = 0.5;
    const GIVE_UP_TIME: f64 = 30.0;

    const LEG: f64 = 0.45; // length of each leg segment
    const ARM: f64 = 0.28; // length of each arm segment

    pub fn new() -> Self {
        SimpleCreature {
            root: 0,
            legs_upper: [0; 2],
            legs_lower: [0; 2],
            arms_upper: [0; 2],
            arms_lower: [0; 2],
            sight_targets: Vec::new(),
            picked_at: 0.0,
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

        self.sight_targets = vec![
            (self.root, DVec3::new(0.0, -0.35, 0.0)),
            (self.root, DVec3::ZERO),
            (self.root, DVec3::new(0.15, 0.45, 0.0)),
            (self.root, DVec3::new(-0.15, 0.45, 0.0)),
            (self.root, DVec3::new(0.0, 0.8, 0.0)),
        ];

        plan
    }

    fn think(&mut self, motion: &Motion, current_intent: &Intent, senses: &Senses) -> Intent {
        if let Some(t) = senses.command_target {
            self.picked_at = senses.time;
            return Intent { move_to: Some(t), move_dir: DVec3::ZERO, look_at: None };
        }

        let keep = match current_intent.move_to {
            Some(t) => {
                (t - motion.pos).with_y(0.0).length_squared() >= Self::ARRIVED * Self::ARRIVED
                    && senses.time - self.picked_at < Self::GIVE_UP_TIME
            }
            None => false,
        };

        let target = if keep {
            current_intent.move_to
        } else {
            self.picked_at = senses.time;
            let options = senses.pathfinder.reachable_from(motion.pos);
            if options.is_empty() {
                None
            } else {
                let mut rng = rand::rng();
                Some(options[rng.random_range(0..options.len())])
            }
        };

        Intent { move_to: target, move_dir: DVec3::ZERO, look_at: None }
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

    fn hitbox(&self) -> Capsule {
        Capsule { radius: 0.25, height: 1.8 }
    }

    fn eye(&self) -> (usize, DVec3) {
        (self.root, DVec3::new(0.0, 0.78, 0.13))
    }

    fn sight_targets(&self) -> &[(usize, DVec3)] {
        &self.sight_targets
    }

    fn max_speed(&self) -> f64 {
        1.5
    }

    fn view_range(&self) -> f64 {
        20.0
    }

    fn fov(&self) -> f64 {
        120f64.to_radians()
    }
}
