use glam::{DQuat, DVec3};

use crate::body::{BodyPlan, Pose};
use crate::creature::{CreatureKind, Intent, Motion, Senses};
use crate::geometry::Geometry;
use crate::material::{Material, hex};
use crate::physics::Capsule;
use crate::sight::Eyesight;

pub struct DebugCreature {
    red_arm: usize,  // Up when it sees the player
    blue_arm: usize, // Up when the player sees it
}

impl DebugCreature {
    /// Set to false to test the field of view
    const FACE_PLAYER: bool = true;

    const HIP: f64 = 0.9;
    const ARM: f64 = 0.56;
    const ARM_UP: f64 = 2.6; // Radians, up and slightly outwards

    pub fn new() -> Self {
        DebugCreature {
            red_arm: 0,
            blue_arm: 0,
        }
    }

    fn arm(plan: &mut BodyPlan, root: usize, side: f64, colour: u32) -> usize {
        let bone = plan.bone(Some(root), DVec3::new(0.27 * side, 0.56, 0.0));
        plan.part(
            bone,
            Geometry::Cube,
            Material::solid(hex(colour)),
            DVec3::new(0.0, -Self::ARM / 2.0, 0.0),
            DVec3::new(0.05, Self::ARM / 2.0, 0.05),
        );
        bone
    }
}

impl CreatureKind for DebugCreature {
    fn build(&mut self) -> BodyPlan {
        let mut plan = BodyPlan::default();
        let grey = Material::solid(hex(0xB4B8BE));

        let root = plan.bone(None, DVec3::new(0.0, Self::HIP, 0.0));

        // Torso, head and legs
        plan.part(root, Geometry::Cube, grey.clone(), DVec3::new(0.0, 0.3, 0.0), DVec3::new(0.2, 0.3, 0.11));
        plan.part(root, Geometry::Cube, grey.clone(), DVec3::new(0.0, 0.75, 0.0), DVec3::new(0.13, 0.13, 0.13));
        for side in [-1.0, 1.0] {
            plan.part(root, Geometry::Cube, grey.clone(), DVec3::new(0.1 * side, -0.45, 0.0), DVec3::new(0.07, 0.45, 0.07));
        }

        self.red_arm = Self::arm(&mut plan, root, -1.0, 0xFF2020);
        self.blue_arm = Self::arm(&mut plan, root, 1.0, 0x2060FF);

        // Same as SimpleCreature, so the tuned values can be copied over
        plan.eye = (root, DVec3::new(0.0, 0.78, 0.13));
        plan.sight_targets = vec![
            (root, DVec3::new(0.0, -0.35, 0.0)),
            (root, DVec3::ZERO),
            (root, DVec3::new(0.15, 0.45, 0.0)),
            (root, DVec3::new(-0.15, 0.45, 0.0)),
            (root, DVec3::new(0.0, 0.8, 0.0)),
        ];

        plan
    }

    fn think(&mut self, _motion: &Motion, _current_intent: &Intent, senses: &Senses) -> Intent {
        Intent {
            target: None,
            move_dir: DVec3::ZERO,
            look_at: Self::FACE_PLAYER.then_some(senses.player_pos),
        }
    }

    fn animate(&mut self, motion: &Motion, senses: &Senses, pose: &mut Pose) {
        pose.root_pos = motion.position;
        pose.root_rot = DQuat::from_rotation_y(motion.yaw);

        let red = if senses.sees_player { -Self::ARM_UP } else { 0.0 };
        let blue = if senses.seen_by_player { Self::ARM_UP } else { 0.0 };
        pose.bones[self.red_arm] = DQuat::from_rotation_z(red);
        pose.bones[self.blue_arm] = DQuat::from_rotation_z(blue);
    }

    fn hitbox(&self) -> Capsule {
        Capsule { radius: 0.25, height: 1.8 }
    }

    fn max_speed(&self) -> f64 {
        0.0
    }

    fn view_range(&self) -> f64 {
        20.0
    }

    fn fov(&self) -> f64 {
        120f64.to_radians()
    }

    fn eyesight(&self) -> Eyesight {
        Eyesight::NORMAL
    }
}