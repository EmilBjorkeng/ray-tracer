use glam::{DQuat, DVec3, DVec2, EulerRot};
use minifb::{Key, Scale, Window, WindowOptions};
use std::time::Instant;
use std::f64::consts::PI;
use std::error::Error;

mod render;
mod geometry;
mod material;
mod object;
mod ray;
mod player;
mod physics;
mod scene;
mod text;
mod light;
mod fps;

use crate::render::render;
use crate::object::Object;
use crate::geometry::Geometry;
use crate::material::Material;
use crate::player::Player;
use crate::scene::Scene;
use crate::text::{draw_text, text_width};
use crate::light::{DirectionalLight, Light};
use crate::fps::FpsCounter;

const WIDTH: usize = 320;
const HEIGHT: usize = 180;
const FOV_DEG: f64 = 60.0;

pub const fn hex(rgb: u32) -> DVec3 {
    let r = ((rgb >> 16) & 0xFF) as f64 / 255.0;
    let g = ((rgb >> 8) & 0xFF) as f64 / 255.0;
    let b = (rgb & 0xFF) as f64 / 255.0;
    DVec3::new(r, g, b)
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut buffer = vec![0u32; WIDTH * HEIGHT];

    let options = WindowOptions {
        scale: Scale::X4,
        ..WindowOptions::default()
    };
    let mut window = Window::new("Ray tracer", WIDTH, HEIGHT, options)
        .expect("could not open window");
    window.set_target_fps(60);


    let half_h = (FOV_DEG.to_radians() / 2.0).tan();
    let half_w = half_h * WIDTH as f64 / HEIGHT as f64;

    let mut player = Player::new(DVec3::new(0.0, 0.0, 5.0), 0.0, 0.0);

    let objects = vec![
        Object::new(
            Geometry::Sphere,
            Material::solid(hex(0x10C0D4), 1.0),
            DVec3::new(0.0, 2.0, 0.0),
            DQuat::IDENTITY,
            DVec3::splat(1.0),
        ),
        Object::new(
            Geometry::Plane,
            Material::checker(hex(0xCCCCCC), hex(0x4D4D4D), 20, 0.0),
            DVec3::ZERO,
            DQuat::IDENTITY,
            DVec3::splat(10.0),
        ),
        Object::new(
            Geometry::Plane,
            Material::checker(hex(0xCCCCCC), hex(0x4D4D4D), 20, 0.0),
            //Material::image_texture("assets/capri.png", 0.0)?,
            DVec3::new(0.0, 10.0, -10.0),
            DQuat::from_euler(EulerRot::YXZ, 0.0, PI/2.0, 0.0),
            DVec3::splat(10.0),
        ),
    ];

    let sun = DirectionalLight {
        direction: DVec3::new(2.0, 4.0, 2.0).normalize(),
        intensity: 1.0,
        colour: DVec3::ONE,
    };

    let lights = vec![
        Light {
            position: DVec3::new(-2.0, 2.0, -2.0),
            intensity: 10.0,
            colour: DVec3::new(0.0, 0.0, 1.0),
        },
    ];

    let scene = Scene { objects, lights, directional_light: Some(sun) };

    let mut last = Instant::now();
    let mut fps_counter = FpsCounter::new();

    while window.is_open() && !window.is_key_down(Key::Escape) {
        let dt = last.elapsed().as_secs_f64();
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

        let camera = player.camera(half_w, half_h);

        render(&mut buffer, WIDTH, HEIGHT, &camera, &scene);

        let info = format!(
            "pos {:+.1} {:+.1} {:+.1}\nvel {:+.1} {:+.1} {:+.1}\nground {}",
            player.position.x, player.position.y, player.position.z,
            player.velocity.x, player.velocity.y, player.velocity.z,
            player.on_ground());
        draw_text(&mut buffer, WIDTH, 10, 10, &info, 0xFFFFFF, 1);

        let fps_string = format!("fps: {:.1}", fps_counter.fps);
        draw_text(&mut buffer, WIDTH, WIDTH - text_width(&fps_string, 1) - 10, 10, &fps_string, 0xFFFFFF, 1);

        window.update_with_buffer(&buffer, WIDTH, HEIGHT)
            .expect("could not update window");
    }

    Ok(())
}
