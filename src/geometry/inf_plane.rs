use glam::{DVec2, DVec3};

use super::SurfaceHit;
use crate::ray::Ray;
use crate::geometry::Aabb;

// The plane y = 0, normal +y
pub(super) fn intersect(ray: &Ray, t_min: f64, t_max: f64) -> Option<SurfaceHit> {
    let o = ray.origin;
    let d = ray.direction;

    // Parallel to the plane
    if d.y == 0.0 {
        return None;
    }

    let t = -o.y / d.y;

    if t < t_min || t > t_max {
        return None;
    }

    let p = o + d * t;

    Some(SurfaceHit { t, normal: DVec3::Y, uv: DVec2::new(p.x, p.z) })
}

pub(super) fn closest_point(p: DVec3) -> DVec3 {
    todo!("Inf plane closest_point")
}

pub(super) fn bounds() -> Aabb {
    todo!("Inf plane bounds")
}
