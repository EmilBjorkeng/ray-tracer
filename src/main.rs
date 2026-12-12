use glam::{DQuat, DVec2, DVec3, IVec2};
use minifb::{Key, Scale, Window, WindowOptions, KeyRepeat};
use std::time::Instant;
use std::f64::consts::FRAC_PI_2;
use std::error::Error;
// use std::path::Path;
// use image::imageops::FilterType;

mod render;
mod geometry;
mod material;
mod object;
mod ray;
mod player;
mod physics;
mod scene;
mod overlay;
mod light;
mod fps;
mod bvh;
mod sky;

use crate::render::render;
use crate::object::Object;
use crate::geometry::Geometry;
use crate::material::{Material, hex};
use crate::player::Player;
use crate::scene::Scene;
#[allow(unused_imports)]
use crate::overlay::{Overlay, Anchor, TextStyle, OverlayTexture};
use crate::light::{DirectionalLight, Light};
use crate::fps::FpsCounter;

const RENDER_WIDTH: usize = 320;
const RENDER_HEIGHT: usize = 180;
const OVERLAY_WIDTH: usize = 640;
const OVERLAY_HEIGHT: usize = 360;
const DISPLAY_WIDTH: usize = 1280;
const DISPLAY_HEIGHT: usize = 720;

const RENDER_TO_OVERLAY: usize = OVERLAY_WIDTH / RENDER_WIDTH;
const OVERLAY_TO_DISPLAY: usize = DISPLAY_WIDTH / OVERLAY_WIDTH;

const _: () = assert!(
    OVERLAY_WIDTH.is_multiple_of(RENDER_WIDTH) && OVERLAY_HEIGHT.is_multiple_of(RENDER_HEIGHT)
        && OVERLAY_WIDTH / RENDER_WIDTH == OVERLAY_HEIGHT / RENDER_HEIGHT
        && DISPLAY_WIDTH.is_multiple_of(OVERLAY_WIDTH) && DISPLAY_HEIGHT.is_multiple_of(OVERLAY_HEIGHT)
        && DISPLAY_WIDTH / OVERLAY_WIDTH == DISPLAY_HEIGHT / OVERLAY_HEIGHT
);

const FOV_DEG: f64 = 60.0;

