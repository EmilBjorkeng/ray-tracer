use glam::{DVec2, DVec3};
use std::f64::consts::{PI, TAU};

use super::SurfaceHit;
use crate::ray::Ray;
use crate::geometry::Aabb;

pub(super) fn intersect(ray: &Ray, t_min: f64, t_max: f64) -> Option<SurfaceHit> {
    let o = ray.origin;
    let d = ray.direction;

    let a = d.dot(d);
    let h = o.dot(d);
    let c = o.dot(o) - 1.0;

    let discriminant = h * h - a * c;
    if discriminant < 0.0 {
        return None;
    }
    let sqrt_disc = discriminant.sqrt();

    let mut t = (-h - sqrt_disc) / a;
    if t < t_min || t > t_max {
        t = (-h + sqrt_disc) / a;
        if t < t_min || t > t_max {
            return None;
        }
    }

    let p = o + d * t;
    let normal = p;

    let u = 0.5 + normal.z.atan2(normal.x) / TAU;
    let v = 0.5 + normal.y.clamp(-1.0, 1.0).asin() / PI;

    Some(SurfaceHit { t, normal, uv: DVec2::new(u, v) })
}

pub(super) fn closest_point(p: DVec3) -> DVec3 {
    let len = p.length();
    if len <= 1.0 {
        p
    } else {
        p / len
    }
}

pub(super) fn bounds() -> Aabb {
    Aabb { min: -DVec3::ONE, max: DVec3::ONE }
}
