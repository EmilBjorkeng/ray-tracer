use glam::{DVec2, DVec3};

use super::SurfaceHit;
use crate::ray::Ray;
use crate::geometry::Aabb;

pub(super) fn intersect(ray: &Ray, t_min: f64, t_max: f64) -> Option<SurfaceHit> {
    let o = ray.origin;
    let inv_d = ray.direction.recip();

    let t0 = (-DVec3::ONE - o) * inv_d;
    let t1 = (DVec3::ONE - o) * inv_d;

    let t_near = t0.min(t1);
    let t_far = t0.max(t1);

    let t_enter = t_near.max_element();
    let t_exit = t_far.min_element();

    if t_enter > t_exit || t_exit < t_min || t_enter > t_max {
        return None;
    }

    let t = if t_enter >= t_min { t_enter } else { t_exit };
    if t > t_max {
        return None;
    }

    let p = o + ray.direction * t;

    let a = p.abs();
    let (normal, uv) = if a.x >= a.y && a.x >= a.z {
        (DVec3::new(p.x.signum(), 0.0, 0.0), DVec2::new(p.z, p.y))
    } else if a.y >= a.z {
        (DVec3::new(0.0, p.y.signum(), 0.0), DVec2::new(p.x, p.z))
    } else {
        (DVec3::new(0.0, 0.0, p.z.signum()), DVec2::new(p.x, p.y))
    };

    Some(SurfaceHit { t, normal, uv })
}

pub(super) fn closest_point(p: DVec3) -> DVec3 {
    p.clamp(-DVec3::ONE, DVec3::ONE)
}

pub(super) fn bounds() -> Aabb {
    Aabb { min: -DVec3::ONE, max: DVec3::ONE }
}
