//! The match's bodies in physics-engine: the ground as a heightfield, scenery and buildings as
//! static boxes, and everybody on foot and every vehicle as a character moved in one batch a tick.
//!
//! A vehicle is one upright capsule too: the engine's moves are for upright capsules only, and a
//! long box would have to be a rigid body that characters neither push nor stop. Its heading and
//! its length are the simulation's ([`crate::vehicle`]). See moritzbrantner/physics-engine#662.

use glam::{Quat, Vec2, Vec3};
use physics_engine::approximate::{
    Autostep, Body, CharacterMove, CharacterMoveResult, CharacterSettings, Checkpoint,
    CheckpointContext, CheckpointLimits, Config, HeightfieldDesc, Material, Quaternion,
    QueryFilter, RayCast, Shape, Vector, World,
};
use physics_engine::{BodyId, CollisionLayers3d};
use std::collections::BTreeMap;

use crate::ids::Unit;
use crate::land::{CELL, Land};

const SCENERY: u32 = 1;
const MOVERS: u32 = 2;
const BUILDINGS: u32 = 4;
const STATIC: u32 = SCENERY | BUILDINGS;
/// Body keys, which fix the engine's order of ties.
const LAND_KEY: u64 = 1;
const OBSTACLE_KEY: u64 = 1_000;
const BUILDING_KEY: u64 = 100_000;
const PERSON_KEY: u64 = 1_000_000;
const VEHICLE_KEY: u64 = 2_000_000;
/// How deep a box reaches into the ground, so that none floats on a slope.
const FOUNDATION: f32 = 2.0;

pub const PERSON_RADIUS: f32 = 0.34;
pub const PERSON_HEIGHT: f32 = 1.8;
pub const VEHICLE_RADIUS: f32 = 1.35;

fn vector(v: Vec3) -> Vector {
    Vector(v.x, v.y, v.z)
}

fn vec3(v: Vector) -> Vec3 {
    Vec3::new(v.0, v.1, v.2)
}

pub struct Physics {
    world: World,
    movers: BTreeMap<Unit, BodyId>,
    buildings: BTreeMap<u32, BodyId>,
    batch: Vec<CharacterMove>,
    results: Vec<CharacterMoveResult>,
}

/// Half the height of the capsule of `unit`, and its radius.
fn size(unit: Unit) -> (f32, f32) {
    match unit {
        Unit::Person(_) => (PERSON_HEIGHT / 2.0, PERSON_RADIUS),
        Unit::Vehicle(_) => (VEHICLE_RADIUS + 0.05, VEHICLE_RADIUS),
    }
}

fn ground(land: &Land) -> HeightfieldDesc {
    HeightfieldDesc {
        origin: Vector(-land.size() / 2.0, 0.0, -land.size() / 2.0),
        cell_size: (CELL, CELL),
        columns: land.side(),
        rows: land.side(),
        heights: land.samples().to_vec(),
        removed_cells: None,
        material: Material::default(),
    }
}

/// The key of `unit`'s body.
fn key(unit: Unit) -> u64 {
    match unit {
        Unit::Person(id) => PERSON_KEY + u64::from(id.0),
        Unit::Vehicle(id) => VEHICLE_KEY + u64::from(id.0),
    }
}

/// What a saved world has to agree with: the game's version. The engine checks its own.
fn context() -> CheckpointContext {
    let mut build = [0; 32];
    build[..4].copy_from_slice(&crate::replay::VERSION.to_le_bytes());
    CheckpointContext {
        build,
        content: [0; 32],
    }
}

impl Physics {
    /// Every body as it is, to go on from exactly here.
    pub fn save(&self) -> Result<Vec<u8>, String> {
        let saved = self.world.checkpoint(context());
        Ok(saved.map_err(|error| error.to_string())?.to_bytes())
    }

    /// The world [`Self::save`] wrote, on the same `land` with the same `units` outside and
    /// `buildings` standing.
    pub fn restore(
        bytes: &[u8],
        land: &Land,
        units: impl Iterator<Item = Unit>,
        buildings: impl Iterator<Item = u32>,
    ) -> Result<Self, String> {
        let world = Checkpoint::from_bytes(bytes, context(), CheckpointLimits::default())
            .and_then(|saved| saved.restore(&[ground(land)]))
            .map_err(|error| error.to_string())?;
        let body = |key| world.body_id(key).ok_or("a body is missing");
        let movers = units
            .map(|unit| Ok((unit, body(key(unit))?)))
            .collect::<Result<_, &str>>()?;
        let buildings = buildings
            .map(|id| Ok((id, body(BUILDING_KEY + u64::from(id))?)))
            .collect::<Result<_, &str>>()?;
        Ok(Self {
            movers,
            buildings,
            world,
            batch: Vec::new(),
            results: Vec::new(),
        })
    }

