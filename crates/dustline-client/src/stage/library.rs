//! Every thing the stage shows, by name, as meshes: from the wasteland kit where there is one, else
//! from the models made in code. The stage asks for a [`Shape`] and does not know which it gets,
//! except for what only the kit has ([`Library::is_whole`]).

use super::kit::{Kit, Layers, Take, point};
use super::models::{self, LARGER, Model};
use dustline_sim::family::HELPING;
use dustline_sim::land::Scenery;
use dustline_sim::{BuildingKind, Clan, Person, Profession, Resource, Sex, VehicleKind};
use render_engine::glam::{Mat4, Quat, Vec3, Vec4};
use render_engine::material::StandardMaterial;
use render_engine::world::{MaterialId, MeshId, World};
use std::collections::HashMap;

/// What a survivor is caught doing: a moment of one of the kit's clips.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Pose {
    /// Standing, and with the breath drawn in.
    Stand(bool),
    /// A soldier standing with the rifle across the chest.
    Ready(bool),
    /// One of [`STEPS`] moments of a stride, and so for the next two.
    Walk(u8),
    /// With a load on the back.
    Carry(u8),
    /// With the rifle across the chest.
    Patrol(u8),
    /// One of [`BLOWS`] moments of a blow with a tool.
    Work(u8),
    /// Bent over somebody hurt.
    Tend(bool),
    Aim,
    Fire,
    /// A scout with the field glasses, and with them at the eyes.
    Look(bool),
    Sit,
    Lie(bool),
    Wounded(bool),
    /// One of [`FALLS`] moments of a fall; the last lies still.
    Fall(u8),
}

pub const STEPS: u8 = 8;
pub const BLOWS: u8 = 5;
pub const FALLS: u8 = 6;

impl Pose {
    /// The clip and how far into it.
    fn moment(self) -> (&'static str, f32) {
        let part = |i: u8, of: u8| f32::from(i) / f32::from(of);
        let swell = |drawn: bool| if drawn { 0.5 } else { 0.0 };
        match self {
            Self::Stand(drawn) => ("idle", swell(drawn)),
            Self::Ready(drawn) => ("ready", swell(drawn)),
            Self::Walk(step) => ("walk", part(step, STEPS)),
            Self::Carry(step) => ("carry", part(step, STEPS)),
            Self::Patrol(step) => ("patrol", part(step, STEPS)),
            Self::Work(blow) => ("strike", part(blow, BLOWS)),
            Self::Tend(down) => ("tend", swell(down)),
            Self::Aim => ("aim", 0.0),
            Self::Fire => ("shoot", 0.25),
            Self::Look(raised) => ("look", swell(raised)),
            Self::Sit => ("sit", 0.0),
            Self::Lie(drawn) => ("sleep", swell(drawn)),
            Self::Wounded(drawn) => ("wounded", swell(drawn)),
            Self::Fall(fallen) => ("die", part(fallen, FALLS - 1)),
        }
    }

    /// The nearest of the few poses of the models made in code.
    fn plain(self) -> models::Pose {
        match self {
            Self::Stand(_) | Self::Ready(_) | Self::Look(_) | Self::Sit => models::Pose::Stand,
            Self::Walk(step) | Self::Carry(step) | Self::Patrol(step) => models::Pose::Walk(step),
            Self::Work(blow) => models::Pose::Work(blow < 2),
            Self::Tend(down) => models::Pose::Work(down),
            Self::Aim | Self::Fire => models::Pose::Aim,
            Self::Lie(_) | Self::Wounded(_) | Self::Fall(_) => models::Pose::Lie,
        }
    }
}

/// What can be seen of who somebody is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Figure {
    pub sex: Sex,
    pub age: Age,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Age {
    /// Too young to help.
    Child,
    Youth,
    Grown {
        trade: Profession,
        /// Visibly expecting a child.
        expecting: bool,
    },
}

/// The share of the time until a birth after which it shows.
const SHOWS: f32 = 0.3;

impl Figure {
    pub fn of(person: &Person) -> Self {
        let age = if person.is_grown() {
            Age::Grown {
                trade: person.profession,
                expecting: person.carrying.is_some_and(|c| c.done > SHOWS),
            }
        } else if person.years < HELPING {
            Age::Child
        } else {
            Age::Youth
        };
        Self {
            sex: person.sex,
            age,
        }
    }

