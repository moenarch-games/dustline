//! What a tribe's leader can do. The player and the other tribes act through these alone.

use glam::Vec2;
use serde::{Deserialize, Serialize};
use std::fmt;

use crate::building::BuildingKind;
use crate::goods::Resource;
use crate::ids::{BaseId, BuildingId, PersonId, Target, Unit, VehicleId};
use crate::people::Profession;
use crate::vehicle::VehicleKind;

/// What a unit in the field is to do until it is told otherwise.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Order {
    /// Go there and guard the place; with `engage`, stop and fight whoever is met on the way.
    Go {
        to: Vec2,
        engage: bool,
    },
    Attack {
        target: Target,
    },
    /// Keep a place against whoever comes near, for as long as it takes: by turns the guards go home
    /// to eat, sleep and heal, and come back.
    Guard {
        at: Vec2,
    },
    /// Fall back to the nearest camp of their own, shooting but stopping for nobody. There the order
    /// ends.
    Home,
    /// Stay beside another unit and fight for it.
    Escort {
        unit: Unit,
    },
    /// Sit in a vehicle, at its gun where it has one.
    Man {
        vehicle: VehicleId,
    },
}

/// Where a hauler loads.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Source {
    /// A site by its number in [`crate::World::sites`].
    Site(u32),
    Base(BaseId),
}

/// A vehicle's round: load at `from`, unload at `to`, again and again.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Route {
    pub from: Source,
    pub to: BaseId,
    /// What to bring; without it, what `to` is shortest of.
    pub good: Option<Resource>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Command {
    /// Teach people a profession. For a second one see [`crate::people::terms`].
    Train {
        people: Vec<PersonId>,
        to: Profession,
    },
    Build {
        base: BaseId,
        kind: BuildingKind,
        at: Vec2,
        yaw: f32,
    },
    /// Tear a building down for half its scrap.
    Demolish {
        building: BuildingId,
    },
    /// Burn a camp of ours down that is not the last: what stood there and what lay in store is shared out
    /// among our people who are near and carry it to the next camp, where everybody goes who lived here;
    /// see [`crate::conquest`].
    Burn {
        base: BaseId,
    },
    /// Let go who was taken from their people and has not settled yet; see [`crate::custody`].
    LetGo {
        people: Vec<PersonId>,
    },
    Make {
        workshop: BuildingId,
        kind: VehicleKind,
    },
    Order {
        units: Vec<Unit>,
        order: Order,
    },
    /// Back to work: drops orders, routes and foundings.
    Release {
        units: Vec<Unit>,
    },
    Board {
        people: Vec<PersonId>,
        vehicle: VehicleId,
    },
    /// Everybody but the driver gets out.
    Unload {
        vehicle: VehicleId,
    },
    Haul {
        vehicle: VehicleId,
        route: Route,
    },
    /// Load a truck with a camp's goods and set the camp up at `at`.
    Found {
        vehicle: VehicleId,
        at: Vec2,
    },
    /// Make people live at another base.
    Settle {
        people: Vec<PersonId>,
        base: BaseId,
    },
    Focus {
        base: BaseId,
        good: Option<Resource>,
    },
    /// Whether the tribe should have children now, or wait.
    Children {
        welcome: bool,
    },
    /// Bring two together who are single, instead of waiting whom they find.
    Introduce {
        a: PersonId,
        b: PersonId,
    },
    /// Whether the tribe spares who does not fight, and takes camps instead of burning them; see
    /// [`crate::conquest`].
    Quarter {
        give: bool,
    },
    /// Keep the unwilling to work in the camp, from where they cannot run, or let them out; see
    /// [`crate::custody`].
    Keep {
        people: Vec<PersonId>,
        kept: bool,
    },
    /// Put plates on those of `people` who bear arms and are at a camp with a workshop. They stop much of what a
    /// rifle does, and nothing of a long rifle or a gun on wheels.
    Plate {
        people: Vec<PersonId>,
    },
    Squad {
        people: Vec<PersonId>,
        squad: Option<u8>,
    },
}

/// Why a command was not carried out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    Over,
    NotYours,
    NobodyFree,
    TooExpensive,
    NoRoom,
    TooFar,
    TooNear,
    Unready,
    Busy,
    NoSeat,
    NotATruck,
    AChild,
    Unexplored,
    /// Another clan's building or vehicle.
    NotOurs,
    /// Against the customs of the clan.
    NotOurWay,
    /// Whoever might still run from who took them gets no rifle.
    Untrusted,
    OnlyOne,
    /// The two are no couple: kin, not single, in mourning, unwilling or of different camps.
    NoMatch,
    /// Plates are made in a workshop, for people who bear arms and are there.
    NoWorkshop,
    /// There is nowhere to fall back to.
    NoCamp,
    /// Nobody burns the only camp they have.
    LastCamp,
    /// Enemies stand in it.
    Beset,
    Nonsense,
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Over => "The match is over",
            Self::NotYours => "Not yours to command",
            Self::NobodyFree => "Nobody can do that now",
            Self::TooExpensive => "Not enough in store",
            Self::NoRoom => "No level, free ground there",
            Self::TooFar => "Too far from the base",
            Self::TooNear => "Too near another camp",
            Self::Unready => "Not finished yet",
            Self::Busy => "Already making a vehicle",
            Self::NoSeat => "No free seat",
            Self::NotATruck => "Only a truck or a wain can carry a camp",
            Self::AChild => "Nobody raises a weapon against a child",
            Self::Unexplored => "Nobody of ours has been there yet",
            Self::NotOurs => "Our people do not know how to make that",
            Self::NotOurWay => "That is not the way of our people",
            Self::Untrusted => "Nobody arms captives who might still run",
            Self::OnlyOne => "The tribe has one already",
            Self::NoMatch => "Those two will not have each other",
            Self::NoWorkshop => "Plates are made in a workshop, for soldiers who are there",
            Self::NoCamp => "We have no camp to go back to",
            Self::LastCamp => "It is the only camp we have",
            Self::Beset => "Enemies stand in it",
            Self::Nonsense => "That cannot be done",
        })
    }
}

impl std::error::Error for Refusal {}
