use glam::DVec3;

use crate::object::{Object, Visibility};
use crate::light::{DirectionalLight, Light};
use crate::ray::Ray;
use crate::geometry::{Aabb, SurfaceHit};
use crate::sky::ambient;
use crate::bvh::Bvh;

pub const EPS: f64 = 1e-6;

pub struct View {
    pub eye: DVec3,
    pub forward: DVec3,
    pub fov: f64,
    pub max_range: f64,
}

pub struct Scene {
    pub static_objects: Vec<Object>,
    pub static_bvh: Option<Bvh>,
    pub dynamic_objects: Vec<Object>,
    pub lights: Vec<Light>,
    pub directional_light: Option<DirectionalLight>,
}

impl Scene {
    pub fn new(
        static_objects: Vec<Object>,
        dynamic_objects: Vec<Object>,
        lights: Vec<Light>,
        directional_light: Option<DirectionalLight>,
    ) -> Self {
        let bounds: Vec<Aabb> = static_objects.iter().map(|obj| obj.bounds()).collect();
        let static_bvh = (!bounds.is_empty()).then(|| Bvh::build(&bounds));
        Self { static_objects, static_bvh, dynamic_objects, lights, directional_light }
    }

    pub fn closest_hit_filtered(&self, ray: &Ray, t_min: f64, t_max: f64, skip: impl Fn(&Object) -> bool) -> Option<(SurfaceHit, &Object)> {
        let mut closest = t_max;
        let mut best = None;

        for obj in self.dynamic_objects.iter().filter(|obj| !skip(obj)) {
            if let Some(hit) = obj.intersect(ray, t_min, closest) {
                closest = hit.t;
                best = Some((hit, obj));
            }
        }

        if let Some(bvh) = &self.static_bvh {
            let found = bvh.intersect(ray, t_min, closest, |i, limit| {
                let obj = &self.static_objects[i];
                if skip(obj) {
                    return None;
                }
                let hit = obj.intersect(ray, t_min, limit)?;
                Some((hit.t, (hit, obj)))
            });
            if let Some((_, pair)) = found {
                best = Some(pair);
            }
        }
        best
    }

    pub fn closest_hit(&self, ray: &Ray, t_min: f64, t_max: f64, mask: Visibility) -> Option<(SurfaceHit, &Object)> {
        self.closest_hit_filtered(ray, t_min, t_max, |obj| !obj.visibility.intersects(mask))
    }

    pub fn any_hit_filtered(&self, ray: &Ray, t_min: f64, t_max: f64, skip: impl Fn(&Object) -> bool) -> bool {
        let blocks = |obj: &Object| !skip(obj) && obj.intersect(ray, t_min, t_max).is_some();

        self.dynamic_objects.iter().any(|obj| blocks(obj))
            || self.static_bvh.as_ref().is_some_and(|bvh| {
                bvh.any_hit(ray, t_min, t_max, |i| blocks(&self.static_objects[i]))
            })
    }

    pub fn any_hit(&self, ray: &Ray, t_min: f64, t_max: f64, mask: Visibility) -> bool {
        self.any_hit_filtered(ray, t_min, t_max, |obj| !obj.visibility.intersects(mask))
    }

    pub fn in_shadow(&self, origin: DVec3, l: DVec3, max_t: f64, skip: impl Fn(&Object) -> bool) -> bool {
        let ray = Ray { origin, direction: l };
        self.any_hit_filtered(&ray, EPS, max_t, |obj| {
            !obj.visibility.intersects(Visibility::SHADOW) || skip(obj)
        })
    }

    pub fn light_contribution(&self, p: DVec3, n: DVec3, l: DVec3, max_t: f64, radiance: DVec3) -> DVec3 {
        let diffuse = n.dot(l).max(0.0);
        if diffuse <= 0.0 || self.in_shadow(p + n * EPS, l, max_t, |_| false) {
            return DVec3::ZERO;
        }
        diffuse * radiance
    }

    fn target_contribution(&self, p: DVec3, l: DVec3, max_t: f64, radiance: DVec3, skip: impl Fn(&Object) -> bool) -> f64 {
        if self.in_shadow(p, l, max_t, skip) {
            0.0
        } else {
            luminance(radiance)
        }
    }

    pub fn light_at(&self, p: DVec3, skip: impl Fn(&Object) -> bool) -> f64 {
        let mut light = ambient(self.directional_light.as_ref());

        if let Some(sun) = &self.directional_light {
            light += self.target_contribution(p, sun.direction, f64::INFINITY, sun.colour * sun.intensity, &skip);
        }

        for pointlight in &self.lights {
            let to_pointlight = pointlight.position - p;
            let dist2 = to_pointlight.length_squared().max(0.01);
            let dist = dist2.sqrt();
            light += self.target_contribution(
                p, to_pointlight / dist, dist, pointlight.colour * pointlight.intensity / dist2, &skip,
            );
        }
        light
    }

    pub fn is_visible(&self, view: &View, target: DVec3, skip: impl Fn(&Object) -> bool) -> bool {
        let to_target = target - view.eye;
        let distance = to_target.length();
        if distance < EPS {
            return true;
        }
        if distance > view.max_range {
            return false;
        }
        let direction = to_target / distance;
        if view.forward.dot(direction) < (view.fov / 2.0).cos() {
            return false;
        }
        !self.any_hit_filtered(&Ray { origin: view.eye, direction }, EPS, distance, skip)
    }
}

fn luminance(rgb: DVec3) -> f64 {
    rgb.dot(DVec3::new(0.2126, 0.7152, 0.0722))
}