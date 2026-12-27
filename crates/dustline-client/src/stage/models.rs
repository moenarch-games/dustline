//! The things of the wasteland as meshes built from simple solids: people by profession and
//! pose, vehicles, buildings and what lies on the land. They stand in for the wasteland kit
//! ([`super::kit`]) until it has come, and where there is none. Lengths are metres, +X is ahead, and
//! the origin is on the ground.

use crate::shape::{Dice, Shaper};
use dustline_sim::land::Scenery;
use dustline_sim::{BuildingKind, Clan, Profession, Resource, VehicleKind};
use render_engine::glam::{Mat4, Quat, Vec3};
use render_engine::mesh::MeshData;

/// The colour of each tribe's cloth and lights.
/// Far apart in hue and in lightness, so that they differ on sand, on the map and for most who
/// see colours differently: yellow, red, teal, lime and violet.
pub const fn clan_color(clan: Clan) -> Vec3 {
    match clan {
        Clan::Lanternfolk => Vec3::new(0.80, 0.50, 0.03),
        Clan::Rustmarch => Vec3::new(0.62, 0.065, 0.025),
        Clan::Saltwalkers => Vec3::new(0.02, 0.42, 0.50),
        Clan::Thornwell => Vec3::new(0.30, 0.55, 0.05),
        Clan::Kestrels => Vec3::new(0.26, 0.09, 0.60),
    }
}

pub fn good_color(good: Resource) -> Vec3 {
    match good {
        Resource::Water => Vec3::new(0.06, 0.42, 0.85),
        Resource::Food => Vec3::new(0.28, 0.62, 0.10),
        Resource::Fuel => Vec3::new(0.95, 0.38, 0.03),
        Resource::Scrap => Vec3::new(0.52, 0.54, 0.58),
    }
}

pub struct Model {
    pub body: MeshData,
    /// What shows whose it is: white, to be multiplied by the tribe's colour.
    pub tribe: Option<MeshData>,
    pub glow: Option<MeshData>,
}

/// Stands for the colour of the tribe a thing belongs to.
const TRIBE: Vec3 = Vec3::NEG_ONE;

struct Maker {
    body: Shaper,
    tribe: Shaper,
    owned: bool,
    glow: Shaper,
    glows: bool,
    seed: u32,
}

const DARK: Vec3 = Vec3::new(0.045, 0.045, 0.05);
const STEEL: Vec3 = Vec3::new(0.22, 0.22, 0.23);
const PALE: Vec3 = Vec3::new(0.62, 0.58, 0.50);
const RUST: Vec3 = Vec3::new(0.27, 0.115, 0.05);
const CLOTH: Vec3 = Vec3::new(0.42, 0.32, 0.20);
const CYAN: Vec3 = Vec3::new(0.25, 1.4, 1.5);
const LAMP: Vec3 = Vec3::new(2.2, 1.6, 0.8);

fn at(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

impl Maker {
    fn new(seed: u32) -> Self {
        Self {
            body: Shaper::new(2.2),
            tribe: Shaper::new(2.2),
            owned: false,
            glow: Shaper::new(1.0),
            glows: false,
            seed,
        }
    }

    /// Where something of `color` goes.
    fn painted(&mut self, color: Vec3) -> &mut Shaper {
        if color == TRIBE {
            self.owned = true;
            self.tribe.tint(Vec3::ONE);
            &mut self.tribe
        } else {
            self.body.tint(color);
            &mut self.body
        }
    }

    /// A box with its middle at `middle` and full `size`, turned by `turn`.
    fn slab(&mut self, color: Vec3, middle: Vec3, size: Vec3, turn: Quat) -> &mut Self {
        self.seed += 1;
        let bevel = (size.min_element() * 0.12).min(0.05);
        let seed = self.seed;
        let place = Mat4::from_rotation_translation(turn, middle);
        self.painted(color)
            .block(place, size / 2.0, bevel, 0.0, seed);
        self
    }

    fn cube(&mut self, color: Vec3, middle: Vec3, size: Vec3) -> &mut Self {
        self.slab(color, middle, size, Quat::IDENTITY)
    }

    fn rod(&mut self, color: Vec3, a: Vec3, b: Vec3, radius: f32) -> &mut Self {
        self.painted(color).bar(a, b, (radius, radius), 7);
        self
    }

    fn drum(&mut self, color: Vec3, a: Vec3, b: Vec3, radii: (f32, f32)) -> &mut Self {
        self.painted(color).bar(a, b, radii, 14);
        self
    }

    fn light(&mut self, color: Vec3, middle: Vec3, size: Vec3) -> &mut Self {
        self.seed += 1;
        self.glows = true;
        self.glow.tint(color);
        let place = Mat4::from_translation(middle);
        self.glow.block(place, size / 2.0, 0.0, 0.0, self.seed);
        self
    }

    fn wheel(&mut self, middle: Vec3, radius: f32, width: f32) -> &mut Self {
        let half = Vec3::Z * width / 2.0;
        self.drum(DARK, middle - half, middle + half, (radius, radius));
        let hub = half * 1.12;
        self.drum(
            STEEL,
            middle - hub,
            middle + hub,
            (radius * 0.45, radius * 0.45),
        )
    }

    fn done(self) -> Model {
        Model {
            body: self.body.finish(),
            tribe: self.owned.then(|| self.tribe.finish()),
            glow: self.glows.then(|| self.glow.finish()),
        }
    }
}

/// What a figure is caught doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Pose {
    Stand,
    /// One of [`STEPS`] moments of a stride.
    Walk(u8),
    /// Bent over some work, up or down.
    Work(bool),
    Aim,
    Lie,
}

pub const STEPS: u8 = 8;
/// Metres walked in a whole stride.
pub const STRIDE: f32 = 1.7;

/// People stand a little larger than life, to be told apart from above.
pub const LARGER: f32 = 1.28;

