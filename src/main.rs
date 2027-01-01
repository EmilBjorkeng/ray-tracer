use entity::EntityIdManager;
use glam::{DVec2, DVec3, IVec2};
use minifb::{Key, Scale, Window, WindowOptions, KeyRepeat};
use std::time::Instant;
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
mod debug;
mod pathfinding;
mod body;
mod entity;
mod console;
mod sight;
mod map;
mod paths;

use crate::render::render;
#[allow(unused_imports)]
use crate::overlay::{Overlay, Anchor, TextStyle, OverlayTexture};
use crate::fps::FpsCounter;
use crate::creature::{Creature, Senses};
use crate::debug::{DebugDraw, DebugFlags};
use crate::physics::Capsule;
use crate::pathfinding::Pathfinder;
use crate::console::Console;
use crate::console::command::{CommandContext, Cheats};
use crate::console::text_input::TypedChars;
use crate::map::Map;
use crate::paths::{Paths, base_dir};
use crate::console::bindings::Bindings;

const APP_NAME: &str = "ray-tracer";
const WINDOW_TITLE: &str = "Ray tracer";
const DEFAULT_BINDINGS: &str = include_str!("../assets/config/bindings.cfg");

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
    let mut window = Window::new(WINDOW_TITLE, DISPLAY_WIDTH, DISPLAY_HEIGHT, options)
        .expect("could not open window");
    window.set_target_fps(60);

    let mut overlay = Overlay::new(OVERLAY_WIDTH, OVERLAY_HEIGHT);

    let half_h = (FOV_DEG.to_radians() / 2.0).tan();
    let half_w = half_h * RENDER_WIDTH as f64 / RENDER_HEIGHT as f64;
    let player_view_fov = 2.0 * (half_w * VIEW_MARGIN).atan();

    let typed_chars = TypedChars::attach(&mut window);
    let paths = Paths::new(APP_NAME, base_dir().join("assets"))?;

    let mut console = Console::default();
    let mut cheats = Cheats::default();
    let mut debug = DebugDraw::new();

    let mut bindings = Bindings::new(
        console.parse_bindings("assets/config/bindings.cfg (default bindings)", DEFAULT_BINDINGS),
    );

    let map = Map::load(paths.assets.join("maps/debug1.ron"))
        .unwrap_or_else(|e| panic!("{e}"));
    let mut scene = map.to_scene().unwrap_or_else(|e| panic!("{e}"));

    let mut entity_id_manager = EntityIdManager::new();
    let mut player = map.player.build(entity_id_manager.next());
    let mut creatures: Vec<Creature> = map.creatures
        .iter()
        .map(|def| Creature::new(
            entity_id_manager.next(), def.name.clone(), def.kind.build(), &mut scene, def.position,
        ))
        .collect();

    let hitbox = creatures.first()
        .map_or(Capsule { radius: 0.3, height: 1.8 }, |creature| creature.hitbox());
    let mut pathfinder = Pathfinder::build(&scene, DVec2::splat(-20.0), DVec2::splat(20.0), &hitbox);

    /*let flashlight = OverlayTexture::load_scaled(
        Path::new("assets/textures/flashlight.png"), 0.5, FilterType::Nearest
    ).expect("assets/textures/flashlight.png");*/

    let mut last = Instant::now();
    let mut fps_counter = FpsCounter::new();
    let start = Instant::now();

    while window.is_open() && !window.is_key_down(Key::Escape) {
        let now = Instant::now();
        let real_dt = now.duration_since(last).as_secs_f64();
        last = now;

        fps_counter.update(real_dt);
        let dt = real_dt.min(0.1);
        let time = start.elapsed().as_secs_f64();

        // Commands
        let console_was_open = console.is_open();

        let typed = typed_chars.take();
        let mut commands = console.handle_input(&window, &typed);

        if !console_was_open && !console.is_open() {
            let keys = window.get_keys_pressed(KeyRepeat::No);
            for line in bindings.pressed(&keys) {
                commands.extend(console.parse(line));
            }
        }

        let mut command_context = CommandContext {
            console: &mut console,
            bindings: &mut bindings,
            player: &mut player,
            creatures: &mut creatures,
            debug: &mut debug,
            scene: &mut scene,
            pathfinder: &mut pathfinder,
            entity_id_manager: &mut entity_id_manager,
            cheats: &mut cheats,
        };

        for command in commands {
            command.execute(&mut command_context);
        }

        // Input
        if !console.is_open() {
            const TURN_SPEED: f64 = 1.5;

            // Turn
            let mut turn = DVec2::ZERO;
            if window.is_key_down(Key::Left)  { turn.x -= 1.0; }
            if window.is_key_down(Key::Right) { turn.x += 1.0; }
            if window.is_key_down(Key::Up)    { turn.y += 1.0; }
            if window.is_key_down(Key::Down)  { turn.y -= 1.0; }
            player.turn(turn.x * TURN_SPEED * dt, turn.y * TURN_SPEED * dt);

            // Move
            let mut input = DVec2::ZERO;
            if window.is_key_down(Key::W) { input.y += 1.0; }
            if window.is_key_down(Key::S) { input.y -= 1.0; }
            if window.is_key_down(Key::D) { input.x += 1.0; }
            if window.is_key_down(Key::A) { input.x -= 1.0; }

            if cheats.noclip {
                const FLY_SPEED: f64 = 10.0;
                const FAST_MULT: f64 = 2.0;

                let speed = if window.is_key_down(Key::LeftShift) {
                    FLY_SPEED * FAST_MULT
                } else {
                    FLY_SPEED
                };

                let mut vertical = 0.0;
                if window.is_key_down(Key::Space)    { vertical += 1.0; }
                if window.is_key_down(Key::LeftCtrl) { vertical -= 1.0; }
                player.fly(input, vertical, speed, dt);
            } else {
                player.walk(input, dt);
                if window.is_key_down(Key::Space) { player.jump(); }
            }
        }

        if !cheats.noclip {
            let creature_capsules: Vec<(DVec3, Capsule)> = creatures
                .iter()
                .map(|c| (c.motion.position, c.hitbox()))
                .collect();
            player.update(&scene, &creature_capsules, dt);
        }
        else {
            player.update_sight_targets(&scene);
        }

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

            if debug.debug_flags.contains(DebugFlags::CREATURES) {
                creature.draw_debug(&mut debug, senses.sees_player);
            }
        }

        // Debug
        if debug.debug_flags.contains(DebugFlags::PATH_NODES) {
            pathfinder.draw_node_debug(&mut debug);
        }
        if debug.debug_flags.contains(DebugFlags::PATH_GRID) {
            pathfinder.draw_edge_debug(&mut debug, player.position, 6.0);
        }
        if debug.debug_flags.contains(DebugFlags::BVH) {
            if let Some(bvh) = &scene.static_bvh {
                bvh.draw_debug(&mut debug);
            }
        }

        // Render
        render(&mut render_buffer, RENDER_WIDTH, RENDER_HEIGHT, &camera, &scene, &cheats);
        debug.draw(&mut render_buffer, RENDER_WIDTH, RENDER_HEIGHT, &camera);

        upscale(&render_buffer, RENDER_WIDTH, RENDER_HEIGHT, &mut overlay_buffer, RENDER_TO_OVERLAY);

        if debug.debug_flags.contains(DebugFlags::STATS) {
            let info = format!(
                "pos {:+.1} {:+.1} {:+.1}\nvel {:+.1} {:+.1} {:+.1}\nground {}",
                player.position.x, player.position.y, player.position.z,
                player.velocity.x, player.velocity.y, player.velocity.z,
                player.on_ground()
            );

            overlay.text(Anchor::TopLeft, IVec2::new(10, 10), info, TextStyle::LARGE);
        }
        overlay.text(Anchor::TopRight, IVec2::new(10, 10), format!("{:.1}", fps_counter.fps), TextStyle::LARGE);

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