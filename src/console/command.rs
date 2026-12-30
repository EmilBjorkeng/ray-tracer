use std::str::FromStr;
use glam::DVec3;

use crate::console::Console;
use crate::creature::Creature;
use crate::debug::{DebugDraw, DebugFlags};
use crate::player::Player;
use crate::map::{MapError, reload_map, available_maps, MAP_DIR};
use crate::scene::Scene;
use crate::pathfinding::Pathfinder;
use crate::entity::{EntityId, EntityIdManager};

pub const DEBUG_USAGE: &str = "usage: debug [off | stats | creatures | nodes | grid | bvh | all] or [0-5]";

pub const HELP_TEXT: &str = "\
help                    show this list
clear                   clear the console
tp [id] <x> <y> <z>     teleport to a position
tpr [id] <x> <y> <z>    teleport relative to you
map <name>              load a map
entities                list all entities and their ids
kill <id>               kills a spesific entity
debug [names]           toggle: stats, creatures, nodes, grid, bvh, all (1-5), or off (0)
fullbright              toggle full brightness (ignore lighting)
noclip                  toggle flying through walls";

#[derive(Debug, Default)]
pub struct Cheats {
    pub noclip: bool,
    pub fullbright: bool,
}

pub struct CommandContext<'a> {
    pub console: &'a mut Console,
    pub player: &'a mut Player,
    pub creatures: &'a mut Vec<Creature>,
    pub debug: &'a mut DebugDraw,
    pub scene: &'a mut Scene,
    pub pathfinder: &'a mut Pathfinder,
    pub entity_id_manager: &'a mut EntityIdManager,
    pub cheats: &'a mut Cheats,
}

impl CommandContext<'_> {
    fn body_mut(&mut self, id: EntityId) -> Option<(&mut DVec3, &mut DVec3)> {
        if self.player.id == id {
            return Some((&mut self.player.position, &mut self.player.velocity));
        }
        self.creatures
            .iter_mut()
            .find(|c| c.id == id)
            .map(|c| (&mut c.motion.position, &mut c.motion.velocity))
    }
}

// Suggestions
pub const COMMANDS: &[&str] = &["help", "clear", "tp", "tpr", "map", "entities", "kill", "debug", "fullbright", "noclip"];
pub const DEBUG_MODES: &[&str] = &["off", "stats", "creatures", "nodes", "grid", "bvh", "all"];

#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    Help,
    Clear,
    Teleport { id: Option<EntityId>, x: f64, y: f64, z: f64 },
    TeleportRelative { id: Option<EntityId>, dx: f64, dy: f64, dz: f64 },
    Map { name: String },
    Entities,
    Kill { id: EntityId },
    Debug,
    DebugOff,
    DebugToggle(DebugFlags),
    FullBright,
    NoClip,
}

impl FromStr for Command {
    type Err = String;

    fn from_str(line: &str) -> Result<Self, Self::Err> {
        let parts: Vec<&str> = line.split_whitespace().collect();

        match parts.as_slice() {
            ["help"] => Ok(Command::Help),
            ["help", ..] => Err("usage: help".into()),
            ["clear"] => Ok(Command::Clear),
            ["clear", ..] => Err("usage: clear".into()),

            // Teleport
            ["tp", x, y, z] => Ok(Command::Teleport {
                id: None, x: parse_coord(x)?, y: parse_coord(y)?, z: parse_coord(z)?,
            }),
            ["tp", id, x, y, z] => Ok(Command::Teleport {
                id: Some(parse_id(id)?), x: parse_coord(x)?, y: parse_coord(y)?, z: parse_coord(z)?,
            }),
            ["tp", ..] => Err("usage: tp [id] <x> <y> <z>".into()),
            ["tpr", x, y, z] => Ok(Command::TeleportRelative {
                id: None, dx: parse_coord(x)?, dy: parse_coord(y)?, dz: parse_coord(z)?,
            }),
            ["tpr", id, x, y, z] => Ok(Command::TeleportRelative {
                id: Some(parse_id(id)?), dx: parse_coord(x)?, dy: parse_coord(y)?, dz: parse_coord(z)?,
            }),
            ["tpr", ..] => Err("usage: tpr [id] <x> <y> <z>".into()),

            // Load into a different map
            ["map", name] => Ok(Command::Map { name: name.to_string() }),
            ["map", ..] => Err("usage: map <name>".into()),

            // List entities
            ["entities"] => Ok(Command::Entities),
            ["entities", ..] => Err("usage: entities".into()),

            // Kills an entity
            ["kill", id] => Ok(Command::Kill { id: parse_id(id)? }),
            ["kill", ..] => Err("usage: kill <id>".into()),

            // Debug
            ["debug"] => Ok(Command::Debug),
            ["debug", "0" | "off"] => Ok(Command::DebugOff),
            ["debug", names @ ..] => parse_debug_flags(names)
                .map(Command::DebugToggle)
                .ok_or_else(|| DEBUG_USAGE.into()),

            // Cheats
            ["fullbright"] => Ok(Command::FullBright),
            ["fullbright", ..] => Err("usage: fullbright".into()),

            ["noclip"] => Ok(Command::NoClip),
            ["noclip", ..] => Err("usage: noclip".into()),

            _ => Err(format!("unknown command: {line} (try help)")),
        }
    }
}

