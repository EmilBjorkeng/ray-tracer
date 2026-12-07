use glam::{DVec3, DMat4};
use rayon::prelude::*;

use crate::ray::Ray;
use crate::scene::{Scene, EPS};
use crate::light::{AMBIENT, DirectionalLight};

pub struct Camera {
    pub pos: DVec3,
    pub cam_to_world: DMat4,
    pub half_w: f64,
    pub half_h: f64,
}

fn to_u32(c: DVec3) -> u32 {
    let c = c.clamp(DVec3::ZERO, DVec3::ONE);
    let f = |v: f64| (v.sqrt() * 255.0) as u32;
    (f(c.x) << 16) | (f(c.y) << 8) | f(c.z)
}

fn trace_ray(ray: &Ray, scene: &Scene) -> DVec3 {
    let Some((hit, obj)) = scene.closest_hit(ray, EPS, f64::INFINITY) else {
        return sky(ray.direction, scene.directional_light.as_ref());
    };

    let p = ray.origin + ray.direction * hit.t;

    let n = if hit.normal.dot(ray.direction) > 0.0 { -hit.normal } else { hit.normal };

    let mut direct = DVec3::ZERO;

    // Directional light (sun)
    if let Some(sun) = &scene.directional_light {
        direct += scene.light_contribution(
            p, n, sun.direction,
            f64::INFINITY,
            sun.intensity * sun.color,
        );
    }

    // Point lights
    for light in &scene.lights {
        let to_light = light.position - p;
        let dist = to_light.length();
        let falloff = 1.0 / (dist * dist);

        direct += scene.light_contribution(
            p, n, to_light / dist,
            dist - EPS,
            light.intensity * falloff * light.color,
        );
    }

    obj.material.albedo(hit.uv, n) * (AMBIENT + (1.0 - AMBIENT) * direct)
}

fn sky(dir: DVec3, sun: Option<&DirectionalLight>) -> DVec3 {
    let dir = dir.normalize();

    // Sky gradient
    let k = 0.5 * (dir.y + 1.0);
    let color = DVec3::ONE.lerp(DVec3::new(0.5, 0.7, 1.0), k);

    let Some(sun) = sun else {
        return color;
    };

    let cos_angle = dir.dot(sun.direction);

    // Sun
    let glow = cos_angle.max(0.0).powf(256.0);
    color + sun.color * sun.intensity * glow * 0.5
}

pub fn render(buffer: &mut [u32], width: usize, height: usize, camera: &Camera, scene: &Scene) {
    buffer
        .par_chunks_mut(width)
        .enumerate()
        .for_each(|(y, row)| {
            for (x, pixel) in row.iter_mut().enumerate() {
                let u = (2.0 * (x as f64 + 0.5) / width as f64 - 1.0) * camera.half_w;
                let v = (1.0 - 2.0 * (y as f64 + 0.5) / height as f64) * camera.half_h;

                let dir_cam = DVec3::new(u, v, -1.0);
                let dir = camera.cam_to_world.transform_vector3(dir_cam).normalize();

                *pixel = to_u32(trace_ray(&Ray { origin: camera.pos, direction: dir }, &scene));
            }
        });
}
