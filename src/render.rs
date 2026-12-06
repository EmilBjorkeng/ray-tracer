use glam::{DVec3};
use rayon::prelude::*;

use crate::object::Object;
use crate::camera::Camera;
use crate::ray::Ray;
use crate::geometry::SurfaceHit;

fn to_u32(c: DVec3) -> u32 {
    let c = c.clamp(DVec3::ZERO, DVec3::ONE);
    let f = |v: f64| (v.sqrt() * 255.0) as u32;
    (f(c.x) << 16) | (f(c.y) << 8) | f(c.z)
}

fn hit_ground(origin: DVec3, dir: DVec3) -> Option<f64> {
    if dir.y >= -1e-6 {
        return None;
    }
    let t = -origin.y / dir.y;
    (t > 1e-4).then_some(t)
}

const EPS: f64 = 1e-6;
const AMBIENT: f64 = 0.1;

fn closest_hit<'a>(
    objects: &'a [Object],
    ray: &Ray,
    t_min: f64,
    t_max: f64,
) -> Option<(SurfaceHit, &'a Object)> {
    let mut closest = t_max;
    let mut best = None;
    for obj in objects {
        if let Some(hit) = obj.intersect(ray, t_min, closest) {
            closest = hit.t;
            best = Some((hit, obj));
        }
    }
    best
}

// For shadows: is anything in the way at all?
fn occluded(objects: &[Object], ray: &Ray, t_min: f64, t_max: f64) -> bool {
    objects.iter().any(|obj| obj.intersect(ray, t_min, t_max).is_some())
}

fn trace_ray(ray: &Ray, objects: &[Object], light: DVec3) -> DVec3 {
    let Some((hit, obj)) = closest_hit(objects, ray, EPS, f64::INFINITY) else {
        return sky(ray.direction);
    };

    let p = ray.origin + ray.direction * hit.t;

    let n = if hit.normal.dot(ray.direction) > 0.0 { -hit.normal } else { hit.normal };

    let diffuse = n.dot(light).max(0.0);

    let shadow_ray = Ray { origin: p + n * EPS, direction: light };
    let lit = diffuse > 0.0 && !occluded(objects, &shadow_ray, EPS, f64::INFINITY);
    let direct = if lit { diffuse } else { 0.0 };

    obj.material.albedo(hit.uv, p, n) * (AMBIENT + (1.0 - AMBIENT) * direct)
}

fn sky(dir: DVec3) -> DVec3 {
    let k = 0.5 * (dir.y + 1.0);
    DVec3::ONE.lerp(DVec3::new(0.5, 0.7, 1.0), k)
}

pub fn render(buffer: &mut [u32], width: usize, height: usize, camera: &Camera, objects: &[Object], light: DVec3) {
    buffer
        .par_chunks_mut(width)
        .enumerate()
        .for_each(|(y, row)| {
            for (x, pixel) in row.iter_mut().enumerate() {
                let u = (2.0 * (x as f64 + 0.5) / width as f64 - 1.0) * camera.half_w;
                let v = (1.0 - 2.0 * (y as f64 + 0.5) / height as f64) * camera.half_h;

                let dir_cam = DVec3::new(u, v, -1.0);
                let dir = camera.cam_to_world.transform_vector3(dir_cam).normalize();

                *pixel = to_u32(trace_ray(&Ray { origin: camera.pos, direction: dir }, &objects, light));
            }
        });
}
