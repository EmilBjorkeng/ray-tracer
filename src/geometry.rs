mod cube;
mod mesh;
mod plane;
mod inf_plane;
mod sphere;

pub use mesh::Mesh;

use crate::ray::Ray;
use glam::{DVec2, DVec3};

#[derive(Debug, Clone, Copy)]
pub struct SurfaceHit {
    pub t: f64,
    pub normal: DVec3,
    pub uv: DVec2,
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub enum Geometry {
    INFPlane,
    Plane,
    Sphere,
    Cube,
    Mesh(Mesh),
}

impl Geometry {
    pub fn intersect(&self, ray: &Ray, t_min: f64, t_max: f64) -> Option<SurfaceHit> {
        match self {
            Geometry::INFPlane => inf_plane::intersect(ray, t_min, t_max),
            Geometry::Plane => plane::intersect(ray, t_min, t_max),
            Geometry::Sphere => sphere::intersect(ray, t_min, t_max),
            Geometry::Cube => cube::intersect(ray, t_min, t_max),
            Geometry::Mesh(m) => m.intersect(ray, t_min, t_max),
        }
    }
}
