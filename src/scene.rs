use glam::DVec3;

use crate::object::{Object, Visibility};
use crate::light::{DirectionalLight, Light};
use crate::ray::Ray;
use crate::geometry::SurfaceHit;

pub const EPS: f64 = 1e-6;

pub struct View {
    pub eye: DVec3,
    pub forward: DVec3,
    pub fov: f64,
    pub max_range: f64,
}

pub struct Scene {
    pub objects: Vec<Object>,
    pub lights: Vec<Light>,
    pub directional_light: Option<DirectionalLight>,
}

impl Scene {
    pub fn closest_hit_filtered(&self, ray: &Ray, t_min: f64, t_max: f64, skip: impl Fn(&Object) -> bool) -> Option<(SurfaceHit, &Object)> {
        let mut closest = t_max;
        let mut best = None;
        for obj in self.objects.iter().filter(|o| !skip(o)) {
            if let Some(hit) = obj.intersect(ray, t_min, closest) {
                closest = hit.t;
                best = Some((hit, obj));
            }
        }
        best
    }

    pub fn closest_hit(&self, ray: &Ray, t_min: f64, t_max: f64, mask: Visibility) -> Option<(SurfaceHit, &Object)> {
        self.closest_hit_filtered(ray, t_min, t_max, |obj| !obj.visibility.intersects(mask))
    }

    pub fn any_hit_filtered(&self, ray: &Ray, t_min: f64, t_max: f64, skip: impl Fn(&Object) -> bool) -> bool {
        self.objects
            .iter()
            .filter(|obj| !skip(obj))
            .any(|obj| obj.intersect(ray, t_min, t_max).is_some())
    }

    pub fn any_hit(&self, ray: &Ray, t_min: f64, t_max: f64, mask: Visibility) -> bool {
        self.any_hit_filtered(ray, t_min, t_max, |obj| !obj.visibility.intersects(mask))
    }

    pub fn light_contribution(&self, p: DVec3, n: DVec3, l: DVec3, max_t: f64, radiance: DVec3) -> DVec3 {
        let diffuse = n.dot(l).max(0.0);
        if diffuse <= 0.0 {
            return DVec3::ZERO;
        }
        let shadow_ray = Ray { origin: p + n * EPS, direction: l };
        if self.any_hit(&shadow_ray, EPS, max_t, Visibility::SHADOW) {
            DVec3::ZERO
        } else {
            diffuse * radiance
        }
    }

    pub fn any_visible(&self, view: &View, targets: impl IntoIterator<Item = DVec3>, skip: impl Fn(&Object) -> bool) -> bool {
        let cos_half_fov = (view.fov / 2.0).cos();

        for target in targets {
            let to_target = target - view.eye;
            let t_max = to_target.length();
            if t_max < EPS {
                return true;
            }

            // Range
            if t_max > view.max_range {
                continue;
            }

            // Cone
            let direction = to_target / t_max;
            if view.forward.dot(direction) < cos_half_fov {
                continue;
            }

            if !self.any_hit_filtered(&Ray { origin: view.eye, direction }, EPS, t_max, &skip) {
                return true;
            }
        }
        false
    }
}
