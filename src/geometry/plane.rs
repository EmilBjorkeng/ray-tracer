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

    let x = o.x + d.x * t;
    let z = o.z + d.z * t;

    if x.abs() > 1.0 || z.abs() > 1.0 {
        return None;
    }

    Some(SurfaceHit { t, normal: DVec3::Y, uv: DVec2::new(x, -z) })
}

pub(super) fn closest_point(p: DVec3) -> DVec3 {
    DVec3::new(p.x.clamp(-1.0, 1.0), 0.0, p.z.clamp(-1.0, 1.0))
}

pub(super) fn bounds() -> Aabb {
    Aabb { min: -DVec3::ONE, max: DVec3::ONE }
}