    fn piece(self) -> String {
        let grown = matches!(self.age, Age::Grown { .. });
        let sex = match (self.sex, grown) {
            (Sex::Woman, true) => "woman",
            (Sex::Man, true) => "man",
            (Sex::Woman, false) => "girl",
            (Sex::Man, false) => "boy",
        };
        let what = match self.age {
            Age::Child => "child",
            Age::Youth => "youth",
            Age::Grown { trade: of, .. } => trade(of),
        };
        format!("person.{what}.{sex}")
    }
}

/// How much is left at a site.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Left {
    Full,
    Half,
    Low,
}

impl Left {
    /// Of what is there while the share `left` of it is.
    pub fn of(left: f32) -> Self {
        match left {
            left if left > 0.66 => Self::Full,
            left if left > 0.25 => Self::Half,
            _ => Self::Low,
        }
    }
}

/// Something with a look of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Shape {
    Person(Figure, Pose),
    /// What somebody carries on the back.
    Pack(Resource),
    /// Without its wheels and its gun, if the kit has them apart.
    Vehicle(VehicleKind),
    Wheel(VehicleKind, u8),
    Gun(VehicleKind),
    Cargo(Resource),
    Building(BuildingKind),
    /// What a clan makes of its camp, and its mark on a pole.
    Dressing(Clan),
    Banner(Clan),
    /// What somebody of a clan wears, on a figure in this pose.
    Garb(Clan, Figure, Pose),
    /// What stands of a building while it is being built.
    Frame(BuildingKind),
    Deposit(Resource, Left),
    /// A boulder of half extents 1.
    Boulder(u32),
    /// A piece of scenery of this land, made for its size: which one, and what it is.
    Wall(u32),
    Hulk(u32),
    // Only the kit has the rest.
    Wreck(VehicleKind),
    Ruin(BuildingKind),
    Scrub(u32),
    Road,
}

fn building(kind: BuildingKind) -> &'static str {
    match kind {
        BuildingKind::Camp => "camp",
        // The kit has no mine and no nursery: they are told by their colour, and a heap beside a mine.
        BuildingKind::Shelter | BuildingKind::Nursery => "shelter",
        BuildingKind::Greenhouse => "greenhouse",
        BuildingKind::Condenser => "condenser",
        BuildingKind::Workshop => "workshop",
        BuildingKind::Storehouse | BuildingKind::Mine => "storehouse",
        BuildingKind::Barracks => "barracks",
        BuildingKind::Infirmary => "infirmary",
        BuildingKind::GuardPost => "guard-post",
        BuildingKind::LanternHouse => "lantern-house",
        BuildingKind::DeepWell => "deep-well",
        BuildingKind::Eyrie => "eyrie",
    }
}

fn vehicle(kind: VehicleKind) -> &'static str {
    match kind {
        VehicleKind::Truck => "truck",
        VehicleKind::Buggy => "buggy",
        VehicleKind::Ram => "ram",
        VehicleKind::Wain => "wain",
    }
}

fn clan(clan: Clan) -> &'static str {
    match clan {
        Clan::Lanternfolk => "lanternfolk",
        Clan::Rustmarch => "rustmarch",
        Clan::Saltwalkers => "saltwalkers",
        Clan::Thornwell => "thornwell",
        Clan::Kestrels => "kestrels",
    }
}

fn good(good: Resource) -> &'static str {
    match good {
        Resource::Water => "water",
        Resource::Food => "food",
        Resource::Fuel => "fuel",
        Resource::Scrap => "scrap",
    }
}

fn trade(trade: Profession) -> &'static str {
    match trade {
        // The kit has six trades: who has no garb of their own is told by its colour.
        Profession::Hand | Profession::Miner | Profession::Scavenger => "hand",
        Profession::Soldier | Profession::Marksman => "soldier",
        Profession::Farmer => "farmer",
        Profession::Driver => "driver",
        Profession::Mechanic => "mechanic",
        Profession::Medic | Profession::Nurse => "medic",
        Profession::Scout => "scout",
    }
}

