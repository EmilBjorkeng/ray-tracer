use glam::{DAffine3, DVec3, DQuat};

use crate::geometry::{Geometry, SurfaceHit, Aabb};
use crate::material::Material;
use crate::ray::Ray;

#[derive(Debug, Clone)]
pub struct Object {
    position: DVec3,
    rotation: DQuat,
    scale: DVec3,

    pub geometry: Geometry,
    pub material: Material,

    to_world: DAffine3,
    to_local: DAffine3,
}

impl Object {
    pub fn new(geometry: Geometry, material: Material, position: DVec3, rotation: DQuat, scale: DVec3) -> Self {
        let to_world = DAffine3::from_scale_rotation_translation(scale, rotation, position);
        Object {
            position, rotation, scale,
            geometry, material,
            to_world, to_local: to_world.inverse(),
        }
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
        self.geometry.bounds().transformed(&self.to_world)
    }
}