/// Somebody of `trade`.
pub fn person(trade: Profession, pose: Pose) -> Model {
    // Who has no garb of their own is told by its colour.
    let trade = match trade {
        Profession::Marksman => Profession::Soldier,
        Profession::Nurse => Profession::Medic,
        Profession::Miner | Profession::Scavenger => Profession::Hand,
        trade => trade,
    };
    let mut m = Maker::new(trade as u32 * 31);
    let (coat, legs) = match trade {
        Profession::Hand => (CLOTH, Vec3::new(0.16, 0.12, 0.085)),
        Profession::Soldier => (Vec3::new(0.075, 0.08, 0.085), Vec3::new(0.06, 0.06, 0.062)),
        Profession::Farmer => (Vec3::new(0.17, 0.36, 0.07), Vec3::new(0.15, 0.13, 0.09)),
        Profession::Driver => (Vec3::new(0.26, 0.10, 0.035), Vec3::new(0.07, 0.065, 0.06)),
        Profession::Mechanic => (Vec3::new(0.80, 0.50, 0.04), Vec3::new(0.10, 0.11, 0.14)),
        Profession::Scout => (Vec3::new(0.46, 0.36, 0.22), Vec3::new(0.30, 0.24, 0.16)),
        _ => (Vec3::new(0.85, 0.85, 0.82), Vec3::new(0.55, 0.55, 0.53)),
    };
    let skin = Vec3::new(0.42, 0.25, 0.15);
    let swing = match pose {
        Pose::Walk(step) => {
            (f32::from(step) / f32::from(STEPS) * std::f32::consts::TAU).sin() * 0.62
        }
        _ => 0.0,
    };
    let lean = match pose {
        Pose::Work(_) => -0.55,
        Pose::Walk(_) => -0.10,
        _ => 0.0,
    };
    // Turning about Z leans ahead when negative.
    let bend = Quat::from_rotation_z(lean);
    let hip = at(0.0, 0.88, 0.0);
    let up = |p: Vec3| hip + bend * (p - hip);
    for side in [-1.0_f32, 1.0] {
        let foot = hip + Quat::from_rotation_z(swing * side) * at(0.0, -0.80, 0.0);
        let hip = hip + Vec3::Z * side * 0.11;
        let foot = foot + Vec3::Z * side * 0.13;
        m.rod(legs, hip, foot, 0.095);
        m.cube(DARK, foot + at(0.05, -0.02, 0.0), at(0.30, 0.13, 0.15));
    }
    m.slab(coat, up(at(0.0, 1.17, 0.0)), at(0.30, 0.62, 0.46), bend);
    // The tribe's colour where it is seen from above: shoulders and a cloth down the back.
    m.slab(TRIBE, up(at(0.0, 1.47, 0.0)), at(0.36, 0.09, 0.62), bend);
    m.slab(TRIBE, up(at(-0.18, 1.14, 0.0)), at(0.05, 0.56, 0.34), bend);
    let head = up(at(0.03, 1.68, 0.0));
    m.slab(skin, head, at(0.25, 0.28, 0.23), bend);
    let hands: [Vec3; 2] = match pose {
        Pose::Work(false) => [at(0.52, 0.72, 0.17), at(0.50, 0.68, -0.17)],
        Pose::Work(true) => [at(0.50, 1.18, 0.17), at(0.48, 1.14, -0.17)],
        Pose::Aim => [at(0.62, 1.40, 0.02), at(0.28, 1.34, 0.14)],
        _ if trade == Profession::Soldier => [at(0.36, 1.05, -0.10), at(0.16, 1.02, 0.22)],
        _ => [at(swing * 0.42, 0.93, 0.32), at(-swing * 0.42, 0.93, -0.32)],
    };
    for (hand, side) in hands.into_iter().zip([1.0, -1.0]) {
        let side = if matches!(pose, Pose::Aim) || trade == Profession::Soldier {
            -side
        } else {
            side
        };
        m.rod(coat * 0.85, up(at(0.0, 1.40, side * 0.29)), hand, 0.072);
        m.cube(skin, hand, Vec3::splat(0.12));
    }
    let crown = |y: f32| up(at(0.03, y, 0.0));
    match trade {
        Profession::Hand => {
            // A hood and a carrying frame.
            m.slab(CLOTH * 0.8, crown(1.80), at(0.31, 0.12, 0.30), bend);
            m.slab(STEEL, up(at(-0.29, 1.16, 0.0)), at(0.10, 0.62, 0.42), bend);
        }
        Profession::Soldier => {
            m.slab(STEEL * 0.6, crown(1.80), at(0.35, 0.18, 0.33), bend);
            for side in [-0.34, 0.34] {
                m.slab(
                    STEEL * 0.7,
                    up(at(0.0, 1.46, side)),
                    at(0.27, 0.15, 0.17),
                    bend,
                );
            }
            m.slab(
                STEEL * 0.5,
                up(at(0.17, 1.18, 0.0)),
                at(0.07, 0.42, 0.38),
                bend,
            );
            m.light(CYAN, up(at(0.17, 1.70, 0.0)), at(0.04, 0.05, 0.20));
            let (butt, muzzle) = if pose == Pose::Aim {
                (at(0.10, 1.44, 0.10), at(1.22, 1.44, 0.04))
            } else {
                (at(0.02, 0.92, 0.26), at(0.66, 1.34, -0.42))
            };
            m.rod(DARK, butt, muzzle, 0.042);
        }
        Profession::Farmer => {
            // A wide hat.
            m.drum(PALE, crown(1.80), crown(1.86), (0.42, 0.36));
            m.drum(PALE * 0.9, crown(1.86), crown(1.98), (0.19, 0.15));
            m.slab(
                PALE * 0.8,
                up(at(0.16, 1.05, 0.0)),
                at(0.05, 0.55, 0.36),
                bend,
            );
            if matches!(pose, Pose::Work(_)) {
                let hand = hands[0];
                m.rod(
                    RUST,
                    hand - at(0.35, -0.55, 0.0),
                    hand + at(0.32, -0.55, 0.0),
                    0.03,
                );
            }
        }
        Profession::Driver => {
            m.slab(DARK * 1.5, crown(1.81), at(0.29, 0.13, 0.28), bend);
            m.light(LAMP * 0.5, up(at(0.17, 1.78, 0.0)), at(0.05, 0.08, 0.22));
            m.slab(PALE, up(at(0.02, 1.53, 0.0)), at(0.30, 0.11, 0.30), bend);
        }
        Profession::Mechanic => {
            m.slab(STEEL, crown(1.79), at(0.34, 0.20, 0.30), bend);
            m.slab(
                STEEL * 0.8,
                up(at(-0.32, 1.22, 0.0)),
                at(0.26, 0.60, 0.44),
                bend,
            );
            m.rod(
                STEEL,
                up(at(-0.32, 1.5, 0.2)),
                up(at(-0.18, 2.02, 0.30)),
                0.04,
            );
            m.light(LAMP, up(at(-0.18, 2.05, 0.30)), at(0.10, 0.10, 0.10));
            if matches!(pose, Pose::Work(_)) {
                m.rod(STEEL, hands[0], hands[0] + at(0.30, 0.24, 0.0), 0.045);
            }
        }
        Profession::Scout => {
            // A hood, a rolled blanket across the back and field glasses at the chest.
            m.slab(coat, crown(1.80), at(0.32, 0.16, 0.32), bend);
            let roll = [at(-0.24, 1.36, -0.34), at(-0.24, 1.36, 0.34)].map(up);
            m.rod(legs, roll[0], roll[1], 0.11);
            m.slab(STEEL, up(at(0.24, 1.26, 0.0)), at(0.10, 0.09, 0.22), bend);
        }
        _ => {
            m.slab(Vec3::splat(0.85), crown(1.80), at(0.29, 0.11, 0.28), bend);
            m.slab(
                Vec3::splat(0.85),
                up(at(-0.29, 1.18, 0.0)),
                at(0.18, 0.46, 0.44),
                bend,
            );
            // A cross on the pack and one on the cap.
            let red = Vec3::new(1.5, 0.06, 0.05);
            m.light(red, up(at(-0.39, 1.20, 0.0)), at(0.03, 0.30, 0.09));
            m.light(red, up(at(-0.39, 1.20, 0.0)), at(0.03, 0.09, 0.30));
            m.light(red, crown(1.865), at(0.22, 0.02, 0.07));
            m.light(red, crown(1.865), at(0.07, 0.02, 0.22));
        }
    }
    let turned = match pose {
        Pose::Lie => {
            Mat4::from_translation(Vec3::Y * 0.26)
                * Mat4::from_rotation_z(-1.5)
                * Mat4::from_translation(at(0.0, -0.9, 0.0))
        }
        _ => Mat4::IDENTITY,
    };
    grown(m.done(), turned)
}

