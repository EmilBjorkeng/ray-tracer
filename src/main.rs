use entity::EntityIdManager;
use glam::{DQuat, DVec2, DVec3, IVec2};
use minifb::{Key, Scale, Window, WindowOptions};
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
mod debug_creature;
mod debug;
mod pathfinding;
mod body;
mod entity;
mod console;
mod command;
mod text_input;
mod sight;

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
#[allow(unused_imports)]
use crate::simple_creature::SimpleCreature;
use crate::debug_creature::DebugCreature;
use crate::debug::{DebugDraw, DebugMode};
use crate::physics::Capsule;
use crate::pathfinding::Pathfinder;
use crate::console::Console;
use crate::command::CommandContext;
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
        // Floor and outer walls
        Object::new(Geometry::Plane, Material::checker(hex(0xE7E7E7), hex(0x959595), 30), DVec3::ZERO, DQuat::IDENTITY, DVec3::splat(20.0)),
        Object::new(Geometry::Plane, Material::solid(hex(0xD0D0D0)), DVec3::new(0.0, 5.0, -20.0), DQuat::from_rotation_x(FRAC_PI_2), DVec3::new(20.0, 1.0, 5.0)),
        Object::new(Geometry::Plane, Material::solid(hex(0xD0D0D0)), DVec3::new(0.0, 5.0, 20.0), DQuat::from_rotation_x(-FRAC_PI_2), DVec3::new(20.0, 1.0, 5.0)),
        Object::new(Geometry::Plane, Material::solid(hex(0xD0D0D0)), DVec3::new(-20.0, 5.0, 0.0), DQuat::from_rotation_z(-FRAC_PI_2), DVec3::new(5.0, 1.0, 20.0)),
        Object::new(Geometry::Plane, Material::solid(hex(0xD0D0D0)), DVec3::new(20.0, 5.0, 0.0), DQuat::from_rotation_z(FRAC_PI_2), DVec3::new(5.0, 1.0, 20.0)),

        // Wall between the rows, with a gap at each end
        Object::new(Geometry::Cube, Material::solid(hex(0xB8C4D6)), DVec3::new(0.0, 2.0, -1.0), DQuat::IDENTITY, DVec3::new(17.0, 2.0, 0.1)),

        // Row A dividers
        Object::new(Geometry::Cube, Material::solid(hex(0xB8C4D6)), DVec3::new(-10.0, 2.0, -15.5), DQuat::IDENTITY, DVec3::new(0.1, 2.0, 4.5)),
        Object::new(Geometry::Cube, Material::solid(hex(0xB8C4D6)), DVec3::new(0.0, 2.0, -15.5), DQuat::IDENTITY, DVec3::new(0.1, 2.0, 4.5)),
        Object::new(Geometry::Cube, Material::solid(hex(0xB8C4D6)), DVec3::new(10.0, 2.0, -15.5), DQuat::IDENTITY, DVec3::new(0.1, 2.0, 4.5)),

        // Row B dividers
        Object::new(Geometry::Cube, Material::solid(hex(0xB8C4D6)), DVec3::new(-10.0, 2.0, 12.0), DQuat::IDENTITY, DVec3::new(0.1, 2.0, 8.0)),
        Object::new(Geometry::Cube, Material::solid(hex(0xB8C4D6)), DVec3::new(0.0, 2.0, 12.0), DQuat::IDENTITY, DVec3::new(0.1, 2.0, 8.0)),
        Object::new(Geometry::Cube, Material::solid(hex(0xB8C4D6)), DVec3::new(10.0, 2.0, 12.0), DQuat::IDENTITY, DVec3::new(0.1, 2.0, 8.0)),

        // Row B pads, stand here
        Object::new(Geometry::Cube, Material::solid(hex(0xE0A060)), DVec3::new(-15.0, 0.01, 9.0), DQuat::IDENTITY, DVec3::new(0.5, 0.01, 0.5)),
        Object::new(Geometry::Cube, Material::solid(hex(0xE0A060)), DVec3::new(-5.0, 0.01, 9.0), DQuat::IDENTITY, DVec3::new(0.5, 0.01, 0.5)),
        Object::new(Geometry::Cube, Material::solid(hex(0xE0A060)), DVec3::new(5.0, 0.01, 9.0), DQuat::IDENTITY, DVec3::new(0.5, 0.01, 0.5)),
        Object::new(Geometry::Cube, Material::solid(hex(0xE0A060)), DVec3::new(15.0, 0.01, 9.0), DQuat::IDENTITY, DVec3::new(0.5, 0.01, 0.5)),
    ];

    let directional_light = DirectionalLight {
        direction: DVec3::new(2.0, 4.0, 2.0).normalize(),
        intensity: 0.0,
        colour: DVec3::ONE,
    };

    let lights = vec![
        // Row A: lights the creature (0.001, 0.002, 0.004, 0.008)
        Light { position: DVec3::new(-15.0, 2.5, -14.0), intensity: 0.011, colour: DVec3::ONE },
        Light { position: DVec3::new(-5.0, 2.5, -14.0), intensity: 0.022, colour: DVec3::ONE },
        Light { position: DVec3::new(5.0, 2.5, -14.0), intensity: 0.045, colour: DVec3::ONE },
        Light { position: DVec3::new(15.0, 2.5, -14.0), intensity: 0.087, colour: DVec3::ONE },

        // Row B: lights the player on the pad (0.01, 0.02, 0.04, 0.08)
        Light { position: DVec3::new(-15.0, 2.5, 6.0), intensity: 0.12, colour: DVec3::ONE },
        Light { position: DVec3::new(-5.0, 2.5, 6.0), intensity: 0.23, colour: DVec3::ONE },
        Light { position: DVec3::new(5.0, 2.5, 6.0), intensity: 0.46, colour: DVec3::ONE },
        Light { position: DVec3::new(15.0, 2.5, 6.0), intensity: 0.93, colour: DVec3::ONE },
    ];

    let mut scene = Scene { objects, lights, directional_light: Some(directional_light) };
    let mut entity_id_manager = EntityIdManager::new();

    let typed_chars = TypedChars::attach(&mut window);
    let mut console = Console::default();
    let mut debug = DebugDraw::new();

    let mut player = Player::new(
        entity_id_manager.next(),
        DVec3::new(0.0, 0.0, 3.0),
        0.0, 0.0
    );

    let mut creatures = vec![
        // Row A: creature in different light (0.0, 0.15, 0.3, 0.6)
        Creature::new(entity_id_manager.next(), Box::new(DebugCreature::new()), &mut scene.objects, DVec3::new(-15.0, 0.0, -17.0)),
        Creature::new(entity_id_manager.next(), Box::new(DebugCreature::new()), &mut scene.objects, DVec3::new(-5.0, 0.0, -17.0)),
        Creature::new(entity_id_manager.next(), Box::new(DebugCreature::new()), &mut scene.objects, DVec3::new(5.0, 0.0, -17.0)),
        Creature::new(entity_id_manager.next(), Box::new(DebugCreature::new()), &mut scene.objects, DVec3::new(15.0, 0.0, -17.0)),

        // Row B: player in different light (0.0, 0.15, 0.3, 0.6)
        Creature::new(entity_id_manager.next(), Box::new(DebugCreature::new()), &mut scene.objects, DVec3::new(-15.0, 0.0, 18.5)),
        Creature::new(entity_id_manager.next(), Box::new(DebugCreature::new()), &mut scene.objects, DVec3::new(-5.0, 0.0, 18.5)),
        Creature::new(entity_id_manager.next(), Box::new(DebugCreature::new()), &mut scene.objects, DVec3::new(5.0, 0.0, 18.5)),
        Creature::new(entity_id_manager.next(), Box::new(DebugCreature::new()), &mut scene.objects, DVec3::new(15.0, 0.0, 18.5)),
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
            command.execute(CommandContext {
                console: &mut console,
                player: &mut player,
                creatures: &mut creatures,
                debug: &mut debug,
            });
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
                seen_by_player: player.can_see(creature.sight_targets(), creature.id, creature.motion.position, &scene, player_view_fov),
                sees_player: creature.can_see_player(&player, &scene),
                time,
                dt,
                pathfinder: &pathfinder,
            };
            creature.update(&mut scene, &senses);
            creature.draw_debug(&mut debug, senses.sees_player);

            let sees = creature.visibility_of(player.sight_targets(), player.id, player.position, &scene);
            let seen = player.visibility_of(
                creature.sight_targets(), creature.id, creature.motion.position, &scene, player_view_fov,
            );
            creature.draw_sight_debug(&mut debug, sees, seen);
        }

        if debug.mode == DebugMode::PathNodes {
            pathfinder.draw_node_debug(&mut debug);
        }
        if debug.mode == DebugMode::PathGrid {
            pathfinder.draw_edge_debug(&mut debug, player.position, 6.0);
        }

        // Render
        render(&mut render_buffer, RENDER_WIDTH, RENDER_HEIGHT, &camera, &scene);
        debug.draw(&mut render_buffer, RENDER_WIDTH, RENDER_HEIGHT, &camera);

        upscale(&render_buffer, RENDER_WIDTH, RENDER_HEIGHT, &mut overlay_buffer, RENDER_TO_OVERLAY);

        if debug.enabled() {
            let info = format!(
                "pos {:+.1} {:+.1} {:+.1}\nvel {:+.1} {:+.1} {:+.1}\nground {}",
                player.position.x, player.position.y, player.position.z,
                player.velocity.x, player.velocity.y, player.velocity.z,
                player.on_ground()
            );

            overlay.text(Anchor::TopLeft, IVec2::new(10, 10), info, TextStyle::LARGE);
            overlay.text(Anchor::TopRight, IVec2::new(10, 10), format!("fps: {:.1}", fps_counter.fps), TextStyle::LARGE);
        }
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