fn upscale(src: &[u32], src_w: usize, src_h: usize, dst: &mut [u32], scale: usize) {
    let dst_w = src_w * scale;
    debug_assert_eq!(src.len(), src_w * src_h);
    debug_assert_eq!(dst.len(), dst_w * src_h * scale);

    for y in 0..src_h {
        let src_row = &src[y * src_w..(y + 1) * src_w];
        let first = y * scale * dst_w;

        // Build the first output row of this block
        for (x, &c) in src_row.iter().enumerate() {
            dst[first + x * scale..first + (x + 1) * scale].fill(c);
        }
        // Copy it into the remaining rows of the block
        for dy in 1..scale {
            dst.copy_within(first..first + dst_w, first + dy * dst_w);
        }
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut render_buffer = vec![0u32; RENDER_WIDTH * RENDER_HEIGHT];
    let mut overlay_buffer = vec![0u32; OVERLAY_WIDTH * OVERLAY_HEIGHT];
    let mut display_buffer = vec![0u32; DISPLAY_WIDTH * DISPLAY_HEIGHT];

    let options = WindowOptions {
        scale: Scale::X1,
        ..WindowOptions::default()
    };
    let mut window = Window::new("Ray tracer", DISPLAY_WIDTH, DISPLAY_HEIGHT, options)
        .expect("could not open window");
    window.set_target_fps(60);

    let mut overlay = Overlay::new(OVERLAY_WIDTH, OVERLAY_HEIGHT);

    let half_h = (FOV_DEG.to_radians() / 2.0).tan();
    let half_w = half_h * RENDER_WIDTH as f64 / RENDER_HEIGHT as f64;

    let mut player = Player::new(DVec3::new(0.0, 0.0, 5.0), 0.0, 0.0);

    let objects = vec![
        Object::new(Geometry::Plane, Material::checker(hex(0xE7E7E7), hex(0x959595), 30), DVec3::ZERO, DQuat::IDENTITY, DVec3::splat(20.0)),
        Object::new(Geometry::Plane, Material::solid(hex(0xD0D0D0)), DVec3::new(0.0, 5.0, -20.0), DQuat::from_rotation_x(FRAC_PI_2), DVec3::new(20.0, 1.0, 5.0)),
        Object::new(Geometry::Plane, Material::solid(hex(0xD0D0D0)), DVec3::new(0.0, 5.0, 20.0), DQuat::from_rotation_x(-FRAC_PI_2), DVec3::new(20.0, 1.0, 5.0)),
        Object::new(Geometry::Plane, Material::solid(hex(0xD0D0D0)), DVec3::new(-20.0, 5.0, 0.0), DQuat::from_rotation_z(-FRAC_PI_2), DVec3::new(5.0, 1.0, 20.0)),
        Object::new(Geometry::Plane, Material::solid(hex(0xD0D0D0)), DVec3::new(20.0, 5.0, 0.0), DQuat::from_rotation_z(FRAC_PI_2), DVec3::new(5.0, 1.0, 20.0)),
        Object::new(Geometry::Cube, Material::solid(hex(0xD0D0D0)), DVec3::new(-10.0, 4.0, -10.0), DQuat::IDENTITY, DVec3::new(1.0, 4.0, 1.0)),
        Object::new(Geometry::Cube, Material::solid(hex(0xD0D0D0)), DVec3::new(10.0, 4.0, -10.0), DQuat::IDENTITY, DVec3::new(1.0, 4.0, 1.0)),
        Object::new(Geometry::Cube, Material::solid(hex(0xD0D0D0)), DVec3::new(-10.0, 4.0, 10.0), DQuat::IDENTITY, DVec3::new(1.0, 4.0, 1.0)),
        Object::new(Geometry::Cube, Material::solid(hex(0xD0D0D0)), DVec3::new(10.0, 4.0, 10.0), DQuat::IDENTITY, DVec3::new(1.0, 4.0, 1.0)),

        Object::new(
            Geometry::Cube,
            Material::solid(hex(0xD0D0D0)),
            DVec3::new(0.0, 2.0, 0.0),
            DQuat::from_rotation_x(50f64.to_radians()),
            DVec3::new(4.0, 0.2, 4.0)),
    ];

    let directional_light = DirectionalLight {
        direction: DVec3::new(2.0, 4.0, 2.0).normalize(),
        intensity: 1.0,
        colour: DVec3::ONE,
    };

    let lights = vec![
        Light {
            position: DVec3::new(-2.0, 3.0, -2.0),
            intensity: 1.0,
            colour: DVec3::ONE,
        },
    ];

    let mut scene = Scene { objects, lights, directional_light: Some(directional_light) };

    /*let flashlight = OverlayTexture::load_scaled(
        Path::new("assets/textures/flashlight.png"), 0.5, FilterType::Nearest
    ).expect("assets/textures/flashlight.png");*/

    let mut last = Instant::now();
    let mut fps_counter = FpsCounter::new();

    while window.is_open() && !window.is_key_down(Key::Escape) {
        let dt = last.elapsed().as_secs_f64().min(0.1);
        last = Instant::now();
        fps_counter.update(dt);

        const TURN_SPEED: f64 = 1.5;

        // Turn
        let mut turn = DVec2::ZERO;
        if window.is_key_down(Key::Left)  { turn.x -= 1.0; }
        if window.is_key_down(Key::Right) { turn.x += 1.0; }
        if window.is_key_down(Key::Up)    { turn.y += 1.0; }
        if window.is_key_down(Key::Down)  { turn.y -= 1.0; }
        player.turn(turn.x * TURN_SPEED * dt, turn.y * TURN_SPEED * dt);

        // Walk
        let mut input = DVec2::ZERO;
        if window.is_key_down(Key::W) { input.y += 1.0; }
        if window.is_key_down(Key::S) { input.y -= 1.0; }
        if window.is_key_down(Key::D) { input.x += 1.0; }
        if window.is_key_down(Key::A) { input.x -= 1.0; }
        player.walk(input, dt);

        // Jump
        if window.is_key_down(Key::Space) { player.jump(); }

        player.update(&scene, dt);

        const INTENSITY_STEP: f64 = 0.05;
        const MAX_INTENSITY: f64 = 3.0;

        if let Some(light) = scene.directional_light.as_mut() {
            // Hold Shift for bigger steps
            let shift = window.is_key_down(Key::LeftShift) || window.is_key_down(Key::RightShift);
            let step = if shift { INTENSITY_STEP * 5.0 } else { INTENSITY_STEP };

            let mut changed = false;
            if window.is_key_pressed(Key::PageUp, KeyRepeat::Yes) {
                light.intensity = (light.intensity + step).min(MAX_INTENSITY);
                changed = true;
            }
            if window.is_key_pressed(Key::PageDown, KeyRepeat::Yes) {
                light.intensity = (light.intensity - step).max(0.0);
                changed = true;
            }

            if changed {
                window.set_title(&format!("Light intensity: {:.2}", light.intensity));
            }
        }

        let camera = player.camera(half_w, half_h);

        render(&mut render_buffer, RENDER_WIDTH, RENDER_HEIGHT, &camera, &scene);

        upscale(&render_buffer, RENDER_WIDTH, RENDER_HEIGHT, &mut overlay_buffer, RENDER_TO_OVERLAY);

        let info = format!(
            "pos {:+.1} {:+.1} {:+.1}\nvel {:+.1} {:+.1} {:+.1}\nground {}",
            player.position.x, player.position.y, player.position.z,
            player.velocity.x, player.velocity.y, player.velocity.z,
            player.on_ground()
        );

        overlay.text(Anchor::TopLeft, IVec2 {x: 10, y: 10}, info, TextStyle::default());
        overlay.text(Anchor::TopRight, IVec2 {x: 10, y: 10}, format!("fps: {:.1}", fps_counter.fps), TextStyle::default());
        // overlay.texture(Anchor::BottomRight, IVec2::new(0, 0), &flashlight);
        overlay.render(&mut overlay_buffer);

        upscale(&overlay_buffer, OVERLAY_WIDTH, OVERLAY_HEIGHT, &mut display_buffer, OVERLAY_TO_DISPLAY);

        window.update_with_buffer(&display_buffer, DISPLAY_WIDTH, DISPLAY_HEIGHT)
            .expect("could not update window");
    }

    Ok(())
}
