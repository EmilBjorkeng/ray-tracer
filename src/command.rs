use std::str::FromStr;

use crate::entity::EntityId;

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