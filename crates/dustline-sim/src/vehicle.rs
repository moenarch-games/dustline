//! Vehicles: who sits in them, what they carry, and how they steer.

use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};

use crate::clan::Clan;
use crate::combat::{MOUNTED_GUN, RAM_GUN, Weapon};
use crate::command::{Order, Route};
use crate::goods::{Resource, Stock};
use crate::ids::{BaseId, PersonId, Target, TribeId, VehicleId};
use crate::land::{bearing, half_turn, heading};
use crate::people::Way;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum VehicleKind {
    /// Carries goods and people, and founds new bases.
    Truck,
    /// Fast, with a gun that somebody has to man.
    Buggy,
    /// Only the Rustmarch: slow, armoured, with a gun that breaks walls.
    Ram,
    /// Only the Saltwalkers: a truck of a wagon that draws water from the air.
    Wain,
}

/// What a kind of vehicle is and does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Build {
    pub name: &'static str,
    /// What making one costs, and the seconds a skilled mechanic needs.
    pub scrap: f32,
    pub fuel: f32,
    pub labour: f32,
    pub toughness: f32,
    /// Metres a second on level ground.
    pub speed: f32,
    /// Seats beside the driver's.
    pub seats: usize,
    pub cargo: f32,
    /// What whoever mans it shoots with.
    pub gun: Option<Weapon>,
    pub purpose: &'static str,
}

impl VehicleKind {
    pub const ALL: [Self; 4] = [Self::Truck, Self::Buggy, Self::Ram, Self::Wain];

    /// The only clan that can make it; `None` if everybody can.
    #[must_use]
    pub const fn owner(self) -> Option<Clan> {
        match self {
            Self::Ram => Some(Clan::Rustmarch),
            Self::Wain => Some(Clan::Saltwalkers),
            _ => None,
        }
    }

    /// Whether it is made for goods, and can carry a camp.
    #[must_use]
    pub const fn hauls(self) -> bool {
        matches!(self, Self::Truck | Self::Wain)
    }

    #[must_use]
    pub const fn build(self) -> Build {
        match self {
            Self::Truck => Build {
                name: "Truck",
                scrap: 45.0,
                fuel: 5.0,
                labour: 50.0,
                toughness: 260.0,
                speed: 9.5,
                seats: 6,
                cargo: 60.0,
                gun: None,
                purpose: "Hauls 60 units, carries 6 people and founds bases.",
            },
            Self::Buggy => Build {
                name: "Buggy",
                scrap: 55.0,
                fuel: 8.0,
                labour: 55.0,
                toughness: 170.0,
                speed: 13.0,
                seats: 1,
                cargo: 10.0,
                gun: Some(MOUNTED_GUN),
                purpose: "Fast, with a gun. Needs a driver and a gunner.",
            },
            Self::Ram => Build {
                name: "Ram",
                scrap: 105.0,
                fuel: 14.0,
                labour: 95.0,
                toughness: 520.0,
                speed: 8.0,
                seats: 3,
                cargo: 10.0,
                gun: Some(RAM_GUN),
                purpose: "Armoured, with a gun that breaks walls. Needs a driver and a gunner.",
            },
            Self::Wain => Build {
                name: "Salt wain",
                scrap: 60.0,
                fuel: 5.0,
                labour: 60.0,
                toughness: 360.0,
                speed: 8.5,
                seats: 8,
                cargo: 90.0,
                gun: None,
                purpose: "Hauls 90 units, carries 8, founds bases, and draws water from the air as it goes.",
            },
        }
    }
}

/// Fuel a tank holds, and metres driven on one unit.
pub const TANK: f32 = 20.0;
pub const METRES_PER_FUEL: f32 = 110.0;
/// What a vehicle can still do on an empty tank, as a share of its speed.
pub const LIMP: f32 = 0.18;
/// The tightest circle a vehicle drives, in metres.
pub const TURNING_RADIUS: f32 = 5.5;
const ACCELERATION: f32 = 4.5;
const BRAKES: f32 = 10.0;
const REVERSE: f32 = 3.5;

/// Where a hauling vehicle is in its round.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Leg {
    Fetch,
    Bring,
}

/// Why a vehicle stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Halt {
    NoDriver,
    NoFuel,
    StoreFull,
    NothingToHaul,
    NotEnough,
    NoWay,
}

impl std::fmt::Display for Halt {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::NoDriver => "waits for a driver",
            Self::NoFuel => "out of fuel, limps",
            Self::StoreFull => "the store is full",
            Self::NothingToHaul => "nothing to haul there",
            Self::NoWay => "cannot get there",
            Self::NotEnough => "waits for the goods of a new base",
        })
    }
}