impl Shape {
    /// The name of its piece in the kit.
    pub fn piece(self) -> String {
        match self {
            Self::Person(figure, _) => figure.piece(),
            Self::Pack(what) => format!("pack.{}", good(what)),
            Self::Vehicle(kind) | Self::Wheel(kind, _) | Self::Gun(kind) => {
                format!("vehicle.{}", vehicle(kind))
            }
            Self::Dressing(of) => format!("camp.{}", clan(of)),
            Self::Banner(of) => format!("banner.{}", clan(of)),
            Self::Garb(of, figure, _) => {
                let sex = match figure.sex {
                    Sex::Woman => "woman",
                    Sex::Man => "man",
                };
                format!("garb.{}.{sex}", clan(of))
            }
            Self::Cargo(what) => format!("load.{}", good(what)),
            Self::Building(kind) => format!("building.{}", building(kind)),
            Self::Frame(kind) => format!("frame.{}", building(kind)),
            Self::Ruin(kind) => format!("ruin.{}", building(kind)),
            Self::Wreck(kind) => format!("wreck.{}", vehicle(kind)),
            Self::Deposit(what, left) => {
                let left = match left {
                    Left::Full => "full",
                    Left::Half => "half",
                    Left::Low => "low",
                };
                format!("deposit.{}.{left}", good(what))
            }
            Self::Boulder(seed) => format!("scenery.rock-{}", seed % 3 + 1),
            Self::Wall(seed) => format!("scenery.wall-{}", seed % 3 + 1),
            Self::Hulk(_) => "scenery.hulk".to_owned(),
            Self::Scrub(seed) => format!("scenery.scrub-{}", seed % 2 + 1),
            Self::Road => "scenery.road".to_owned(),
        }
    }

    /// Where the kit has one piece for all of a kind.
    fn known(self) -> Self {
        match self {
            Self::Boulder(seed) => Self::Boulder(seed % 3),
            Self::Wall(seed) => Self::Wall(seed % 3),
            Self::Hulk(_) => Self::Hulk(0),
            Self::Scrub(seed) => Self::Scrub(seed % 2),
            other => other,
        }
    }

    /// Made in code; nothing for what only the kit has.
    fn plain(self, halves: &[(Scenery, Vec3)]) -> Option<Model> {
        Some(match self {
            Self::Person(figure, pose) => {
                let trade = match figure.age {
                    Age::Grown { trade, .. } => trade,
                    Age::Child | Age::Youth => Profession::Hand,
                };
                models::person(trade, pose.plain())
            }
            Self::Pack(good) => models::load(good),
            Self::Vehicle(kind) => models::vehicle(kind),
            Self::Gun(kind) => models::gun(kind),
            Self::Dressing(clan) => models::dressing(clan),
            Self::Banner(clan) => models::banner(clan),
            Self::Cargo(good) => models::cargo(good),
            Self::Building(kind) | Self::Frame(kind) => models::building(kind),
            Self::Deposit(good, _) => models::deposit(good),
            Self::Boulder(seed) => models::scenery(Scenery::Boulder, Vec3::ONE, seed),
            Self::Wall(i) | Self::Hulk(i) => {
                let (kind, half) = halves.get(i as usize)?;
                models::scenery(*kind, *half, i)
            }
            Self::Wheel(..)
            | Self::Garb(..)
            | Self::Wreck(_)
            | Self::Ruin(_)
            | Self::Scrub(_)
            | Self::Road => {
                return None;
            }
        })
    }
}

/// A shape's meshes in the world.
#[derive(Clone, Copy, Default)]
pub struct Meshes {
    pub body: Option<MeshId>,
    /// To be tinted with a tribe's colour.
    pub tribe: Option<MeshId>,
    pub glow: Option<MeshId>,
    /// Made in code: the kit does not have it, or there is none.
    pub plain: bool,
}

/// The materials of a shape.
#[derive(Clone, Copy)]
pub struct Paint {
    pub lit: MaterialId,
    pub glow: MaterialId,
}

/// Metres, on the average of the kit's women and men.
const GROWN_HEIGHT: f32 = 1.77;
/// Tangent of half the view's height.
const VIEW: f32 = 0.376;

pub struct Library {
    plain: Paint,
    kit: Option<(Kit, Paint)>,
    made: HashMap<(Shape, usize), Meshes>,
    /// What stands on this land, for the pieces made for their size.
    halves: Vec<(Scenery, Vec3)>,
}

impl Library {
    pub fn new(plain: Paint) -> Self {
        Self {
            plain,
            kit: None,
            made: HashMap::new(),
            halves: Vec::new(),
        }
    }

