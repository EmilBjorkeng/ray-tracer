use glam::DVec3;

use crate::light::DirectionalLight;

const DUSK_START: f64 = 0.1;
const DUSK_END: f64 = 0.4;

const DAY_AMBIENT: f64 = 0.1;
const NIGHT_AMBIENT: f64 = 0.0;

fn day_amount(light: Option<&DirectionalLight>) -> f64 {
    match light {
        None => 0.0,
        Some(light) => smoothstep(DUSK_START, DUSK_END, light.intensity),
    }
}

pub fn ambient(light: Option<&DirectionalLight>) -> f64 {
    NIGHT_AMBIENT + (DAY_AMBIENT - NIGHT_AMBIENT) * day_amount(light)
}

pub fn ambient_colour(light: Option<&DirectionalLight>) -> DVec3 {
    let sky = day_gradient(DVec3::new(0.0, 0.5, 0.0));
    let brightness = sky.dot(DVec3::new(0.2126, 0.7152, 0.0722));
    sky / brightness * ambient(light)
}

pub fn sky(dir: DVec3, light: Option<&DirectionalLight>) -> DVec3 {
    let dir = dir.normalize();
    let day = day_amount(light);

    let mut colour = night_gradient(dir).lerp(day_gradient(dir), day);

    if let Some(light) = light {
        // Fade sun and moon out as they go below the horizon
        let above = smoothstep(-0.02, 0.02, light.direction.y);

        colour += sun(dir, light.direction, light.colour * light.intensity) * day * above;
        colour += moon(dir, light.direction) * (1.0 - day) * above;
    }

    colour
}

fn day_gradient(dir: DVec3) -> DVec3 {
    let k = 0.5 * (dir.y + 1.0);
    DVec3::ONE.lerp(DVec3::new(0.5, 0.7, 1.0), k)
}

fn night_gradient(dir: DVec3) -> DVec3 {
    let k = 0.5 * (dir.y + 1.0);
    DVec3::new(0.006, 0.0075, 0.0125).lerp(DVec3::new(0.001, 0.001, 0.002), k)
}

fn smoothstep(edge0: f64, edge1: f64, x: f64) -> f64 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn angle_between(a: DVec3, b: DVec3) -> f64 {
    a.dot(b).clamp(-1.0, 1.0).acos()
}

fn disc(angle: f64, radius: f64, edge: f64) -> f64 {
    1.0 - smoothstep(radius - edge, radius, angle)
}

fn sun(dir: DVec3, sun_dir: DVec3, colour: DVec3) -> DVec3 {
    const RADIUS: f64 = 0.02;
    const EDGE: f64 = 0.002;
    const DISC_BRIGHTNESS: f64 = 5.0;
    const GLOW_STRENGTH: f64 = 0.5;
    const GLOW_POWER: f64 = 256.0;

    let angle = angle_between(dir, sun_dir);
    let coverage = disc(angle, RADIUS, EDGE);
    let glow = dir.dot(sun_dir).max(0.0).powf(GLOW_POWER);

    colour * (coverage * DISC_BRIGHTNESS + glow * GLOW_STRENGTH)
}

fn moon(dir: DVec3, moon_dir: DVec3) -> DVec3 {
    const COLOUR: DVec3 = DVec3::new(0.9, 0.9, 1.0);
    const RADIUS: f64 = 0.02;
    const EDGE: f64 = 0.002;
    const BRIGHTNESS: f64 = 0.8;
    const HALO_STRENGTH: f64 = 0.004;
    const HALO_FALLOFF: f64 = 15.0;

    let angle = angle_between(dir, moon_dir);
    let coverage = disc(angle, RADIUS, EDGE);
    let halo = (-(angle - RADIUS).max(0.0) * HALO_FALLOFF).exp() * HALO_STRENGTH;

    COLOUR * (coverage * BRIGHTNESS + halo)
}
