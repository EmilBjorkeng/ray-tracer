use std::sync::atomic::{AtomicU64, Ordering};

use glam::{DVec3, DMat4};
use rayon::prelude::*;
use rand::{rngs::SmallRng, RngExt, SeedableRng};

use crate::ray::Ray;
use crate::scene::{Scene, EPS};
use crate::material::linear_to_srgb;
use crate::sky::{sky, ambient_colour};
use crate::object::Visibility;
use crate::console::command::Cheats;

const MAX_DEPTH: u32 = 16;
const SKY_SAMPLES: u32 = 32;
const REFLECTION_SAMPLES: u32 = 16;

const R2_U: f64 = 0.7548776662466927;
const R2_V: f64 = 0.5698402909980532;

static FRAME: AtomicU64 = AtomicU64::new(0);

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

fn direct_light(scene: &Scene, p: DVec3, n: DVec3) -> DVec3 {
    let mut direct = DVec3::ZERO;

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

    direct
}

fn indirect_light(scene: &Scene, p: DVec3, n: DVec3, samples: u32, rng: &mut SmallRng) -> DVec3 {
    let ambient = ambient_colour(scene.directional_light.as_ref());
    let offset_u = rng.random::<f64>();
    let offset_v = rng.random::<f64>();
    let mut sum = DVec3::ZERO;

    for i in 0..samples {
        let u = (offset_u + i as f64 * R2_U).fract();
        let v = (offset_v + i as f64 * R2_V).fract();
        let ray = Ray { origin: p, direction: cosine_direction(n, u, v) };

        match scene.closest_hit(&ray, EPS, f64::INFINITY, Visibility::SHADOW) {
            // Nothing in the way (sees the sky)
            None => sum += ambient,
            // Hit a surface (add the direct light it reflects)
            Some((hit, obj)) => {
                let mat = &obj.material;
                if mat.metallic < 1.0 {
                    let hit_p = ray.origin + ray.direction * hit.t;
                    let hit_n = if hit.normal.dot(ray.direction) > 0.0 { -hit.normal } else { hit.normal };
                    let hit_albedo = mat.albedo(hit.uv) * (1.0 - mat.metallic);
                    sum += hit_albedo * direct_light(scene, hit_p, hit_n);
                }
            }
        }
    }

    sum / samples as f64
}

fn trace_ray(scene: &Scene, cheats: &Cheats, ray: &Ray, mask: Visibility, depth: u32, rng: &mut SmallRng) -> DVec3 {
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
    let diffuse_albedo = albedo * (1.0 - mat.metallic);

    let diffuse = if cheats.fullbright {
        diffuse_albedo
    } else if mat.metallic < 1.0 {
        let samples = if depth == MAX_DEPTH { SKY_SAMPLES } else { REFLECTION_SAMPLES };
        let lit = direct_light(scene, p, n) + indirect_light(scene, p, n, samples, rng);
        diffuse_albedo * lit
    } else {
        DVec3::ZERO
    };

    if mat.metallic == 0.0 && mat.specular == 0.0 {
        return diffuse;
    }

    let f0 = DVec3::splat(mat.specular).lerp(albedo, mat.metallic);

    let d = ray.direction.normalize();
    let cos_theta = (-d).dot(n).clamp(0.0, 1.0);
    let f90 = (50.0 * f0.dot(DVec3::splat(1.0 / 3.0))).clamp(0.0, 1.0);
    let f = schlick(cos_theta, f0, f90);

    let r = reflect(d, n);
    let reflected = trace_ray(scene, cheats, &Ray { origin: p, direction: r }, Visibility::REFLECTION, depth - 1, rng);

    (DVec3::ONE - f) * diffuse + f * reflected
}

pub fn render(buffer: &mut [u32], width: usize, height: usize, camera: &Camera, scene: &Scene, cheats: &Cheats) {
    let frame = FRAME.fetch_add(1, Ordering::Relaxed);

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
                let mut rng = pixel_rng(x, y, frame);
                *pixel = to_u32(trace_ray(scene, cheats, &ray, Visibility::DIRECT, MAX_DEPTH, &mut rng));
            }
        });
}

fn pixel_rng(x: usize, y: usize, frame: u64) -> SmallRng {
    SmallRng::seed_from_u64(((x as u64) << 48) ^ ((y as u64) << 32) ^ frame)
}

fn cosine_direction(n: DVec3, u: f64, v: f64) -> DVec3 {
    let z = 1.0 - 2.0 * u;
    let r = (1.0 - z * z).max(0.0).sqrt();
    let phi = std::f64::consts::TAU * v;
    let dir = n + DVec3::new(r * phi.cos(), r * phi.sin(), z);
    if dir.length_squared() < 1e-12 { n } else { dir.normalize() }
}