/// The model moved by `place` and made [`LARGER`].
fn grown(model: Model, place: Mat4) -> Model {
    let change = |mut mesh: MeshData| {
        for position in &mut mesh.positions {
            *position = place.transform_point3(*position) * LARGER;
        }
        for normal in &mut mesh.normals {
            *normal = place.transform_vector3(*normal);
        }
        for tangent in &mut mesh.tangents {
            *tangent = place
                .transform_vector3(tangent.truncate())
                .extend(tangent.w);
        }
        mesh
    };
    Model {
        body: change(model.body),
        tribe: model.tribe.map(change),
        glow: model.glow.map(change),
    }
}

pub fn vehicle(kind: VehicleKind) -> Model {
    let mut m = Maker::new(500 + kind as u32);
    match kind {
        VehicleKind::Truck => {
            for x in [-1.75, -0.45, 1.75] {
                for z in [-1.12, 1.12] {
                    m.wheel(at(x, 0.58, z), 0.58, 0.42);
                }
            }
            m.cube(DARK * 1.4, at(0.0, 0.78, 0.0), at(5.0, 0.28, 1.5));
            // The cab, its hood and a bull bar.
            m.cube(PALE * 0.8, at(1.55, 1.58, 0.0), at(1.35, 1.30, 2.05));
            m.cube(PALE * 0.7, at(2.42, 1.22, 0.0), at(0.75, 0.62, 1.75));
            m.cube(DARK, at(1.75, 1.88, 0.0), at(1.05, 0.46, 2.10));
            m.cube(TRIBE, at(1.52, 2.27, 0.0), at(1.30, 0.10, 1.95));
            for z in [-0.62, 0.62] {
                m.rod(RUST, at(2.92, 0.55, z), at(2.92, 1.45, z), 0.07);
                m.light(LAMP, at(2.82, 1.25, z * 1.05), at(0.06, 0.18, 0.26));
            }
            m.rod(RUST, at(2.92, 1.30, -0.95), at(2.92, 1.30, 0.95), 0.07);
            // The open bed.
            m.cube(RUST, at(-1.05, 1.03, 0.0), at(3.10, 0.14, 2.15));
            for z in [-1.06, 1.06] {
                m.cube(RUST * 1.2, at(-1.05, 1.34, z), at(3.10, 0.52, 0.09));
                m.cube(TRIBE, at(-1.05, 1.36, z * 1.05), at(1.7, 0.30, 0.05));
            }
            m.cube(RUST * 1.2, at(-2.58, 1.34, 0.0), at(0.09, 0.52, 2.15));
            m.rod(STEEL, at(0.72, 0.95, 0.85), at(0.72, 2.75, 0.85), 0.08);
            m.light(CYAN * 0.7, at(-2.64, 1.02, 0.0), at(0.05, 0.08, 1.6));
        }
        VehicleKind::Buggy => {
            for x in [-1.25, 1.25] {
                for z in [-1.05, 1.05] {
                    let radius = if x < 0.0 { 0.60 } else { 0.50 };
                    m.wheel(at(x, radius, z), radius, 0.44);
                }
            }
            m.cube(DARK * 1.6, at(0.0, 0.66, 0.0), at(3.3, 0.24, 1.30));
            m.cube(TRIBE, at(1.20, 0.92, 0.0), at(1.25, 0.32, 1.10));
            m.cube(STEEL * 0.7, at(-1.35, 1.02, 0.0), at(0.85, 0.52, 1.10));
            m.cube(DARK, at(0.05, 0.90, 0.0), at(0.9, 0.30, 1.0));
            // The roll cage.
            for z in [-0.60, 0.60] {
                m.rod(RUST, at(0.70, 0.80, z), at(0.35, 1.72, z), 0.055);
                m.rod(RUST, at(0.35, 1.72, z), at(-0.70, 1.72, z), 0.055);
                m.rod(RUST, at(-0.70, 1.72, z), at(-1.55, 0.95, z), 0.055);
                m.light(LAMP, at(1.86, 0.92, z * 0.75), at(0.06, 0.16, 0.22));
            }
            m.cube(TRIBE, at(-0.18, 1.78, 0.0), at(0.95, 0.07, 1.20));
            m.light(CYAN * 0.7, at(-1.80, 1.02, 0.0), at(0.05, 0.08, 0.9));
        }
        VehicleKind::Ram => {
            for x in [-2.0, 0.0, 2.0] {
                for z in [-1.25, 1.25] {
                    m.wheel(at(x, 0.70, z), 0.70, 0.50);
                }
            }
            m.cube(RUST, at(-0.2, 1.45, 0.0), at(5.0, 1.25, 2.2));
            m.slab(
                RUST * 1.3,
                at(2.6, 1.15, 0.0),
                at(0.5, 1.7, 2.9),
                Quat::from_rotation_z(0.45),
            );
            for z in [-1.0, -0.33, 0.33, 1.0] {
                m.rod(STEEL, at(2.7, 0.75, z), at(3.6, 0.85, z), 0.09);
            }
            m.cube(TRIBE, at(-0.6, 2.13, 0.0), at(2.6, 0.12, 1.8));
            m.drum(DARK, at(-2.2, 2.0, 0.8), at(-2.2, 3.3, 0.8), (0.16, 0.13));
        }
        VehicleKind::Wain => {
            for x in [-2.6, -1.4, 2.2] {
                for z in [-1.25, 1.25] {
                    m.wheel(at(x, 0.72, z), 0.72, 0.34);
                }
            }
            m.cube(PALE * 0.7, at(2.3, 1.75, 0.0), at(1.3, 1.5, 2.1));
            m.cube(CLOTH, at(-0.9, 1.10, 0.0), at(4.6, 0.20, 2.4));
            for x in [-2.4, 0.4] {
                m.rod(PALE, at(x, 1.1, 0.0), at(x, 5.4, 0.0), 0.08);
                m.slab(
                    TRIBE,
                    at(x + 0.35, 3.8, 0.0),
                    at(0.05, 2.7, 2.6),
                    Quat::from_rotation_z(-0.18),
                );
            }
        }
    }
    m.done()
}