/// How far the founding of a base has come.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Founding {
    pub at: Vec2,
    pub loaded: bool,
    /// Seconds of unpacking done.
    pub unpacked: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Vehicle {
    pub id: VehicleId,
    pub tribe: TribeId,
    pub base: BaseId,
    pub kind: VehicleKind,
    pub health: f32,
    pub fuel: f32,
    pub cargo: Stock,
    pub driver: Option<PersonId>,
    pub riders: Vec<PersonId>,
    /// Where the wheels stand.
    pub at: Vec3,
    pub heading: f32,
    /// Metres a second ahead, negative backwards.
    pub speed: f32,
    pub order: Option<Order>,
    pub route: Option<(Route, Leg)>,
    pub founding: Option<Founding>,
    pub halt: Option<Halt>,
    /// How much it has hauled home in all.
    pub delivered: f32,
    pub way: Way,
    /// Seconds it still backs out of where it is stuck.
    pub backing: f32,
    pub aim: Option<Target>,
    pub reload: f32,
    pub gone: bool,
}

impl Vehicle {
    #[must_use]
    pub fn spot(&self) -> Vec2 {
        Vec2::new(self.at.x, self.at.z)
    }

    #[must_use]
    pub fn room(&self) -> f32 {
        (self.kind.build().cargo - self.cargo.total()).max(0.0)
    }

    /// Whether anything waits for it to move.
    #[must_use]
    pub fn is_wanted(&self) -> bool {
        self.order.is_some() || self.route.is_some() || self.founding.is_some()
    }

    /// Whether its gun has somebody to fire it.
    #[must_use]
    pub fn is_manned(&self) -> bool {
        self.kind.build().gun.is_some() && !self.riders.is_empty()
    }

    /// The good it carries most of.
    #[must_use]
    pub fn main_cargo(&self) -> Option<Resource> {
        Resource::ALL
            .into_iter()
            .filter(|good| self.cargo[*good] > 0.01)
            .max_by(|a, b| self.cargo[*a].total_cmp(&self.cargo[*b]))
    }

    /// Steers for a tick towards `to` (or to a stand without one), arriving within `reach` when
    /// `last`. `grade` is how steeply the ground rises ahead.
    pub fn steer(&mut self, to: Option<(Vec2, bool)>, grade: f32, dt: f32) {
        let top = self.kind.build().speed * if self.fuel > 0.0 { 1.0 } else { LIMP };
        let top = top * (1.0 - 1.1 * grade.clamp(-0.1, 0.55));
        let mut target = 0.0;
        let mut turn = 0.0;
        if let Some((to, last)) = to {
            let off = to - self.spot();
            let angle = half_turn(bearing(off) - self.heading);
            let distance = off.length();
            // The middle of the circle it drives with the wheels turned towards it: around what
            // lies there it would drive forever.
            let middle = heading(self.heading + angle.signum() * std::f32::consts::FRAC_PI_2);
            let circled = (off - middle * TURNING_RADIUS).length() < 0.6 * TURNING_RADIUS;
            if circled && self.backing <= 0.0 {
                self.backing = 1.2;
            }
            if self.backing > 0.0 {
                self.backing -= dt;
                target = -REVERSE;
                turn = -angle.signum();
            } else if angle.abs() > 1.9 && distance < 3.0 * TURNING_RADIUS {
                // Behind it and too close to drive around to: back and turn.
                target = -REVERSE;
                turn = -angle.signum();
            } else {
                // Slow into turns and before the end.
                target = top * (1.0 - 0.62 * (angle.abs() / 1.2).min(1.0));
                if last {
                    target = target.min((2.0 * 0.45 * BRAKES * distance).sqrt()).max(1.2);
                }
                turn = (angle * 2.4).clamp(-1.0, 1.0);
            }
        }
        let change = target - self.speed;
        let limit = if target.abs() < self.speed.abs() {
            BRAKES
        } else {
            ACCELERATION
        } * dt;
        self.speed += change.clamp(-limit, limit);
        // Turning needs driving: the wheels follow a circle.
        let most = self.speed / TURNING_RADIUS;
        self.heading =
            half_turn(self.heading + turn * most.abs().min(1.5) * self.speed.signum() * dt);
        if self.speed == 0.0 && to.is_none() {
            self.backing = 0.0;
        }
    }

    /// The metres it moves in a tick.
    #[must_use]
    pub fn stride(&self, dt: f32) -> Vec2 {
        heading(self.heading) * self.speed * dt
    }
}
