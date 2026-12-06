use glam::{DVec3, DVec2};

use super::SurfaceHit;
use crate::ray::Ray;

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
}
