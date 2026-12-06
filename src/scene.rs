use glam::{DVec3};

use crate::object::Object;
use crate::ray::Ray;
use crate::geometry::SurfaceHit;

pub struct Scene {
    pub objects: Vec<Object>,
    pub light: DVec3,
}

impl Scene {
    pub fn closest_hit(&self, ray: &Ray, t_min: f64, t_max: f64) -> Option<(SurfaceHit, &Object)> {
        let mut closest = t_max;
        let mut best = None;
        for obj in &self.objects {
            if let Some(hit) = obj.intersect(ray, t_min, closest) {
                closest = hit.t;
                best = Some((hit, obj));
            }
        }
        best
    }

    pub fn any_hit(&self, ray: &Ray, t_min: f64, t_max: f64) -> bool {
        self.objects.iter().any(|obj| obj.intersect(ray, t_min, t_max).is_some())
    }
}