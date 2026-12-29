use std::str::FromStr;
use glam::DVec3;

use crate::console::Console;
use crate::creature::Creature;
use crate::debug::DebugDraw;
use crate::player::Player;
use crate::debug::DebugMode;
use crate::map::{MapError, reload_map, available_maps, MAP_DIR};
use crate::scene::Scene;
use crate::pathfinding::Pathfinder;
use crate::entity::{EntityId, EntityIdManager};

pub const DEBUG_USAGE: &str = "usage: debug [off|stats|creatures|nodes|grid] or [0-4]";

pub const HELP_TEXT: &str = "\
help                    show this list
clear                   clear the console
tp [id] <x> <y> <z>     teleport to a position
tpr [id] <x> <y> <z>    teleport relative to you
map <name>              load a map
debug [mode]            toggle, or set: off, stats, creatures, nodes, grid (0-4)
getpos <id>             show the position of an entity
getvel <id>             show the velocity of an entity";

pub struct CommandContext<'a> {
    pub console: &'a mut Console,
    pub player: &'a mut Player,
    pub creatures: &'a mut Vec<Creature>,
    pub debug: &'a mut DebugDraw,
    pub scene: &'a mut Scene,
    pub pathfinder: &'a mut Pathfinder,
    pub entity_id_manager: &'a mut EntityIdManager,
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

#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    Help,
    Clear,
    Teleport { id: Option<EntityId>, x: f64, y: f64, z: f64 },
    TeleportRelative { id: Option<EntityId>, dx: f64, dy: f64, dz: f64 },
    Map { name: String },
    Debug(Option<DebugMode>),
    GetPosition(EntityId),
    GetVelocity(EntityId),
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

            // Debug
            ["debug"] => Ok(Command::Debug(None)),
            ["debug", "0" | "off"] => Ok(Command::Debug(Some(DebugMode::Off))),
            ["debug", "1" | "on" | "stats"] => Ok(Command::Debug(Some(DebugMode::Stats))),
            ["debug", "2" | "creature" | "creatures"] => Ok(Command::Debug(Some(DebugMode::Creatures))),
            ["debug", "3" | "nodes"] => Ok(Command::Debug(Some(DebugMode::PathNodes))),
            ["debug", "4" | "grid"] => Ok(Command::Debug(Some(DebugMode::PathGrid))),
            ["debug", ..] => Err(DEBUG_USAGE.into()),

            // Get info
            ["getpos", id] => Ok(Command::GetPosition(parse_id(id)?)),
            ["getpos", ..] => Err("usage: getpos <id>".into()),
            ["getvel", id] => Ok(Command::GetVelocity(parse_id(id)?)),
            ["getvel", ..] => Err("usage: getvel <id>".into()),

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
            Command::Debug(mode) => {
                let mode = mode.unwrap_or(match ctx.debug.mode {
                    DebugMode::Off => DebugMode::Stats,
                    _ => DebugMode::Off,
                });

                ctx.debug.mode = mode;
                ctx.console.print(&format!("debug mode: {mode:?}"));
            }
            Command::GetPosition(id) => {
                let position = if ctx.player.id == id {
                    Some(ctx.player.position)
                } else {
                    ctx.creatures.iter().find(|c| c.id == id).map(|c| c.motion.position)
                };
                print_vector(ctx.console, id, position);
            }
            Command::GetVelocity(id) => {
                let velocity = if ctx.player.id == id {
                    Some(ctx.player.velocity)
                } else {
                    ctx.creatures.iter().find(|c| c.id == id).map(|c| c.motion.velocity)
                };
                print_vector(ctx.console, id, velocity);
            }
        }
    }
}

fn print_vector(console: &mut Console, id: EntityId, value: Option<DVec3>) {
    match value {
        Some(v) => console.print(&format!("{:.1} {:.1} {:.1}", v.x, v.y, v.z)),
        None => console.print(&format!("no entity with the id {id}")),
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