/// The gun of a buggy or, larger, of a ram, turning on its own around the origin.
pub fn gun(kind: VehicleKind) -> Model {
    let mut m = Maker::new(550);
    if kind == VehicleKind::Ram {
        m.drum(STEEL, at(0.0, 2.1, 0.0), at(0.0, 2.7, 0.0), (0.75, 0.6));
        m.rod(DARK, at(0.4, 2.45, 0.0), at(2.7, 2.55, 0.0), 0.13);
        return m.done();
    }
    m.drum(STEEL, at(0.0, 1.78, 0.0), at(0.0, 2.02, 0.0), (0.32, 0.26));
    m.cube(DARK * 1.5, at(0.05, 2.14, 0.0), at(0.72, 0.24, 0.34));
    for z in [-0.09, 0.09] {
        m.rod(DARK, at(0.3, 2.16, z), at(1.55, 2.16, z), 0.045);
    }
    m.cube(RUST, at(0.32, 2.20, 0.0), at(0.06, 0.55, 0.85));
    m.done()
}

/// Crates of `good` that fill a truck's bed.
pub fn cargo(good: Resource) -> Model {
    let mut m = Maker::new(560 + good as u32);
    let color = good_color(good) * 0.75;
    for i in 0..6_u8 {
        let (column, row) = (f32::from(i % 3), f32::from(i / 3));
        let middle = at(-2.05 + column * 0.98, 1.44, -0.5 + row);
        if good == Resource::Scrap {
            m.slab(
                color * 0.7,
                middle,
                at(0.85, 0.5, 0.8),
                Quat::from_rotation_y(f32::from(i)),
            );
        } else {
            let half = at(0.0, 0.42, 0.0);
            m.drum(color, middle - half, middle + half, (0.40, 0.40));
        }
    }
    m.done()
}