impl Command {
    pub fn execute(self, mut ctx: CommandContext<'_>) {
        match self {
            Command::Help => ctx.console.print(HELP_TEXT),
            Command::Clear => ctx.console.clear(),
            Command::Teleport { id, x, y, z } => {
                let target = id.unwrap_or(ctx.player.id);
                match ctx.body_mut(target) {
                    Some((position, velocity)) => {
                        *position = DVec3::new(x, y, z);
                        *velocity = DVec3::ZERO;
                        let position = *position;
                        print_teleport(ctx.console, id, position);
                    }
                    None => ctx.console.print(&format!("no entity with the id {target}")),
                }
            }
            Command::TeleportRelative { id, dx, dy, dz } => {
                let target = id.unwrap_or(ctx.player.id);
                match ctx.body_mut(target) {
                    Some((position, velocity)) => {
                        *position += DVec3::new(dx, dy, dz);
                        *velocity = DVec3::ZERO;
                        let position = *position;
                        print_teleport(ctx.console, id, position);
                    }
                    None => ctx.console.print(&format!("no entity with the id {target}")),
                }
            }
            Command::Map { name } => {
                let path = format!("{MAP_DIR}/{name}.ron");
                let result = reload_map(
                    &path, ctx.scene, ctx.player, ctx.creatures, ctx.pathfinder, ctx.entity_id_manager,
                );
                let message = match result {
                    Ok(()) => format!("loaded map: {name}"),
                    Err(MapError::NotFound(_)) => {
                        let maps = available_maps();
                        if maps.is_empty() {
                            format!("no maps found in the {MAP_DIR} folder")
                        } else {
                            format!("no map named \"{name}\", available: {}", maps.join(", "))
                        }
                    }
                    Err(e) => format!("could not load map: {e}"),
                };
                ctx.console.print(&message);
            }
            Command::Entities => {
                let p = ctx.player.position;
                let mut lines = vec![format!("{}: player ({:.1} {:.1} {:.1})", ctx.player.id, p.x, p.y, p.z)];
                for creature in ctx.creatures.iter() {
                    let p = creature.motion.position;
                    lines.push(format!("{}: {} ({:.1} {:.1} {:.1})", creature.id, creature.name, p.x, p.y, p.z));
                }
                ctx.console.print(&lines.join("\n"));
            }
            Command::Kill { id } => {
                if id == ctx.player.id {
                    ctx.console.print("can't kill the player");
                } else if let Some(index) = ctx.creatures.iter().position(|c| c.id == id) {
                    let creature = ctx.creatures.remove(index);
                    ctx.console.print(&format!("killed {} (id {})", creature.name, creature.id));
                    creature.despawn(ctx.scene, ctx.entity_id_manager);
                } else {
                    ctx.console.print(&format!("no entity with the id {id}"));
                }
            }
            Command::Debug => {
                let flags = if ctx.debug.enabled() { DebugFlags::empty() } else { DebugFlags::STATS | DebugFlags::CREATURES };
                ctx.debug.debug_flags = flags;
                print_debug_flags(ctx.console, flags);
            }
            Command::DebugOff => {
                ctx.debug.debug_flags = DebugFlags::empty();
                print_debug_flags(ctx.console, DebugFlags::empty());
            }
            Command::DebugToggle(flags) => {
                ctx.debug.debug_flags.toggle(flags);
                print_debug_flags(ctx.console, ctx.debug.debug_flags);
            }
            Command::FullBright => {
                ctx.cheats.fullbright = !ctx.cheats.fullbright;
                let state = if ctx.cheats.fullbright { "on" } else { "off" };
                ctx.console.print(&format!("fullbright {state}"));
            }
            Command::NoClip => {
                ctx.cheats.noclip = !ctx.cheats.noclip;
                let state = if ctx.cheats.noclip { "on" } else { "off" };
                ctx.console.print(&format!("noclip {state}"));
            }
        }
    }
}

fn print_teleport(console: &mut Console, id: Option<EntityId>, position: DVec3) {
    let target = match id {
        Some(id) => format!("entity {id}"),
        None => "player".to_string(),
    };
    console.print(&format!(
        "teleported {target} to {:.1} {:.1} {:.1}",
        position.x, position.y, position.z
    ));
}

fn print_debug_flags(console: &mut Console, flags: DebugFlags) {
    if flags.is_empty() {
        console.print("debug: off");
        return;
    }
    let names: Vec<String> = flags.iter_names().map(|(name, _)| name.to_lowercase()).collect();
    console.print(&format!("debug: {}", names.join(", ")));
}

fn parse_coord(s: &str) -> Result<f64, String> {
    match s.parse::<f64>() {
        Ok(value) if value.is_finite() => Ok(value),
        _ => Err(format!("invalid number: {s}")),
    }
}

fn parse_id(s: &str) -> Result<EntityId, String> {
    s.parse::<EntityId>()
        .map_err(|_| format!("invalid id: {s}"))
}

fn parse_debug_flags(names: &[&str]) -> Option<DebugFlags> {
    let mut flags = DebugFlags::empty();
    for name in names {
        flags |= match *name {
            "1" | "on" | "stats" => DebugFlags::STATS,
            "2" | "creature" | "creatures" => DebugFlags::CREATURES,
            "3" | "nodes" => DebugFlags::PATH_NODES,
            "4" | "grid" => DebugFlags::PATH_GRID,
            "5" | "bvh" => DebugFlags::BVH,
            "all" => DebugFlags::all(),
            _ => return None,
        };
    }
    Some(flags)
}