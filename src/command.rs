use std::str::FromStr;
use glam::DVec3;

use crate::console::Console;
use crate::creature::Creature;
use crate::debug::DebugDraw;
use crate::entity::EntityId;
use crate::player::Player;

pub const HELP_TEXT: &str = "\
help                 show this list
clear                clear the console
tp <x> <y> <z>       teleport to a position
tpr <x> <y> <z>      teleport relative to you
debug <0|1|2>        set debug mode";

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DebugMode {
    Off,
    Basic,
    Nodes,
    Grid,
}

pub struct CommandContext<'a> {
    pub console: &'a mut Console,
    pub player: &'a mut Player,
    pub creatures: &'a [Creature],
    pub debug: &'a mut DebugDraw,
    pub debug_state: &'a mut DebugMode,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Command {
    Help,
    Clear,
    Teleport { x: f64, y: f64, z: f64 },
    TeleportRelative { dx: f64, dy: f64, dz: f64 },
    Debug(DebugMode),
    GetPosition(EntityId),
    GetVelocity(EntityId),
}

impl FromStr for Command {
    type Err = String;

    fn from_str(line: &str) -> Result<Self, Self::Err> {
        let parts: Vec<&str> = line.split_whitespace().collect();

        match parts.as_slice() {
            ["help"] => Ok(Command::Help),
            ["clear"] => Ok(Command::Clear),
            // Teleport
            ["tp", x, y, z] => Ok(Command::Teleport {
                x: parse_coord(x)?,
                y: parse_coord(y)?,
                z: parse_coord(z)?,
            }),
            ["tpr", x, y, z] => Ok(Command::TeleportRelative {
                dx: parse_coord(x)?,
                dy: parse_coord(y)?,
                dz: parse_coord(z)?,
            }),
            // Debug
            ["debug", "0"] => Ok(Command::Debug(DebugMode::Off)),
            ["debug", "1"] => Ok(Command::Debug(DebugMode::Basic)),
            ["debug", "2"] => Ok(Command::Debug(DebugMode::Nodes)),
            ["debug", "3"] => Ok(Command::Debug(DebugMode::Grid)),

            // Get info
            ["getpos", id] => Ok(Command::GetPosition(parse_id(id)?)),
            ["getvel", id] => Ok(Command::GetVelocity(parse_id(id)?)),

            ["help", ..] => Err("usage: help".into()),
            ["clear", ..] => Err("usage: clear".into()),
            ["tp", ..] => Err("usage: tp <x> <y> <z>".into()),
            ["tpr", ..] => Err("usage: tpr <x> <y> <z>".into()),
            ["debug", ..] => Err("usage: debug <0|1|2>".into()),
            ["getpos", ..] => Err("usage: getpos <id>".into()),
            ["getvel", ..] => Err("usage: getvel <id>".into()),
            _ => Err(format!("unknown command: {line} (try help)")),
        }
    }
}

impl Command {
    pub fn execute(self, ctx: CommandContext<'_>) {
        match self {
            Command::Help => ctx.console.print(HELP_TEXT),
            Command::Clear => ctx.console.clear(),
            Command::Teleport { x, y, z } => {
                ctx.player.position = DVec3::new(x, y, z);
                ctx.player.velocity = DVec3::ZERO;
            }
            Command::TeleportRelative { dx, dy, dz } => {
                ctx.player.position += DVec3::new(dx, dy, dz);
                ctx.player.velocity = DVec3::ZERO;
            }
            Command::Debug(mode) => {
                *ctx.debug_state = mode;
                ctx.debug.enabled = mode != DebugMode::Off;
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