pub fn building(kind: BuildingKind) -> Model {
    let mut m = Maker::new(600 + kind as u32 * 40);
    let half = kind.spec().half;
    let (w, h, d) = (half.x * 2.0, half.y * 2.0, half.z * 2.0);
    // Everything stands on a slab that hides uneven ground.
    m.cube(DARK * 2.4, at(0.0, -0.35, 0.0), at(w + 0.5, 0.9, d + 0.5));
    match kind {
        BuildingKind::Camp => {
            // A crashed hauler's hull made into a hall, with a mast that can be seen from afar.
            m.cube(PALE * 0.62, at(0.0, h * 0.36, 0.0), at(w, h * 0.72, d));
            m.cube(
                PALE * 0.75,
                at(0.0, h * 0.84, 0.0),
                at(w * 0.74, h * 0.28, d * 0.78),
            );
            m.cube(TRIBE, at(0.0, h * 0.735, 0.0), at(w * 1.03, 0.14, d * 1.03));
            for x in [-1.0, 1.0] {
                m.slab(
                    RUST,
                    at(x * w * 0.49, h * 0.40, 0.0),
                    at(0.5, h * 0.85, d * 0.5),
                    Quat::from_rotation_z(x * 0.14),
                );
            }
            for z in [-1.0, 1.0] {
                m.cube(DARK, at(0.0, 0.95, z * d * 0.5), at(1.7, 1.9, 0.14));
                m.light(
                    LAMP,
                    at(0.0, 2.10, z * (d * 0.5 + 0.10)),
                    at(1.9, 0.14, 0.06),
                );
                for x in [-2.6, 2.6] {
                    m.light(
                        CYAN * 0.6,
                        at(x, 1.7, z * (d * 0.5 + 0.02)),
                        at(1.0, 0.36, 0.05),
                    );
                }
            }
            m.rod(STEEL, at(-1.6, h, 0.9), at(-1.6, h + 4.6, 0.9), 0.10);
            m.cube(TRIBE, at(-0.70, h + 3.9, 0.9), at(1.7, 1.1, 0.05));
            m.light(LAMP, at(-1.6, h + 4.75, 0.9), Vec3::splat(0.36));
            m.drum(
                STEEL,
                at(1.7, h * 0.98, -0.8),
                at(1.9, h + 0.75, -0.8),
                (0.25, 1.05),
            );
        }
        BuildingKind::Shelter | BuildingKind::Nursery => {
            // Three container bunks under patched canvas.
            for i in [-1.0, 0.0, 1.0] {
                let tone = [RUST * 1.3, PALE * 0.6, STEEL * 1.1][(i + 1.0) as usize];
                m.cube(
                    tone,
                    at(i * w * 0.33, h * 0.42, 0.0),
                    at(w * 0.30, h * 0.84, d),
                );
                m.light(
                    LAMP * 0.8,
                    at(i * w * 0.33, 1.25, d * 0.5 + 0.02),
                    at(0.55, 0.36, 0.05),
                );
            }
            for (z, tilt) in [(-0.27, 0.22), (0.27, -0.22)] {
                let place = at(0.0, h * 0.97, z * d);
                let turn = Quat::from_rotation_x(-tilt);
                m.slab(CLOTH, place, at(w * 1.08, 0.08, d * 0.62), turn);
            }
            m.cube(TRIBE, at(0.0, h * 1.10, 0.0), at(w * 1.10, 0.10, 0.45));
        }
        BuildingKind::Greenhouse => {
            m.cube(STEEL, at(0.0, 0.3, 0.0), at(w, 0.6, d));
            for i in 0..7_u8 {
                let x = -w * 0.47 + f32::from(i) * w * 0.94 / 6.0;
                for side in [-1.0, 1.0] {
                    let (a, b) = (
                        at(x, 0.6, side * d * 0.48),
                        at(x, h * 0.80, side * d * 0.30),
                    );
                    m.rod(PALE, a, b, 0.055);
                    m.rod(PALE, b, at(x, h, 0.0), 0.055);
                }
            }
            // Beds of green under light.
            for (i, z) in [-0.28, 0.0, 0.28].into_iter().enumerate() {
                let green = [Vec3::new(0.10, 0.32, 0.04), Vec3::new(0.22, 0.46, 0.06)][i % 2];
                for j in 0..9_u8 {
                    let x = -w * 0.44 + f32::from(j) * w * 0.11;
                    let tall = 0.5 + 0.16 * f32::from((j * 5 + i as u8) % 4);
                    m.cube(green, at(x, 0.6 + tall / 2.0, z * d), at(0.62, tall, 0.62));
                }
            }
            m.light(
                Vec3::new(1.0, 0.35, 1.5),
                at(0.0, h * 0.93, 0.0),
                at(w * 0.94, 0.07, 0.16),
            );
            m.cube(TRIBE, at(w * 0.5, 1.0, 0.0), at(0.14, 1.9, 1.5));
        }
        BuildingKind::Condenser => {
            m.drum(STEEL, Vec3::ZERO, at(0.0, h * 0.62, 0.0), (1.35, 0.95));
            for i in 0..5_u8 {
                let y = h * (0.62 + 0.07 * f32::from(i));
                m.drum(PALE, at(0.0, y, 0.0), at(0.0, y + 0.13, 0.0), (1.45, 1.45));
            }
            m.cube(TRIBE, at(0.0, h + 0.02, 0.0), at(1.0, 0.2, 1.0));
            m.light(
                Vec3::new(0.15, 0.7, 2.0),
                at(0.0, h * 0.30, 0.0),
                at(2.36, 0.22, 0.5),
            );
            m.light(
                Vec3::new(0.15, 0.7, 2.0),
                at(0.0, h * 0.30, 0.0),
                at(0.5, 0.22, 2.36),
            );
            m.drum(
                Vec3::new(0.05, 0.16, 0.30),
                at(1.25, 0.0, 1.15),
                at(1.25, 1.3, 1.15),
                (0.42, 0.42),
            );
        }
        BuildingKind::Workshop => {
            m.cube(
                RUST * 1.15,
                at(0.0, h * 0.40, -d * 0.12),
                at(w, h * 0.80, d * 0.76),
            );
            for i in [-1.0, 0.0, 1.0] {
                let place = at(i * w * 0.32, h * 0.87, -d * 0.12);
                m.slab(
                    STEEL,
                    place,
                    at(w * 0.33, 0.14, d * 0.80),
                    Quat::from_rotation_z(0.30),
                );
            }
            m.cube(
                DARK,
                at(0.0, h * 0.34, d * 0.26),
                at(w * 0.55, h * 0.66, 0.12),
            );
            m.light(LAMP, at(0.0, h * 0.72, d * 0.30), at(w * 0.55, 0.12, 0.08));
            // A crane over the yard.
            m.rod(
                TRIBE,
                at(w * 0.42, 0.0, d * 0.40),
                at(w * 0.42, h + 1.2, d * 0.40),
                0.16,
            );
            m.rod(
                TRIBE,
                at(w * 0.46, h + 1.1, d * 0.40),
                at(-w * 0.20, h + 1.1, d * 0.44),
                0.12,
            );
            m.rod(
                DARK,
                at(-w * 0.15, h + 1.1, d * 0.44),
                at(-w * 0.15, h * 0.55, d * 0.44),
                0.03,
            );
            m.wheel(at(-w * 0.38, 0.55, d * 0.42), 0.55, 0.4);
            m.cube(TRIBE, at(0.0, h * 0.80, d * 0.27), at(w * 0.9, 0.35, 0.10));
        }
        BuildingKind::Storehouse | BuildingKind::Mine => {
            for (i, x) in [-0.34, 0.0, 0.34].into_iter().enumerate() {
                let tone = [PALE * 0.7, STEEL * 1.3, PALE * 0.55][i];
                m.drum(
                    tone,
                    at(x * w, 0.0, 0.0),
                    at(x * w, h * 0.80, 0.0),
                    (1.08, 1.08),
                );
                m.drum(
                    TRIBE,
                    at(x * w, h * 0.80, 0.0),
                    at(x * w, h, 0.0),
                    (1.12, 0.35),
                );
            }
            m.cube(RUST, at(0.0, 0.55, d * 0.36), at(w * 0.95, 1.1, d * 0.26));
            m.cube(CLOTH, at(0.0, 0.45, -d * 0.38), at(w * 0.8, 0.9, d * 0.22));
            m.light(CYAN * 0.6, at(0.0, 1.25, d * 0.49), at(w * 0.7, 0.1, 0.06));
        }
        BuildingKind::Barracks => {
            m.cube(STEEL * 0.62, at(0.0, h * 0.44, 0.0), at(w, h * 0.88, d));
            for z in [-1.0, 1.0] {
                let place = at(0.0, h * 0.44, z * d * 0.5);
                let turn = Quat::from_rotation_x(z * -0.20);
                m.slab(DARK * 2.0, place, at(w * 1.02, h * 0.95, 0.24), turn);
                m.light(
                    Vec3::new(2.0, 0.25, 0.08),
                    at(0.0, h * 0.80, z * d * 0.47),
                    at(3.2, 0.12, 0.3),
                );
            }
            m.cube(TRIBE, at(0.0, h * 0.92, 0.0), at(w * 0.96, 0.14, d * 0.55));
            m.cube(DARK, at(w * 0.5, 1.0, 0.0), at(0.14, 2.0, 1.3));
            for x in [-0.42, 0.42] {
                m.rod(DARK, at(x * w, h * 0.9, 0.0), at(x * w, h + 1.0, 0.0), 0.06);
            }
        }
        BuildingKind::Infirmary => {
            m.cube(
                Vec3::splat(0.68),
                at(0.0, h * 0.44, 0.0),
                at(w, h * 0.88, d),
            );
            m.cube(TRIBE, at(0.0, h * 0.90, 0.0), at(w * 1.02, 0.12, d * 1.02));
            let red = Vec3::new(1.6, 0.06, 0.05);
            m.light(red, at(0.0, h * 0.96, 0.0), at(2.3, 0.1, 0.7));
            m.light(red, at(0.0, h * 0.96, 0.0), at(0.7, 0.1, 2.3));
            for z in [-1.0, 1.0] {
                m.cube(DARK, at(-1.5, 0.95, z * d * 0.5), at(1.2, 1.9, 0.12));
                m.light(
                    CYAN * 0.6,
                    at(1.1, 1.5, z * (d * 0.5 + 0.02)),
                    at(2.0, 0.4, 0.05),
                );
            }
        }
        BuildingKind::GuardPost => {
            for x in [-1.0, 1.0] {
                for z in [-1.0, 1.0] {
                    m.rod(
                        RUST,
                        at(x * 1.1, 0.0, z * 1.1),
                        at(x * 0.8, h * 0.62, z * 0.8),
                        0.11,
                    );
                }
            }
            m.cube(STEEL, at(0.0, h * 0.62, 0.0), at(2.3, 0.16, 2.3));
            for (x, z) in [(1.1, 0.0), (-1.1, 0.0), (0.0, 1.1), (0.0, -1.1)] {
                let size = if z == 0.0 {
                    at(0.12, 0.8, 2.3)
                } else {
                    at(2.3, 0.8, 0.12)
                };
                m.cube(DARK * 2.2, at(x, h * 0.72, z), size);
            }
            m.cube(TRIBE, at(0.0, h + 0.02, 0.0), at(2.6, 0.12, 2.6));
            for x in [-1.0, 1.0] {
                m.rod(RUST, at(x, h * 0.62, x), at(x, h, x), 0.07);
            }
            m.light(LAMP * 1.3, at(1.25, h * 0.92, 0.0), at(0.14, 0.24, 0.5));
        }
        BuildingKind::LanternHouse => {
            m.drum(PALE * 0.8, Vec3::ZERO, at(0.0, h * 0.40, 0.0), (2.9, 2.6));
            m.drum(
                TRIBE,
                at(0.0, h * 0.40, 0.0),
                at(0.0, h * 0.55, 0.0),
                (3.1, 1.0),
            );
            m.drum(
                PALE,
                at(0.0, h * 0.5, 0.0),
                at(0.0, h * 0.78, 0.0),
                (0.9, 0.8),
            );
            m.light(LAMP * 1.6, at(0.0, h * 0.88, 0.0), at(1.3, h * 0.17, 1.3));
            m.drum(
                RUST,
                at(0.0, h * 0.97, 0.0),
                at(0.0, h * 1.1, 0.0),
                (1.2, 0.1),
            );
        }
        BuildingKind::DeepWell => {
            m.drum(PALE * 0.6, Vec3::ZERO, at(0.0, 1.0, 0.0), (2.4, 2.2));
            for x in [-1.0, 1.0] {
                m.rod(RUST, at(x * 2.2, 0.0, 0.0), at(0.0, h * 1.2, 0.0), 0.14);
                m.rod(RUST, at(0.0, 0.0, x * 2.2), at(0.0, h * 1.2, 0.0), 0.14);
            }
            m.wheel(at(0.0, h * 0.95, 0.0), 0.8, 0.25);
            m.cube(TRIBE, at(0.0, h * 1.22, 0.0), at(1.4, 0.1, 1.4));
            m.light(
                Vec3::new(0.15, 0.7, 2.0),
                at(0.0, 1.0, 0.0),
                at(2.4, 0.08, 2.4),
            );
        }
        BuildingKind::Eyrie => {
            for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (0.0, 1.2)] {
                m.rod(
                    PALE,
                    at(x * 1.6, 0.0, z * 1.6),
                    at(x * 0.5, h * 0.8, z * 0.5),
                    0.11,
                );
            }
            m.drum(
                CLOTH,
                at(0.0, h * 0.76, 0.0),
                at(0.0, h * 0.86, 0.0),
                (1.0, 1.6),
            );
            m.slab(
                TRIBE,
                at(0.0, h * 1.02, 0.0),
                at(3.4, 0.08, 1.6),
                Quat::from_rotation_z(0.18),
            );
            m.rod(STEEL, at(0.0, h * 0.85, 0.0), at(0.0, h * 1.25, 0.0), 0.05);
        }
    }
    m.done()
}