    /// Takes every model from `kit` from now on.
    pub fn stock(&mut self, world: &mut World, kit: Kit) {
        let color = world.add_texture(&kit.color);
        let packed = world.add_texture(&kit.packed);
        let lit = world.add_material(&StandardMaterial {
            base_color_texture: Some(color),
            metallic_roughness_texture: Some(packed),
            ..kit.material
        });
        let glow = world.add_material(&StandardMaterial {
            base_color: Vec4::new(2.6, 2.6, 2.6, 1.0),
            base_color_texture: Some(color),
            unlit: true,
            ..StandardMaterial::default()
        });
        self.clear(world);
        self.kit = Some((kit, Paint { lit, glow }));
    }

    /// Prepares for another land. Nothing made before is used any more.
    pub fn furnish(&mut self, world: &mut World, halves: Vec<(Scenery, Vec3)>) {
        self.halves = halves;
        let of_land = |shape: &Shape| matches!(shape, Shape::Wall(_) | Shape::Hulk(_));
        self.made.retain(|(shape, _), meshes| {
            let stays = !of_land(shape);
            if !stays {
                remove(world, *meshes);
            }
            stays
        });
    }

    fn clear(&mut self, world: &mut World) {
        for (_, meshes) in self.made.drain() {
            remove(world, meshes);
        }
    }

    /// Whether the kit is there, with wheels that turn, frames, wrecks, ruins and scrub.
    pub fn is_whole(&self) -> bool {
        self.kit.is_some()
    }

    pub fn paint(&self) -> Paint {
        self.kit.as_ref().map_or(self.plain, |(_, paint)| *paint)
    }

    /// The materials that go with `meshes`.
    pub fn paint_of(&self, meshes: &Meshes) -> Paint {
        if meshes.plain {
            self.plain
        } else {
            self.paint()
        }
    }

    /// Whether the kit has a piece for `shape`; an older one lacks what is new here.
    fn has(&self, shape: Shape) -> bool {
        let kit = self.kit.as_ref();
        kit.is_some_and(|(kit, _)| kit.has(&shape.piece()))
    }

    /// How much somebody's figure is enlarged. People are drawn larger than life; the ones made in
    /// code already are, and are all of one height, while the kit's have their own.
    pub fn person_size(&self, person: &Person) -> f32 {
        let Some((kit, _)) = &self.kit else {
            let tall = match person.sex {
                Sex::Woman => 0.94,
                Sex::Man => 1.02,
            };
            return tall * person.growth();
        };
        if person.is_grown() {
            return LARGER;
        }
        // Children grow between the heights of the figures.
        let height = kit.about(&Figure::of(person).piece())["height"].as_f64();
        LARGER * person.growth() * GROWN_HEIGHT / height.map_or(GROWN_HEIGHT, |h| h as f32)
    }

    /// Metres somebody walks in a whole stride, for a figure enlarged by `size`.
    pub fn stride(&self, person: &Person, size: f32) -> f32 {
        let stride = self.kit.as_ref().and_then(|(kit, _)| {
            let stride = &kit.about(&Figure::of(person).piece())["stride"];
            Some(stride["walk"].as_f64()? as f32 * size)
        });
        stride.unwrap_or(models::STRIDE)
    }

    /// The meshes of `shape` as seen from `distance` metres when enlarged by `size`.
    pub fn meshes(&mut self, world: &mut World, shape: Shape, distance: f32, size: f32) -> Meshes {
        let known = shape.known();
        let Some((kit, _)) = self.kit.as_ref().filter(|_| self.has(known)) else {
            let halves = &self.halves;
            return *self.made.entry((shape, 0)).or_insert_with(|| {
                let model = shape.plain(halves);
                model.map_or_else(Meshes::default, |model| Meshes {
                    body: Some(world.add_mesh(&model.body)),
                    tribe: model.tribe.as_ref().map(|mesh| world.add_mesh(mesh)),
                    glow: model.glow.as_ref().map(|mesh| world.add_mesh(mesh)),
                    plain: true,
                })
            });
        };
        let shape = known;
        let piece = shape.piece();
        let level = kit.level(&piece, distance, VIEW, size);
        *self.made.entry((shape, level)).or_insert_with(|| {
            let layers = layers(kit, shape, &piece, level).unwrap_or_default();
            let mut add = |mesh: &Option<_>| mesh.as_ref().map(|mesh| world.add_mesh(mesh));
            Meshes {
                body: add(&layers.body),
                tribe: add(&layers.tribe),
                glow: add(&layers.glow),
                plain: false,
            }
        })
    }

