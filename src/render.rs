use glam::{DVec3, DMat4};
use rayon::prelude::*;

use crate::ray::Ray;
use crate::scene::{Scene, EPS};
use crate::material::linear_to_srgb;
use crate::sky::{sky, ambient};
use crate::object::Visibility;
use crate::console::command::Cheats;

const MAX_DEPTH: u32 = 16;

pub struct Camera {
    pub pos: DVec3,
    pub cam_to_world: DMat4,
    pub half_w: f64,
    pub half_h: f64,
}

fn to_u32(c: DVec3) -> u32 {
    let c = c.clamp(DVec3::ZERO, DVec3::ONE);
    let f = |v: f64| (linear_to_srgb(v) * 255.0 + 0.5) as u32;
    (f(c.x) << 16) | (f(c.y) << 8) | f(c.z)
}

fn reflect(d: DVec3, n: DVec3) -> DVec3 {
    d - 2.0 * d.dot(n) * n
}

fn schlick(cos_theta: f64, f0: DVec3, f90: f64) -> DVec3 {
    f0 + (DVec3::splat(f90) - f0) * (1.0 - cos_theta).powi(5)
}

fn trace_ray(scene: &Scene, cheats: &Cheats, ray: &Ray, mask: Visibility, depth: u32) -> DVec3 {
    if depth == 0 {
        return DVec3::ZERO;
    }

    let Some((hit, obj)) = scene.closest_hit(ray, EPS, f64::INFINITY, mask) else {
        return sky(ray.direction, scene.directional_light.as_ref());
    };

    let mat = &obj.material;
    let p = ray.origin + ray.direction * hit.t;
    let n = if hit.normal.dot(ray.direction) > 0.0 { -hit.normal } else { hit.normal };

    let albedo = mat.albedo(hit.uv);

    let diffuse;
    if !cheats.fullbright {
        let mut direct = DVec3::ZERO;
        if mat.metallic < 1.0 {
            // Directional light (sun)
            if let Some(directional_light) = &scene.directional_light {
                direct += scene.light_contribution(
                    p, n, directional_light.direction,
                    f64::INFINITY,
                    directional_light.intensity * directional_light.colour,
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
                    light.intensity * falloff * light.colour,
                );
            }
        }

        let ambient = ambient(scene.directional_light.as_ref());
        let lit = ambient + (1.0 - ambient) * direct;
        diffuse = albedo * (1.0 - mat.metallic) * lit;
    }
    else {
        diffuse = albedo * (1.0 - mat.metallic);
    }

    if mat.metallic == 0.0 && mat.specular == 0.0 {
        return diffuse;
    }

    let f0 = DVec3::splat(mat.specular).lerp(albedo, mat.metallic);

    let d = ray.direction.normalize();
    let cos_theta = (-d).dot(n).clamp(0.0, 1.0);
    let f90 = (50.0 * f0.dot(DVec3::splat(1.0 / 3.0))).clamp(0.0, 1.0);
    let f = schlick(cos_theta, f0, f90);

    let r = reflect(d, n);
    let reflected = trace_ray(scene, cheats, &Ray { origin: p, direction: r }, Visibility::REFLECTION, depth - 1);

    (DVec3::ONE - f) * diffuse + f * reflected
}

pub fn render(buffer: &mut [u32], width: usize, height: usize, camera: &Camera, scene: &Scene, cheats: &Cheats) {
    buffer
        .par_chunks_mut(width)
        .enumerate()
        .for_each(|(y, row)| {
            for (x, pixel) in row.iter_mut().enumerate() {
                let u = (2.0 * (x as f64 + 0.5) / width as f64 - 1.0) * camera.half_w;
                let v = (1.0 - 2.0 * (y as f64 + 0.5) / height as f64) * camera.half_h;

                let dir_cam = DVec3::new(u, v, -1.0);
                let dir = camera.cam_to_world.transform_vector3(dir_cam).normalize();

                let ray = Ray { origin: camera.pos, direction: dir };
                *pixel = to_u32(trace_ray(scene, cheats, &ray, Visibility::DIRECT, MAX_DEPTH));
            }
        });
}