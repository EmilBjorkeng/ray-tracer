use std::io::ErrorKind;
use std::fs;
use std::path::{Path, PathBuf};
use std::fmt;

use glam::{DQuat, DVec3, EulerRot, DVec2};
use serde::Deserialize;

use crate::creature::{CreatureKind, Creature};
use crate::geometry::{Geometry, Mesh};
use crate::light::{DirectionalLight, Light};
use crate::material::{Material, hex};
use crate::object::Object;
use crate::physics::Capsule;
use crate::scene::Scene;
use crate::entity::{EntityId, EntityIdManager};
use crate::player::Player;
use crate::creature::simple::SimpleCreature;
use crate::pathfinding::Pathfinder;

pub const MAP_DIR: &str = "assets/maps";

fn default_scale() -> DVec3 {
    DVec3::ONE
}

#[derive(Debug)]
pub enum MapError {
    NotFound(PathBuf),
    Io { path: PathBuf, source: std::io::Error },
    Invalid(String),
}

impl fmt::Display for MapError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            MapError::NotFound(path) => write!(f, "map file not found: {}", path.display()),
            MapError::Io { path, source } => write!(f, "Could not read map {}: {source}", path.display()),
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
    let new_scene = map.to_scene()?;

    entity_id_manager.release_all_except(&[player.id]);

    *scene = new_scene;
    *player = map.player.build(player.id);
    *creatures = map.creatures
        .iter()
        .map(|def| Creature::new(
            entity_id_manager.next(), def.name.clone(), def.kind.build(), scene, def.position,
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
        let text = fs::read_to_string(path).map_err(|source| match source.kind() {
            ErrorKind::NotFound => MapError::NotFound(path.to_path_buf()),
            _ => MapError::Io { path: path.to_path_buf(), source },
        })?;
        ron::from_str(&text).map_err(|e| MapError::Invalid(format!("{}: {e}", path.display())))
    }

    pub fn to_scene(&self) -> Result<Scene, MapError> {
        let static_objects = self.objects.iter().map(ObjectDef::build).collect::<Result<_, _>>()?;

        Ok(Scene::new(
            static_objects,
            Vec::new(), // No dynamic objects yet
            self.lights.iter().map(LightDef::build).collect(),
            self.sun.as_ref().map(SunDef::build),
        ))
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
#[serde(deny_unknown_fields)]
pub struct ObjectDef {
    pub geometry: GeometryDef,
    pub material: MaterialDef,
    #[serde(default)]
    pub specular: f64,
    #[serde(default)]
    pub metallic: f64,
    pub position: DVec3,
    #[serde(default)]
    pub rotation: DVec3,
    #[serde(default = "default_scale")]
    pub scale: DVec3,
}

impl ObjectDef {
    fn build(&self) -> Result<Object, MapError> {
        if !(0.0..=1.0).contains(&self.metallic) {
            return Err(MapError::Invalid(format!(
                "metallic must be between 0 and 1, got {}", self.metallic,
            )));
        }

        let geometry = self.geometry.build()?;
        let material = self.material.build()?
            .with_specular(self.specular)
            .with_metallic(self.metallic);
        let rotation = DQuat::from_euler(
            EulerRot::YXZ,
            self.rotation.y.to_radians(),
            self.rotation.x.to_radians(),
            self.rotation.z.to_radians(),
        );
        Ok(Object::new(geometry, material, self.position, rotation, self.scale))
    }
}

#[derive(Deserialize)]
pub enum GeometryDef {
    Plane,
    Cube,
    Sphere,
    Mesh(String),
}

impl GeometryDef {
    fn build(&self) -> Result<Geometry, MapError> {
        match self {
            GeometryDef::Plane => Ok(Geometry::Plane),
            GeometryDef::Cube => Ok(Geometry::Cube),
            GeometryDef::Sphere => Ok(Geometry::Sphere),
            // Mesh::new already includes the path in its error messages
            GeometryDef::Mesh(path) => Mesh::new(path)
                .map(Geometry::Mesh)
                .map_err(|e| MapError::Invalid(e.to_string())),
        }
    }
}

#[derive(Deserialize)]
pub enum MaterialDef {
    Solid(u32),
    Checker(u32, u32, u32),
    Image(String),
}

impl MaterialDef {
    fn build(&self) -> Result<Material, MapError> {
        match self {
            MaterialDef::Solid(colour) => Ok(Material::solid(hex(*colour))),
            MaterialDef::Checker(_, _, 0) => {
                Err(MapError::Invalid("checker count must be at least 1".to_string()))
            }
            MaterialDef::Checker(a, b, count) => {
                Ok(Material::checker(hex(*a), hex(*b), *count))
            }
            MaterialDef::Image(path) => Material::image_texture(path)
                .map_err(|e| MapError::Invalid(format!("{path}: {e}"))),
        }
    }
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