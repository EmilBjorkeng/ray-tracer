use entity::EntityIdManager;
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
mod creature;
mod simple_creature;
mod debug;
mod pathfinding;
mod body;
mod entity;
mod console;
mod command;
mod text_input;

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
use crate::creature::{Creature, Senses};
use crate::simple_creature::SimpleCreature;
use crate::debug::DebugDraw;
use crate::physics::Capsule;
use crate::pathfinding::Pathfinder;
use crate::console::Console;
use crate::command::{Command, DebugMode, HELP_TEXT};
use crate::text_input::TypedChars;

const RENDER_WIDTH: usize = 320;
const RENDER_HEIGHT: usize = 180;
const OVERLAY_WIDTH: usize = 1280;
const OVERLAY_HEIGHT: usize = 720;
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
const VIEW_MARGIN: f64 = 1.35;

fn upscale(src: &[u32], src_w: usize, src_h: usize, dst: &mut [u32], scale: usize) {
    let dst_w = src_w * scale;
    debug_assert_eq!(src.len(), src_w * src_h);
    debug_assert_eq!(dst.len(), dst_w * src_h * scale);

    if scale == 1 {
        dst.copy_from_slice(src);
        return;
    }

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
    let player_view_fov = 2.0 * (half_w * VIEW_MARGIN).atan();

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
        Object::new(Geometry::Cube, Material::solid(hex(0xB8C4D6)), DVec3::new(0.0, 1.5, -17.0), DQuat::IDENTITY, DVec3::new(6.0, 1.5, 3.0)),
        Object::new(Geometry::Cube, Material::solid(hex(0xD6C4A8)), DVec3::new(0.0, 1.359551, -10.052668), DQuat::from_rotation_x(0.358771), DVec3::new(1.5, 0.15, 4.272002)),
        Object::new(Geometry::Cube, Material::solid(hex(0xB8C4D6)), DVec3::new(17.0, 1.5, -17.0), DQuat::IDENTITY, DVec3::new(3.0, 1.5, 3.0)),
        Object::new(Geometry::Cube, Material::solid(hex(0xA8D0B0)), DVec3::new(10.0, 2.85, -17.5), DQuat::IDENTITY, DVec3::new(4.0, 0.15, 1.5)),
        Object::new(Geometry::Cube, Material::solid(hex(0xC8B8D8)), DVec3::new(16.5, 1.365836, -11.067082), DQuat::from_rotation_x(0.463648), DVec3::new(1.5, 0.15, 3.354102)),
        Object::new(Geometry::Cube, Material::solid(hex(0xD8A8A8)), DVec3::new(-17.0, 1.4, 4.0), DQuat::IDENTITY, DVec3::new(3.0, 0.2, 2.0)),
        Object::new(Geometry::Cube, Material::solid(hex(0xB8C4D6)), DVec3::new(-16.5, 1.0, 16.0), DQuat::IDENTITY, DVec3::new(2.5, 1.0, 3.0)),
        Object::new(Geometry::Cube, Material::solid(hex(0xE0A060)), DVec3::new(-13.37, 0.91, 16.0), DQuat::from_rotation_z(-0.927295), DVec3::new(1.25, 0.15, 1.0)),
        Object::new(Geometry::Cube, Material::solid(hex(0xB0B0E0)), DVec3::new(10.5, 0.5, 15.5), DQuat::IDENTITY, DVec3::new(2.5, 0.5, 3.5)),
        Object::new(Geometry::Cube, Material::solid(hex(0xB0B0E0)), DVec3::new(16.2, 0.5, 15.5), DQuat::IDENTITY, DVec3::new(2.8, 0.5, 3.5)),
        Object::new(Geometry::Cube, Material::solid(hex(0xD6C4A8)), DVec3::new(6.03638, 0.354479, 15.5), DQuat::from_rotation_z(0.244979), DVec3::new(2.061553, 0.15, 1.5)),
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
    let mut entity_id_manager = EntityIdManager::new();

    let typed_chars = TypedChars::attach(&mut window);
    let mut console = Console::default();
    let mut debug = DebugDraw::new();
    let mut debug_state: DebugMode = DebugMode::Off;

    let mut player = Player::new(
        entity_id_manager.next(),
        DVec3::new(0.0, 0.0, 5.0),
        0.0, 0.0
    );

    let mut creatures = vec![
        Creature::new(entity_id_manager.next(), Box::new(SimpleCreature::new()), &mut scene.objects, DVec3::new(0.0, 0.0, 0.0)),
    ];

    let pathfinder = Pathfinder::build(&scene, DVec2::splat(-20.0), DVec2::splat(20.0), &creatures[0].hitbox());

    /*let flashlight = OverlayTexture::load_scaled(
        Path::new("assets/textures/flashlight.png"), 0.5, FilterType::Nearest
    ).expect("assets/textures/flashlight.png");*/

    let mut last = Instant::now();
    let mut fps_counter = FpsCounter::new();
    let start = Instant::now();

    while window.is_open() && !window.is_key_down(Key::Escape) {
        let dt = last.elapsed().as_secs_f64().min(0.1);
        last = Instant::now();
        fps_counter.update(dt);
        let time = start.elapsed().as_secs_f64();

        let typed = typed_chars.take();

        if let Some(command) = console.handle_input(&window, &typed) {
            match command {
                Command::Help => console.print(HELP_TEXT),
                Command::Clear => console.clear(),
                Command::Teleport { x, y, z } => {
                    player.position = DVec3::new(x, y, z);
                    player.velocity = DVec3::ZERO;

                    console.print(&format!("teleported to {x} {y} {z}"));
                }
                Command::TeleportRelative { dx, dy, dz } => {
                    player.position += DVec3::new(dx, dy, dz);
                    player.velocity = DVec3::ZERO;

                    let DVec3 { x, y, z } = player.position;
                    console.print(&format!("teleported to {x:.1} {y:.1} {z:.1}"));
                }
                Command::Debug(mode) => {
                    debug_state = mode;
                    debug.enabled = mode != DebugMode::Off;

                    console.print(&format!("debug mode: {mode:?}"));
                }
                Command::GetPosition(id) => {
                    let position = if player.id == id {
                        Some(player.position)
                    } else {
                        creatures.iter().find(|c| c.id == id).map(|c| c.motion.position)
                    };

                    match position {
                        Some(p) => console.print(&format!("{:.1} {:.1} {:.1}", p.x, p.y, p.z)),
                        None => console.print(&format!("no entity with the id {id}")),
                    }
                }
                Command::GetVelocity(id) => {
                    let velocity = if player.id == id {
                        Some(player.velocity)
                    } else {
                        creatures.iter().find(|c| c.id == id).map(|c| c.motion.velocity)
                    };

                    match velocity {
                        Some(v) => console.print(&format!("{:.1} {:.1} {:.1}", v.x, v.y, v.z)),
                        None => console.print(&format!("no entity with the id {id}")),
                    }
                }
            }
        }

        if !console.is_open() {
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

            if window.is_key_pressed(Key::T, KeyRepeat::No) {
                creatures[0].current_intent.target = Some(player.position);
            }
        }

        let creature_capsules: Vec<(DVec3, Capsule)> = creatures
            .iter()
            .map(|c| (c.motion.position, c.hitbox()))
            .collect();
        player.update(&scene, &creature_capsules, dt);
        let camera = player.camera(half_w, half_h);

        // Creatures
        for creature in &mut creatures {
            let senses = Senses {
                player_pos: player.position,
                seen_by_player: player.can_see(creature.sight_targets(), creature.id, &scene, player_view_fov),
                sees_player: creature.can_see_player(&player, &scene),
                time,
                dt,
                pathfinder: &pathfinder,
            };
            creature.update(&mut scene, &senses);
            creature.draw_debug(&mut debug, senses.sees_player);
        }

        if debug_state == DebugMode::Nodes {
            pathfinder.draw_node_debug(&mut debug);
        }
        if debug_state == DebugMode::Grid {
            pathfinder.draw_edge_debug(&mut debug, player.position, 6.0);
        }

        // Render
        render(&mut render_buffer, RENDER_WIDTH, RENDER_HEIGHT, &camera, &scene);
        debug.draw(&mut render_buffer, RENDER_WIDTH, RENDER_HEIGHT, &camera);

        upscale(&render_buffer, RENDER_WIDTH, RENDER_HEIGHT, &mut overlay_buffer, RENDER_TO_OVERLAY);

        let info = format!(
            "pos {:+.1} {:+.1} {:+.1}\nvel {:+.1} {:+.1} {:+.1}\nground {}",
            player.position.x, player.position.y, player.position.z,
            player.velocity.x, player.velocity.y, player.velocity.z,
            player.on_ground()
        );

        overlay.text(Anchor::TopLeft, IVec2 {x: 10, y: 10}, info, TextStyle::LARGE);
        overlay.text(Anchor::TopRight, IVec2 {x: 10, y: 10}, format!("fps: {:.1}", fps_counter.fps), TextStyle::LARGE);
        // overlay.texture(Anchor::BottomRight, IVec2::new(0, 0), &flashlight);
        if console.is_open() {
            console.draw(&mut overlay);
        }
        overlay.render(&mut overlay_buffer);

        let frame: &[u32] = if OVERLAY_TO_DISPLAY == 1 {
            &overlay_buffer
        } else {
            upscale(&overlay_buffer, OVERLAY_WIDTH, OVERLAY_HEIGHT, &mut display_buffer, OVERLAY_TO_DISPLAY);
            &display_buffer
        };

        window.update_with_buffer(&frame, DISPLAY_WIDTH, DISPLAY_HEIGHT)
            .expect("could not update window");
    }

    Ok(())
}
