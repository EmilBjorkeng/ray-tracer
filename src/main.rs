use glam::{DQuat, DVec3};
use minifb::{Key, Scale, Window, WindowOptions};
use std::time::Instant;

mod render;
mod camera;
mod geometry;
mod material;
mod object;
mod ray;

use crate::render::render;
use crate::camera::CameraController;
use crate::object::Object;
use crate::geometry::Geometry;
use crate::material::Material;

const WIDTH: usize = 320;
const HEIGHT: usize = 180;
const FOV_DEG: f64 = 60.0;

pub const fn hex(rgb: u32) -> DVec3 {
    let r = ((rgb >> 16) & 0xFF) as f64 / 255.0;
    let g = ((rgb >> 8) & 0xFF) as f64 / 255.0;
    let b = (rgb & 0xFF) as f64 / 255.0;
    DVec3::new(r, g, b)
}

fn main() {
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

    let mut controller = CameraController {
        pos: DVec3::new(0.0, 2.5, 5.0),
        yaw: 0.0,
        pitch: -0.2,
    };

    let objects = vec![
        Object::new(
            Geometry::Sphere,
            Material::solid(hex(0x10C0D4)),
            DVec3::new(0.0, 2.0, 0.0),
            DQuat::IDENTITY,
            DVec3::splat(1.0),
        ),
        Object::new(
            Geometry::Plane,
            Material::solid_checker(hex(0xCCCCCC), hex(0x4D4D4D), 1.0),
            DVec3::ZERO,
            DQuat::IDENTITY,
            DVec3::splat(10.0),
        ),
    ];

    let light = DVec3::new(1.0, 2.0, 1.0).normalize();

    let mut last = Instant::now();
    while window.is_open() && !window.is_key_down(Key::Escape) {
        let dt = last.elapsed().as_secs_f64();
        last = Instant::now();

        controller.update(&window, dt);
        let camera = controller.camera(half_w, half_h);

        render(&mut buffer, WIDTH, HEIGHT, &camera, &objects, light);
        window.update_with_buffer(&buffer, WIDTH, HEIGHT)
            .expect("could not update window");
    }
}
