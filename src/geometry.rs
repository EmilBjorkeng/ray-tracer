use glam::{DVec2, DVec3, DAffine3};

mod inf_plane;
mod plane;
mod sphere;
mod cube;
mod mesh;

pub use mesh::Mesh;

use crate::ray::Ray;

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
    pub fn closest_point(&self, p: DVec3) -> DVec3 {
        match self {
            Geometry::INFPlane => inf_plane::closest_point(p),
            Geometry::Plane => plane::closest_point(p),
            Geometry::Sphere => sphere::closest_point(p),
            Geometry::Cube => cube::closest_point(p),
            Geometry::Mesh(m) => m.closest_point(p),
        }
    }
    pub fn bounds(&self) -> Aabb {
        match self {
            Geometry::INFPlane => inf_plane::bounds(),
            Geometry::Plane => plane::bounds(),
            Geometry::Sphere => sphere::bounds(),
            Geometry::Cube => cube::bounds(),
            Geometry::Mesh(m) => m.bounds(),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Aabb {
    pub min: DVec3,
    pub max: DVec3,
}

impl Aabb {
    pub fn overlaps(&self, other: &Aabb) -> bool {
        self.min.cmple(other.max).all() && self.max.cmpge(other.min).all()
    }

    pub fn transformed(&self, m: &DAffine3) -> Aabb {
        let mut min = DVec3::INFINITY;
        let mut max = DVec3::NEG_INFINITY;
        for i in 0..8 {
            let corner = DVec3::new(
                if i & 1 == 0 { self.min.x } else { self.max.x },
                if i & 2 == 0 { self.min.y } else { self.max.y },
                if i & 4 == 0 { self.min.z } else { self.max.z },
            );
            let w = m.transform_point3(corner);
            min = min.min(w);
            max = max.max(w);
        }
        Aabb { min, max }
    }
}
