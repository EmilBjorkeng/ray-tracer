use glam::{DVec3, DVec2};

use super::SurfaceHit;
use crate::ray::Ray;
use crate::geometry::Aabb;

#[derive(Debug, Clone)]
pub struct Mesh {
    positions: Vec<DVec3>,
    uvs: Vec<DVec2>,
    faces: Vec<[u32; 3]>,
}

impl Mesh {
    pub(super) fn intersect(&self, ray: &Ray, t_min: f64, t_max: f64) -> Option<SurfaceHit> {
        todo!("Mesh intersection")
    }
    pub(super) fn closest_point(&self, p: DVec3) -> DVec3 {
        todo!("Mesh closest_point")
    }
    pub(super) fn bounds(&self) -> Aabb {
        todo!("Mesh bounds")
    }
}