/// What a clan makes of the camp they all begin with, around and on a [`BuildingKind::Camp`].
pub fn dressing(clan: Clan) -> Model {
    let mut m = Maker::new(900 + clan as u32 * 20);
    let high = BuildingKind::Camp.spec().half.y * 2.0;
    match clan {
        Clan::Lanternfolk => {
            for (x, z) in [(-5.4, -4.6), (5.4, -4.6), (-5.4, 4.6), (5.4, 4.6)] {
                m.rod(PALE, at(x, 0.0, z), at(x, 4.6, z), 0.09);
                m.light(LAMP * 1.4, at(x, 4.8, z), Vec3::splat(0.55));
                m.rod(DARK, at(x, 4.6, z), at(0.0, high + 2.0, 0.0), 0.03);
            }
        }
        Clan::Rustmarch => {
            for z in [-2.0, 0.0, 2.0] {
                m.drum(RUST, at(-3.4, 2.0, z), at(-3.4, 7.2, z), (0.42, 0.32));
            }
            for i in 0..9_u8 {
                let x = -4.4 + 1.1 * f32::from(i);
                m.rod(STEEL, at(x, 0.0, 4.6), at(x, 2.0, 5.6), 0.10);
            }
        }
        Clan::Saltwalkers => {
            for (x, z) in [(-4.8, 0.0), (4.8, 0.0)] {
                m.rod(PALE, at(x, 0.0, z), at(x, 7.4, z), 0.10);
                m.slab(
                    TRIBE,
                    at(x * 0.55, 5.6, z),
                    at(5.4, 0.06, 5.6),
                    Quat::from_rotation_z(-x.signum() * 0.42),
                );
            }
        }
        Clan::Thornwell => {
            for i in 0..18_u8 {
                let turn = f32::from(i) / 18.0 * std::f32::consts::TAU;
                if i % 9 > 1 {
                    let foot = at(turn.cos() * 7.0, 0.7, turn.sin() * 6.4);
                    m.slab(
                        Vec3::new(0.09, 0.20, 0.05),
                        foot,
                        at(1.1, 1.7, 2.4),
                        Quat::from_rotation_y(-turn),
                    );
                }
            }
        }
        Clan::Kestrels => {
            m.rod(PALE, at(3.2, 0.0, 3.0), at(3.2, 11.0, 3.0), 0.12);
            for y in [6.0, 8.0, 10.0] {
                m.slab(
                    TRIBE,
                    at(1.9, y, 3.0),
                    at(2.6, 0.5, 0.05),
                    Quat::from_rotation_z(0.2),
                );
            }
        }
    }
    m.done()
}

