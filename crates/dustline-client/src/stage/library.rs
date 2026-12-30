//! Every thing the stage shows, by name, as meshes of the wasteland kit. The stage asks for a
//! [`Shape`] and does not know which node of which piece it gets.

use super::kit::{Kit, Layers, Take, point};
use dustline_sim::family::HELPING;
use dustline_sim::{BuildingKind, Clan, Person, Profession, Resource, Sex, VehicleKind};
use render_engine::glam::{Mat4, Quat, Vec3, Vec4};
use render_engine::material::StandardMaterial;
use render_engine::world::{MaterialId, MeshId, World};
use std::collections::HashMap;

/// People are drawn larger than life, so that they are found from far above.
const LARGER: f32 = 1.28;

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
    Person(Figure),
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
    /// What somebody of a clan wears, on this figure.
    Garb(Clan, Figure),
    /// What stands of a building while it is being built.
    Frame(BuildingKind),
    Deposit(Resource, Left),
    /// A boulder of half extents 1.
    Boulder(u32),
    Wall(u32),
    Hulk(u32),
    Wreck(VehicleKind),
    Ruin(BuildingKind),
    Scrub(u32),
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
            Self::Person(figure) => figure.piece(),
            Self::Pack(what) => format!("pack.{}", good(what)),
            Self::Vehicle(kind) | Self::Wheel(kind, _) | Self::Gun(kind) => {
                format!("vehicle.{}", vehicle(kind))
            }
            Self::Dressing(of) => format!("camp.{}", clan(of)),
            Self::Banner(of) => format!("banner.{}", clan(of)),
            Self::Garb(of, figure) => {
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
}

/// A shape's meshes in the world.
#[derive(Clone, Copy, Default)]
pub struct Meshes {
    pub body: Option<MeshId>,
    /// To be tinted with a tribe's colour.
    pub tribe: Option<MeshId>,
    pub glow: Option<MeshId>,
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
    kit: Kit,
    paint: Paint,
    made: HashMap<(Shape, usize), Meshes>,
}

impl Library {
    pub fn new(world: &mut World, kit: Kit) -> Self {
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
        Self {
            kit,
            paint: Paint { lit, glow },
            made: HashMap::new(),
        }
    }

    pub fn paint(&self) -> Paint {
        self.paint
    }

    /// How much somebody's figure is enlarged.
    pub fn person_size(&self, person: &Person) -> f32 {
        if person.is_grown() {
            return LARGER;
        }
        // Children grow between the heights of the figures.
        let height = self.kit.about(&Figure::of(person).piece())["height"].as_f64();
        LARGER * person.growth() * GROWN_HEIGHT / height.map_or(GROWN_HEIGHT, |h| h as f32)
    }

    /// The meshes of `shape` as seen from `distance` metres when enlarged by `size`.
    pub fn meshes(&mut self, world: &mut World, shape: Shape, distance: f32, size: f32) -> Meshes {
        let shape = shape.known();
        let kit = &self.kit;
        let piece = shape.piece();
        let level = kit.level(&piece, distance, VIEW, size);
        *self.made.entry((shape, level)).or_insert_with(|| {
            let layers = layers(kit, shape, &piece, level).unwrap_or_default();
            let mut add = |mesh: &Option<_>| mesh.as_ref().map(|mesh| world.add_mesh(mesh));
            Meshes {
                body: add(&layers.body),
                tribe: add(&layers.tribe),
                glow: add(&layers.glow),
            }
        })
    }

    /// The middles of the kit's wheels of `kind`, which are as high as the wheels' radius.
    pub fn wheels(&self, kind: VehicleKind) -> Vec<Vec3> {
        let kit = &self.kit;
        let piece = Shape::Vehicle(kind).piece();
        let names = wheels(kit, &piece);
        let middles = names.iter().filter_map(|name| kit.origin(&piece, name));
        middles.collect()
    }

    /// What the gun of a `kind` turns on.
    pub fn pivot(&self, kind: VehicleKind) -> Vec3 {
        let pivot = self.kit.origin(&Shape::Gun(kind).piece(), "gun");
        pivot.unwrap_or(Vec3::ZERO)
    }

    /// Where people sit in the open, the driver first.
    pub fn seats(&self, kind: VehicleKind) -> Vec<Vec3> {
        let kit = &self.kit;
        if kind.hauls() {
            return Vec::new();
        }
        let seats = kit.about(&Shape::Vehicle(kind).piece())["seats"].as_array();
        seats.into_iter().flatten().filter_map(point).collect()
    }

    /// How a pack lies on a back, in the frame of whoever carries it.
    pub fn back(&self) -> Mat4 {
        let lean = Quat::from_rotation_z(-0.34);
        Mat4::from_rotation_translation(lean, Vec3::new(-0.16, 1.30, 0.0))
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
        Shape::Person(figure) => {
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
            kit.limbs(piece, level, Take::Without(&hidden))
        }
        Shape::Vehicle(_) => {
            let mut apart = wheels(kit, piece);
            apart.push("gun");
            kit.layers(piece, level, Take::Without(&apart))
        }
        Shape::Wheel(_, which) => {
            let name = *wheels(kit, piece).get(usize::from(which))?;
            kit.layers(piece, level, Take::Only(name))
        }
        Shape::Gun(_) => kit.layers(piece, level, Take::Only("gun")),
        Shape::Garb(_, figure) => kit.worn(piece, level, &figure.piece()),
        _ => kit.layers(piece, level, Take::All),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Everything the game may show has a name of its own.
    #[test]
    fn a_shape_has_the_name_of_its_piece() {
        let person = |sex, age| Shape::Person(Figure { sex, age }).piece();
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