    /// The middles of the kit's wheels of `kind`, which are as high as the wheels' radius.
    pub fn wheels(&self, kind: VehicleKind) -> Vec<Vec3> {
        let Some((kit, _)) = &self.kit else {
            return Vec::new();
        };
        let piece = Shape::Vehicle(kind).piece();
        let names = wheels(kit, &piece);
        let middles = names.iter().filter_map(|name| kit.origin(&piece, name));
        middles.collect()
    }

    /// What the gun of a `kind` turns on.
    pub fn pivot(&self, kind: VehicleKind) -> Vec3 {
        let kit = self.kit.as_ref();
        let pivot = kit.and_then(|(kit, _)| kit.origin(&Shape::Gun(kind).piece(), "gun"));
        pivot.unwrap_or(Vec3::ZERO)
    }

    /// Where people sit in the open, the driver first.
    pub fn seats(&self, kind: VehicleKind) -> Vec<Vec3> {
        let Some((kit, _)) = &self.kit else {
            return Vec::new();
        };
        if kind.hauls() {
            return Vec::new();
        }
        let seats = kit.about(&Shape::Vehicle(kind).piece())["seats"].as_array();
        seats.into_iter().flatten().filter_map(point).collect()
    }

    /// How a pack lies on a back, in the frame of whoever carries it.
    pub fn back(&self) -> Mat4 {
        if self.is_whole() {
            let lean = Quat::from_rotation_z(-0.34);
            Mat4::from_rotation_translation(lean, Vec3::new(-0.16, 1.30, 0.0))
        } else {
            Mat4::from_translation(Vec3::new(-0.62, 1.42, 0.0))
        }
    }
}

fn remove(world: &mut World, meshes: Meshes) {
    for mesh in [meshes.body, meshes.tribe, meshes.glow]
        .into_iter()
        .flatten()
    {
        world.remove_mesh(mesh);
    }
}

/// The names of the wheels of a vehicle.
fn wheels<'a>(kit: &'a Kit, piece: &str) -> Vec<&'a str> {
    names(kit, piece, "wheels")
}

/// The nodes that `field` of a piece's description lists.
fn names<'a>(kit: &'a Kit, piece: &str, field: &str) -> Vec<&'a str> {
    let names = kit.about(piece)[field].as_array();
    let names = names.into_iter().flatten();
    names.filter_map(serde_json::Value::as_str).collect()
}

fn layers(kit: &Kit, shape: Shape, piece: &str, level: usize) -> Option<Layers> {
    match shape {
        Shape::Person(figure, pose) => {
            let shows = matches!(
                figure.age,
                Age::Grown {
                    expecting: true,
                    ..
                }
            );
            let hidden = if shows {
                Vec::new()
            } else {
                names(kit, piece, "expecting")
            };
            // Limbs are the same nodes at every level, and the clips the first one's.
            kit.layers(piece, level, Take::Without(&hidden), Some(pose.moment()))
        }
        Shape::Vehicle(_) => {
            let mut apart = wheels(kit, piece);
            apart.push("gun");
            kit.layers(piece, level, Take::Without(&apart), None)
        }
        Shape::Wheel(_, which) => {
            let name = *wheels(kit, piece).get(usize::from(which))?;
            kit.layers(piece, level, Take::Only(name), None)
        }
        Shape::Gun(_) => kit.layers(piece, level, Take::Only("gun"), None),
        Shape::Garb(_, figure, pose) => kit.worn(piece, level, &figure.piece(), pose.moment()),
        _ => kit.layers(piece, level, Take::All, None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Everything the game may show has a name of its own.
    #[test]
    fn a_shape_has_the_name_of_its_piece() {
        let pose = Pose::Walk(3);
        let person = |sex, age| Shape::Person(Figure { sex, age }, pose).piece();
        for expecting in [false, true] {
            let trade = Profession::Soldier;
            let soldier = person(Sex::Woman, Age::Grown { trade, expecting });
            assert_eq!(soldier, "person.soldier.woman");
        }
        assert_eq!(person(Sex::Man, Age::Child), "person.child.boy");
        let post = Shape::Frame(BuildingKind::GuardPost);
        assert_eq!(post.piece(), "frame.guard-post");
        let spring = Shape::Deposit(Resource::Water, Left::Low);
        assert_eq!(spring.piece(), "deposit.water.low");
        assert_eq!(Shape::Boulder(7).known(), Shape::Boulder(1));
    }
}