/// A clan's mark on a pole, to be told by its outline alone.
pub fn banner(clan: Clan) -> Model {
    let mut m = Maker::new(1000 + clan as u32 * 20);
    m.rod(PALE, Vec3::ZERO, at(0.0, 4.6, 0.0), 0.06);
    let turned = |turn: f32| Quat::from_rotation_z(turn);
    match clan {
        // A lamp; a cog on its edge; a sail; a leaf; two wings.
        Clan::Lanternfolk => {
            m.light(LAMP, at(0.0, 4.2, 0.0), at(0.5, 0.7, 0.5));
            m.cube(TRIBE, at(0.0, 3.2, 0.0), at(0.8, 1.2, 0.05));
        }
        Clan::Rustmarch => {
            m.cube(TRIBE, at(0.0, 3.9, 0.0), at(1.3, 1.3, 0.08));
            m.slab(TRIBE, at(0.0, 3.9, 0.0), at(1.3, 1.3, 0.10), turned(0.785));
        }
        Clan::Saltwalkers => {
            m.slab(TRIBE, at(0.55, 3.4, 0.0), at(0.9, 2.2, 0.05), turned(0.35));
        }
        Clan::Thornwell => {
            m.slab(TRIBE, at(0.0, 3.7, 0.0), at(0.9, 0.9, 0.06), turned(0.785));
            m.cube(TRIBE, at(0.0, 2.8, 0.0), at(0.35, 1.0, 0.06));
        }
        Clan::Kestrels => {
            m.slab(TRIBE, at(-0.75, 4.2, 0.0), at(1.6, 0.4, 0.05), turned(-0.5));
            m.slab(TRIBE, at(0.75, 4.2, 0.0), at(1.6, 0.4, 0.05), turned(0.5));
        }
    }
    m.done()
}