    #[must_use]
    pub fn new(land: &Land) -> Self {
        let mut world = World::new(Config {
            gravity: Vector::ZERO,
            ..Config::default()
        })
        .expect("the configuration is valid");
        world
            .add_heightfield(ground(land), Some(LAND_KEY))
            .expect("the land is a valid heightfield");
        let mut this = Self {
            world,
            movers: BTreeMap::new(),
            buildings: BTreeMap::new(),
            batch: Vec::new(),
            results: Vec::new(),
        };
        for (i, obstacle) in land.obstacles.iter().enumerate() {
            let foot = land.above(obstacle.at, 0.0);
            let key = OBSTACLE_KEY + i as u64;
            this.add_box(key, SCENERY, foot, obstacle.half, obstacle.yaw);
        }
        this
    }

    fn add_box(&mut self, key: u64, layer: u32, foot: Vec3, half: Vec3, yaw: f32) -> BodyId {
        let deep = Vec3::new(half.x, half.y + FOUNDATION / 2.0, half.z);
        let middle = foot + Vec3::Y * (half.y - FOUNDATION / 2.0);
        let mut body = Body::keyed(key, Shape::Box(vector(deep)), vector(middle), 0.0);
        // Turning from x towards y on the map is turning the other way about the up axis.
        let q = Quat::from_rotation_y(-yaw);
        body.orientation = Quaternion(q.x, q.y, q.z, q.w);
        body.layers = CollisionLayers3d::new(layer, STATIC | MOVERS);
        self.world.add_body(body).expect("a valid static box")
    }

    pub fn add_building(&mut self, id: u32, foot: Vec3, half: Vec3, yaw: f32) {
        let body = self.add_box(BUILDING_KEY + u64::from(id), BUILDINGS, foot, half, yaw);
        self.buildings.insert(id, body);
    }

    pub fn remove_building(&mut self, id: u32) {
        if let Some(body) = self.buildings.remove(&id) {
            self.world.remove_body(body);
        }
    }

    /// Puts `unit` into the world with its feet at `feet`.
    pub fn add(&mut self, unit: Unit, feet: Vec3) {
        self.remove(unit);
        let (up, radius) = size(unit);
        let shape = Shape::Capsule {
            half_segment: up - radius,
            radius,
        };
        let settings = CharacterSettings {
            max_slope: 0.88,
            snap_to_ground: Some(0.5),
            max_push: matches!(unit, Unit::Person(_)).then_some(0.05),
            ..self.world.character_settings()
        };
        let mut body = Body::keyed(
            key(unit),
            shape,
            vector(feet + Vec3::Y * (up + settings.offset)),
            1.0,
        );
        body.external = true;
        body.layers = CollisionLayers3d::new(MOVERS, STATIC | MOVERS);
        let body = self.world.add_body(body).expect("a valid capsule");
        self.world
            .add_character(body, settings)
            .expect("a valid character");
        self.movers.insert(unit, body);
    }

    pub fn remove(&mut self, unit: Unit) {
        if let Some(body) = self.movers.remove(&unit) {
            self.world.remove_body(body);
        }
    }

    /// Moves everybody by the metres they want, on the ground, and says where their feet end up.
    /// Who is not in the world is left out.
    /// Each may pass through one other, if it names it.
    pub fn shift(
        &mut self,
        wants: &[(Unit, Vec2, Option<Unit>)],
        mut moved: impl FnMut(Unit, Vec3),
    ) {
        self.batch.clear();
        let mut units = Vec::with_capacity(wants.len());
        for (unit, by, past) in wants {
            let Some(body) = self.movers.get(unit) else {
                continue;
            };
            units.push(*unit);
            self.batch.push(CharacterMove {
                body: *body,
                // Pressed down a little, to come to the ground after a push.
                desired: Vector(by.x, -0.12, by.y),
                exclude: past.and_then(|unit| self.movers.get(&unit).copied()),
                autostep: Some(Autostep {
                    max_height: 0.4,
                    min_width: 0.2,
                }),
            });
        }
        self.world
            .move_characters(&self.batch, &mut self.results)
            .expect("the moves are finite and their characters live");
        for unit in units {
            let body = self.movers[&unit];
            if let Some(body) = self.world.body(body) {
                moved(unit, vec3(body.position) - Vec3::Y * size(unit).0);
            }
        }
    }

    /// Whether the ground, scenery or a building other than `spare` lies between `from` and `to`.
    #[must_use]
    pub fn is_blocked(&self, from: Vec3, to: Vec3, spare: Option<u32>) -> bool {
        self.is_crossed(from, to, STATIC, spare)
    }

    /// Whether the ground or scenery hides `to` from an eye at `from`. Buildings, which come and
    /// go, hide nothing.
    #[must_use]
    pub fn is_hidden(&self, from: Vec3, to: Vec3) -> bool {
        self.is_crossed(from, to, SCENERY, None)
    }

    fn is_crossed(&self, from: Vec3, to: Vec3, layers: u32, spare: Option<u32>) -> bool {
        let filter = QueryFilter {
            layers: CollisionLayers3d::new(MOVERS, layers),
            exclude: spare.and_then(|id| self.buildings.get(&id).copied()),
            ..QueryFilter::default()
        };
        let ray = RayCast::new(vector(from), vector(to - from));
        !matches!(self.world.cast_ray_first(ray, filter), Ok(None))
    }
}
