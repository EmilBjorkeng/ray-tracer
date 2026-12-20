use glam::{DAffine3, DQuat, DVec3};

use crate::geometry::{Aabb, Geometry, SurfaceHit};
use crate::material::Material;
use crate::ray::Ray;
use crate::entity::EntityId;

bitflags::bitflags! {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Visibility: u8 {
        const DIRECT     = 1 << 0; // Seen by primary rays
        const REFLECTION = 1 << 1; // Seen in reflections
        const SHADOW     = 1 << 2; // Blocks shadow rays (casts shadows)
    }
}

#[derive(Debug, Clone)]
pub struct Object {
    position: DVec3,
    rotation: DQuat,
    scale: DVec3,

    pub geometry: Geometry,
    pub material: Material,
    pub visibility: Visibility,

    to_world: DAffine3,
    to_local: DAffine3,
    bounds: Aabb,

    pub owner: Option<EntityId>,
}

#[allow(dead_code)]
impl Object {
    pub fn new(geometry: Geometry, material: Material, position: DVec3, rotation: DQuat, scale: DVec3) -> Self {
        assert!(scale.cmpne(DVec3::ZERO).all(), "object scale must be non-zero on every axis");

        let mut obj = Object {
            position, rotation, scale, geometry, material,
            visibility: Visibility::all(),
            to_world: DAffine3::IDENTITY,
            to_local: DAffine3::IDENTITY,
            bounds: Aabb { min: DVec3::ZERO, max: DVec3::ZERO },
            owner: None,
        };
        obj.update_transform();
        obj
    }

    fn update_transform(&mut self) {
        self.to_world = DAffine3::from_scale_rotation_translation(self.scale, self.rotation, self.position);
        self.to_local = self.to_world.inverse();
        self.bounds = self.geometry.bounds().transformed(&self.to_world);
    }

    pub fn position(&self) -> DVec3 {
        self.position
    }

    pub fn set_position(&mut self, position: DVec3) {
        self.position = position;
        self.update_transform();
    }

    pub fn rotation(&self) -> DQuat {
        self.rotation
    }

    pub fn set_rotation(&mut self, rotation: DQuat) {
        self.rotation = rotation;
        self.update_transform();
    }

    pub fn scale(&self) -> DVec3 {
        self.scale
    }

    pub fn set_scale(&mut self, scale: DVec3) {
        assert!(scale.cmpne(DVec3::ZERO).all(), "object scale must be non-zero on every axis");
        self.scale = scale;
        self.update_transform();
    }

    pub fn set_transform(&mut self, position: DVec3, rotation: DQuat, scale: DVec3) {
        assert!(scale.cmpne(DVec3::ZERO).all(), "object scale must be non-zero on every axis");
        self.position = position;
        self.rotation = rotation;
        self.scale = scale;
        self.update_transform();
    }

    pub fn intersect(&self, ray: &Ray, t_min: f64, t_max: f64) -> Option<SurfaceHit> {
        // Convert ray into local space
        let local_ray = Ray {
            origin: self.to_local.transform_point3(ray.origin),
            direction: self.to_local.transform_vector3(ray.direction),
        };

        let mut hit = self.geometry.intersect(&local_ray, t_min, t_max)?;

        // Convert the normal back to world space
        hit.normal = (self.to_local.matrix3.transpose() * hit.normal).normalize();
        Some(hit)
    }

    pub fn closest_point(&self, p: DVec3) -> DVec3 {
        let local = self.to_local.transform_point3(p);
        let c = self.geometry.closest_point(local);
        self.to_world.transform_point3(c)
    }

    pub fn bounds(&self) -> Aabb {
        self.bounds
    }
}