/// A pile of `good` about 4 m across, for a full deposit.
pub fn deposit(good: Resource) -> Model {
    let mut m = Maker::new(700 + good as u32 * 50);
    let mut dice = Dice::new(41 + good as u32);
    let color = good_color(good);
    match good {
        Resource::Water => {
            // A cracked main that still holds water.
            m.drum(
                STEEL * 0.8,
                at(0.0, -0.4, 0.0),
                at(0.0, 0.55, 0.0),
                (2.2, 2.05),
            );
            m.light(
                Vec3::new(0.02, 0.30, 0.75),
                at(0.0, 0.56, 0.0),
                at(2.6, 0.04, 2.6),
            );
            m.rod(RUST, at(-1.2, 0.0, 1.2), at(-1.2, 2.0, 1.2), 0.22);
            m.rod(RUST, at(-1.2, 1.9, 1.2), at(-0.2, 1.9, 0.4), 0.18);
        }
        Resource::Food => {
            for i in 0..11_u8 {
                let turn = f32::from(i) * 2.4;
                let away = 0.55 * f32::from(i).sqrt();
                let place = at(turn.cos() * away, 0.36, turn.sin() * away);
                let turn = Quat::from_rotation_y(turn);
                m.slab(
                    color * dice.between(0.35, 0.8),
                    place,
                    at(0.85, 0.72, 0.6),
                    turn,
                );
            }
            m.cube(PALE, at(0.0, 0.95, 0.0), at(0.9, 0.5, 0.7));
        }
        Resource::Fuel => {
            for i in 0..12_u8 {
                let turn = f32::from(i) * 2.4;
                let away = 0.62 * f32::from(i).sqrt();
                let foot = at(turn.cos() * away, 0.0, turn.sin() * away);
                let tone = color * dice.between(0.45, 0.95);
                if i % 5 == 4 {
                    let side = at(0.45, 0.35, 0.2);
                    m.drum(
                        tone,
                        foot + side,
                        foot + at(-0.45, 0.35, -0.2),
                        (0.34, 0.34),
                    );
                } else {
                    m.drum(tone, foot, foot + Vec3::Y * 1.05, (0.36, 0.36));
                }
            }
        }
        Resource::Scrap => {
            for i in 0..26_u8 {
                let turn = f32::from(i) * 2.4;
                let away = 0.42 * f32::from(i).sqrt();
                let up = 1.35 * (1.0 - away / 2.4);
                let place = at(turn.cos() * away, up * 0.75, turn.sin() * away);
                let tone = [STEEL * 1.5, RUST * 1.3, STEEL, PALE * 0.7][usize::from(i % 4)];
                let turn = Quat::from_euler(
                    render_engine::glam::EulerRot::YXZ,
                    dice.between(0.0, 6.0),
                    dice.between(-0.7, 0.7),
                    dice.between(-0.7, 0.7),
                );
                let size = at(
                    dice.between(0.5, 1.5),
                    dice.between(0.08, 0.4),
                    dice.between(0.3, 0.9),
                );
                m.slab(tone, place, size, turn);
            }
        }
    }
    m.done()
}

/// A piece of scenery for half extents of 1 (boulders), or of its own size.
pub fn scenery(kind: Scenery, half: Vec3, seed: u32) -> Model {
    let mut m = Maker::new(seed);
    match kind {
        Scenery::Boulder => {
            m.body.tint(Vec3::new(0.40, 0.27, 0.17));
            m.body.stone(1.12, 0.30, seed);
        }
        Scenery::Ruin => {
            // A wall that lost its top, with rods sticking out.
            let mut dice = Dice::new(seed);
            let columns = 6_u8;
            let width = 2.0 * half.x / f32::from(columns);
            for i in 0..columns {
                let x = -half.x + (f32::from(i) + 0.5) * width;
                let tall = 2.0 * half.y * dice.between(0.62, 1.12);
                let tone = Vec3::new(0.40, 0.37, 0.33) * dice.between(0.8, 1.1);
                let size = at(width * 1.01, tall + 0.6, half.z * 2.0);
                m.cube(tone, at(x, tall / 2.0 - 0.3, 0.0), size);
                if i % 2 == 0 {
                    let lean = dice.between(-0.3, 0.3);
                    m.rod(
                        RUST,
                        at(x, tall - 0.2, 0.0),
                        at(x + lean, tall + 0.7, lean),
                        0.035,
                    );
                }
            }
            for _ in 0..5 {
                let place = at(
                    dice.between(-half.x, half.x),
                    0.12,
                    dice.between(0.5, 1.5) * if dice.next() > 0.5 { 1.0 } else { -1.0 },
                );
                let turn = Quat::from_rotation_y(dice.between(0.0, 3.0));
                m.slab(Vec3::new(0.36, 0.33, 0.29), place, at(0.7, 0.4, 0.5), turn);
            }
        }
        Scenery::Hulk => {
            // A dead machine, half sunk.
            let tilt = Quat::from_rotation_x(0.10);
            m.slab(
                RUST,
                at(0.0, 0.7, 0.0),
                at(half.x * 2.0, 1.2, half.z * 1.7),
                tilt,
            );
            m.slab(
                RUST * 0.7,
                at(-0.9, 1.6, 0.05),
                at(half.x * 0.9, 0.9, half.z * 1.4),
                tilt,
            );
            m.slab(
                DARK,
                at(-0.9, 1.7, 0.05),
                at(half.x * 0.7, 0.5, half.z * 1.46),
                tilt,
            );
            for x in [-0.62, 0.0, 0.62] {
                for z in [-0.85, 0.85] {
                    m.wheel(at(x * half.x, 0.25, z * half.z), 0.6, 0.35);
                }
            }
            m.rod(
                STEEL,
                at(half.x * 0.3, 1.2, 0.2),
                at(half.x * 0.95, 2.4, 0.6),
                0.09,
            );
        }
    }
    m.done()
}

/// A flat ring of radius 1 for whoever is selected.
pub fn ring() -> MeshData {
    let mut shaper = Shaper::new(1.0);
    shaper.sheet(36, 1, |column, row| {
        let turn = column as f32 / 36.0 * std::f32::consts::TAU;
        let radius = if row == 0 { 1.0 } else { 0.84 };
        let place = at(turn.cos() * radius, 0.0, turn.sin() * radius);
        (place, render_engine::glam::Vec2::ZERO, Vec3::ONE)
    });
    shaper.finish()
}

/// A thin box from the origin along +X, 1 m long, for the trace of a shot.
pub fn beam() -> MeshData {
    let mut shaper = Shaper::new(1.0);
    let place = Mat4::from_translation(at(0.5, 0.0, 0.0));
    shaper.block(place, at(0.5, 0.5, 0.5), 0.0, 0.0, 1);
    shaper.finish()
}

/// What somebody carries on their back.
pub fn load(good: Resource) -> Model {
    let mut m = Maker::new(580 + good as u32);
    let color = good_color(good) * 0.8;
    m.cube(color, Vec3::ZERO, at(0.42, 0.62, 0.62));
    m.cube(DARK, Vec3::ZERO, at(0.46, 0.08, 0.66));
    m.done()
}
