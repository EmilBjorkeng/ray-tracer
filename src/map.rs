use std::io::ErrorKind;
use std::fs;
use std::path::{Path, PathBuf};
use std::fmt;

use glam::{DQuat, DVec3, EulerRot, DVec2};
use serde::Deserialize;

use crate::creature::{CreatureKind, Creature};
use crate::geometry::Geometry;
use crate::light::{DirectionalLight, Light};
use crate::material::{Material, hex};
use crate::object::Object;
use crate::physics::Capsule;
use crate::scene::Scene;
use crate::entity::{EntityId, EntityIdManager};
use crate::player::Player;
use crate::creature::simple::SimpleCreature;
use crate::pathfinding::Pathfinder;

pub const MAP_DIR: &str = "maps";

#[derive(Debug)]
pub enum MapError {
    NotFound(PathBuf),
    Invalid(String),
}

impl fmt::Display for MapError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            MapError::NotFound(path) => write!(f, "map file not found: {}", path.display()),
            MapError::Invalid(message) => write!(f, "{message}"),
        }
    }
}

pub fn available_maps() -> Vec<String> {
    let Ok(entries) = fs::read_dir(MAP_DIR) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "ron"))
        .filter_map(|path| Some(path.file_stem()?.to_str()?.to_string()))
        .collect();
    names.sort();
    names
}

pub fn reload_map(
    path: &str,
    scene: &mut Scene,
    player: &mut Player,
    creatures: &mut Vec<Creature>,
    pathfinder: &mut Pathfinder,
    entity_id_manager: &mut EntityIdManager,
) -> Result<(), MapError> {
    let map = Map::load(path)?;

    entity_id_manager.release_all_except(&[player.id]);

    *scene = map.to_scene();
    *player = map.player.build(player.id);
    *creatures = map.creatures
        .iter()
        .map(|def| Creature::new(
            entity_id_manager.next(), def.name.clone(), def.kind.build(), &mut scene.objects, def.position,
        ))
        .collect();

    let capsule = creatures
        .first()
        .map(|creature| creature.hitbox())
        .unwrap_or(Capsule { radius: 0.25, height: 1.8 });
    *pathfinder = Pathfinder::build(scene, DVec2::splat(-20.0), DVec2::splat(20.0), &capsule);

    Ok(())
}

#[derive(Deserialize)]
pub struct Map {
    pub player: PlayerDef,
    pub sun: Option<SunDef>,
    pub lights: Vec<LightDef>,
    pub objects: Vec<ObjectDef>,
    pub creatures: Vec<CreatureDef>,
}

impl Map {
    pub fn load(path: impl AsRef<Path>) -> Result<Self, MapError> {
        let path = path.as_ref();
        let text = fs::read_to_string(path).map_err(|e| match e.kind() {
            ErrorKind::NotFound => MapError::NotFound(path.to_path_buf()),
            _ => MapError::Invalid(format!("{}: {e}", path.display())),
        })?;
        ron::from_str(&text).map_err(|e| MapError::Invalid(format!("{}: {e}", path.display())))
    }

    pub fn to_scene(&self) -> Scene {
        Scene {
            objects: self.objects.iter().map(ObjectDef::build).collect(),
            lights: self.lights.iter().map(LightDef::build).collect(),
            directional_light: self.sun.as_ref().map(SunDef::build),
        }
    }
}

#[derive(Deserialize)]
pub struct SunDef {
    pub direction: DVec3,
    pub intensity: f64,
    pub colour: DVec3,
}

impl SunDef {
    fn build(&self) -> DirectionalLight {
        DirectionalLight {
            direction: self.direction.normalize(),
            intensity: self.intensity,
            colour: self.colour,
        }
    }
}

#[derive(Deserialize)]
pub struct LightDef {
    pub position: DVec3,
    pub intensity: f64,
    pub colour: DVec3,
}

impl LightDef {
    fn build(&self) -> Light {
        Light { position: self.position, intensity: self.intensity, colour: self.colour }
    }
}

#[derive(Deserialize)]
pub struct ObjectDef {
    pub geometry: GeometryDef,
    pub material: MaterialDef,
    pub position: DVec3,
    #[serde(default)]
    pub rotation: DVec3,
    pub scale: DVec3,
}

impl ObjectDef {
    fn build(&self) -> Object {
        let geometry = match self.geometry {
            GeometryDef::Plane => Geometry::Plane,
            GeometryDef::Cube => Geometry::Cube,
        };
        let material = match self.material {
            MaterialDef::Solid(colour) => Material::solid(hex(colour)),
            MaterialDef::Checker(a, b, squares) => Material::checker(hex(a), hex(b), squares),
        };
        let rotation = DQuat::from_euler(
            EulerRot::YXZ,
            self.rotation.y.to_radians(),
            self.rotation.x.to_radians(),
            self.rotation.z.to_radians(),
        );
        Object::new(geometry, material, self.position, rotation, self.scale)
    }
}

#[derive(Deserialize)]
pub enum GeometryDef { Plane, Cube }

#[derive(Deserialize)]
pub enum MaterialDef {
    Solid(u32),
    Checker(u32, u32, u32),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlayerDef {
    pub position: DVec3,
    #[serde(default)]
    pub yaw: f64,
    #[serde(default)]
    pub pitch: f64,
}

impl PlayerDef {
    pub fn build(&self, id: EntityId) -> Player {
        Player::new(id, self.position, self.yaw.to_radians(), self.pitch.to_radians())
    }
}

#[derive(Deserialize)]
pub struct CreatureDef {
    pub kind: CreatureKindDef,
    pub name: Option<String>,
    pub position: DVec3,
}

#[derive(Deserialize)]
pub enum CreatureKindDef { Simple }

impl CreatureKindDef {
    pub fn build(&self) -> Box<dyn CreatureKind> {
        match self {
            CreatureKindDef::Simple => Box::new(SimpleCreature::new()),
        }
    }
}