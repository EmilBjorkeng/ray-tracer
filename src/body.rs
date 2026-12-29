use glam::{DQuat, DVec3};

use crate::geometry::Geometry;
use crate::material::Material;
use crate::object::{Object, Visibility};
use crate::debug::DebugDraw;
use crate::entity::EntityId;
use crate::sight::SightTarget;

pub struct Body {
    skeleton: Skeleton,
    pub pose: Pose,
    eye: (usize, DVec3),
    sight_offsets: Vec<(usize, DVec3)>,
    eye_position: DVec3,
    sight_targets: Vec<SightTarget>,
}

impl Body {
    pub fn new(owner: EntityId, mut plan: BodyPlan, objects: &mut Vec<Object>, pos: DVec3) -> Self {
        let eye = plan.eye;
        let sight_offsets = std::mem::take(&mut plan.sight_targets);
        let sight_targets = vec![SightTarget::new(DVec3::ZERO); sight_offsets.len()];

        let mut skeleton = Skeleton::spawn(plan, objects, owner);
        let mut pose = Pose::rest(skeleton.bone_count());
        pose.root_pos = pos;
        skeleton.apply(&pose, objects);

        let mut body = Body {
            skeleton, pose, eye, sight_offsets,
            eye_position: pos,
            sight_targets,
        };
        body.update_attachments(pos);
        body
    }

    pub fn write(&mut self, objects: &mut [Object], owner_position: DVec3) {
        self.skeleton.apply(&self.pose, objects);
        self.update_attachments(owner_position);
    }

    #[allow(dead_code)]
    pub fn eye_position(&self) -> DVec3 {
        self.eye_position
    }

    pub fn sight_targets(&self) -> &[SightTarget] {
        &self.sight_targets
    }

    pub fn sight_targets_mut(&mut self) -> &mut [SightTarget] {
        &mut self.sight_targets
    }

    fn update_attachments(&mut self, owner_position: DVec3) {
        let (bone, offset) = self.eye;
        let (pos, rot) = self.skeleton.joint_transform(bone);
        self.eye_position = pos + rot * offset;

        for (target, &(bone, offset)) in self.sight_targets.iter_mut().zip(&self.sight_offsets) {
            let (pos, rot) = self.skeleton.joint_transform(bone);
            target.offset = pos + rot * offset - owner_position;
        }
    }

    pub fn draw_debug(&self, debug: &mut DebugDraw, owner_position: DVec3) {
        self.skeleton.draw_debug(debug);

        // Sight targets
        for target in &self.sight_targets {
            debug.point(target.position(owner_position), 0x00FFFF);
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
    pub visibility: Visibility,
}

#[derive(Default)]
pub struct BodyPlan {
    pub bones: Vec<Bone>,
    pub parts: Vec<Part>,
    pub eye: (usize, DVec3),
    pub sight_targets: Vec<(usize, DVec3)>,
}

impl BodyPlan {
    pub fn bone(&mut self, parent: Option<usize>, offset: DVec3) -> usize {
        if let Some(p) = parent {
            assert!(p < self.bones.len(), "parent bone must be added before its children");
        }
        self.bones.push(Bone { parent, offset });
        self.bones.len() - 1
    }

    pub fn part(&mut self, bone: usize, geometry: Geometry, material: Material, offset: DVec3, scale: DVec3) -> usize {
        self.parts.push(Part { bone, geometry, material, offset, scale, visibility: Visibility::all() });
        self.parts.len() - 1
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

pub struct Skeleton {
    plan: BodyPlan,
    objects: Vec<usize>,
    world: Vec<(DVec3, DQuat)>,
}

impl Skeleton {
    pub fn spawn(plan: BodyPlan, objects: &mut Vec<Object>, owner: EntityId) -> Self {
        let indices = plan
            .parts
            .iter()
            .map(|part| {
                let mut obj = Object::new(
                    part.geometry.clone(),
                    part.material.clone(),
                    DVec3::ZERO,
                    DQuat::IDENTITY,
                    part.scale,
                );
                obj.owner = Some(owner);
                obj.visibility = part.visibility;
                objects.push(obj);
                objects.len() - 1
            })
            .collect();

        let bone_count = plan.bones.len();
        Skeleton {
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
