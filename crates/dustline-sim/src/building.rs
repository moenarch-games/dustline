//! What a tribe builds, and the bases it belongs to.

use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};

use crate::clan::Clan;
use crate::goods::{Resource, Stock};
use crate::ids::{BaseId, BuildingId, TribeId};
use crate::land::turned;
use crate::nav::Footprint;
use crate::people::Profession;
use crate::vehicle::VehicleKind;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BuildingKind {
    /// The heart of a base: its store, its kitchen and a few bunks. A truck founds it.
    Camp,
    Shelter,
    Greenhouse,
    Condenser,
    Workshop,
    Storehouse,
    Barracks,
    Infirmary,
    GuardPost,
    Mine,
    /// Children live and are looked after in it.
    Nursery,
    /// Only the Lanternfolk: a school under a lamp.
    LanternHouse,
    /// Only the Thornwell: water from the ground.
    DeepWell,
    /// Only the Kestrels: a guard post for two, taller than any other.
    Eyrie,
}

/// What a kind of building is and does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spec {
    pub name: &'static str,
    pub purpose: &'static str,
    /// Scrap it costs.
    pub scrap: f32,
    /// Seconds of one skilled mechanic's work.
    pub labour: f32,
    pub half: Vec3,
    pub toughness: f32,
    pub beds: usize,
    /// Working places, and whose.
    pub places: usize,
    pub trade: Option<Profession>,
    /// How much of every resource it lets the base keep.
    pub store: f32,
}

impl BuildingKind {
    pub const ALL: [Self; 14] = [
        Self::Camp,
        Self::Shelter,
        Self::Greenhouse,
        Self::Condenser,
        Self::Workshop,
        Self::Storehouse,
        Self::Barracks,
        Self::Infirmary,
        Self::GuardPost,
        Self::Mine,
        Self::Nursery,
        Self::LanternHouse,
        Self::DeepWell,
        Self::Eyrie,
    ];

    /// The only clan that can build it; `None` if everybody can.
    #[must_use]
    pub const fn owner(self) -> Option<Clan> {
        match self {
            Self::LanternHouse => Some(Clan::Lanternfolk),
            Self::DeepWell => Some(Clan::Thornwell),
            Self::Eyrie => Some(Clan::Kestrels),
            _ => None,
        }
    }

    /// How high over the ground those who work in it stand.
    #[must_use]
    pub const fn deck(self) -> f32 {
        match self {
            Self::GuardPost => 3.1,
            Self::Eyrie => 6.27,
            _ => 0.0,
        }
    }

    /// Whether soldiers stand on it, shoot farther and are hard to hit.
    #[must_use]
    pub const fn is_post(self) -> bool {
        matches!(self, Self::GuardPost | Self::Eyrie)
    }

    /// Whether a tribe has only one of it at a time.
    #[must_use]
    pub const fn is_single(self) -> bool {
        matches!(self, Self::DeepWell)
    }

    /// Whether children live and are kept safe in it.
    #[must_use]
    pub const fn is_home(self) -> bool {
        matches!(
            self,
            Self::Camp | Self::Shelter | Self::Nursery | Self::LanternHouse
        )
    }

    #[must_use]
    pub const fn spec(self) -> Spec {
        let none = Spec {
            name: "",
            purpose: "",
            scrap: 0.0,
            labour: 0.0,
            half: Vec3::ONE,
            toughness: 400.0,
            beds: 0,
            places: 0,
            trade: None,
            store: 0.0,
        };
        match self {
            Self::Camp => Spec {
                name: "Camp",
                purpose: "Store, kitchen and 8 bunks; a base lives as long as its camp",
                half: Vec3::new(4.0, 1.9, 3.4),
                toughness: 1400.0,
                beds: 8,
                store: 250.0,
                ..none
            },
            Self::Shelter => Spec {
                name: "Shelter",
                purpose: "8 beds; without a bed people rest badly",
                scrap: 26.0,
                labour: 36.0,
                half: Vec3::new(3.4, 1.3, 2.2),
                beds: 8,
                ..none
            },
            Self::Greenhouse => Spec {
                name: "Greenhouse",
                purpose: "3 farmers grow food from water",
                scrap: 22.0,
                labour: 32.0,
                half: Vec3::new(4.2, 1.2, 2.4),
                toughness: 260.0,
                places: 3,
                trade: Some(Profession::Farmer),
                ..none
            },
            Self::Condenser => Spec {
                name: "Condenser",
                purpose: "Draws water from the air by itself",
                scrap: 28.0,
                labour: 32.0,
                half: Vec3::new(1.5, 2.6, 1.5),
                toughness: 260.0,
                ..none
            },
            Self::Workshop => Spec {
                name: "Workshop",
                purpose: "Mechanics build vehicles here and mend those parked near it",
                scrap: 45.0,
                labour: 55.0,
                half: Vec3::new(4.2, 2.0, 3.2),
                toughness: 520.0,
                places: 2,
                trade: Some(Profession::Mechanic),
                ..none
            },
            Self::Storehouse => Spec {
                name: "Storehouse",
                purpose: "Room for 250 more of everything",
                scrap: 26.0,
                labour: 32.0,
                half: Vec3::new(3.4, 1.7, 2.6),
                store: 250.0,
                ..none
            },
            Self::Barracks => Spec {
                name: "Barracks",
                purpose: "Soldiers train here in half the time and drill when idle",
                scrap: 40.0,
                labour: 48.0,
                half: Vec3::new(4.2, 1.6, 2.6),
                toughness: 520.0,
                places: 6,
                trade: Some(Profession::Soldier),
                ..none
            },
            Self::Infirmary => Spec {
                name: "Infirmary",
                purpose: "Medics heal the wounded and the sick in its 6 beds",
                scrap: 34.0,
                labour: 40.0,
                half: Vec3::new(3.2, 1.4, 2.4),
                places: 2,
                trade: Some(Profession::Medic),
                ..none
            },
            Self::GuardPost => Spec {
                name: "Guard post",
                purpose: "One soldier in it shoots farther and is hard to hit",
                scrap: 22.0,
                labour: 28.0,
                half: Vec3::new(1.3, 2.4, 1.3),
                places: 1,
                trade: Some(Profession::Soldier),
                ..none
            },
            Self::Mine => Spec {
                name: "Mine",
                purpose: "4 miners dig water, scrap or fuel from under the camp, whatever is shortest",
                scrap: 30.0,
                labour: 44.0,
                half: Vec3::new(3.4, 1.7, 2.6),
                places: 4,
                trade: Some(Profession::Miner),
                ..none
            },
            Self::Nursery => Spec {
                name: "Nursery",
                purpose: "2 nurses look after 16 children, who grow up faster; 4 beds",
                scrap: 26.0,
                labour: 36.0,
                half: Vec3::new(3.4, 1.3, 2.2),
                beds: 4,
                places: 2,
                trade: Some(Profession::Nurse),
                ..none
            },
            Self::LanternHouse => Spec {
                name: "Lantern house",
                purpose: "Children from ten on learn a trade in it; its lamp is seen from afar and heals grief",
                scrap: 38.0,
                labour: 44.0,
                half: Vec3::new(3.0, 3.6, 3.0),
                toughness: 520.0,
                beds: 4,
                ..none
            },
            Self::DeepWell => Spec {
                name: "Deep well",
                purpose: "Draws water from the ground, however dry the air; one for the tribe",
                scrap: 42.0,
                labour: 60.0,
                half: Vec3::new(2.6, 2.2, 2.6),
                toughness: 700.0,
                ..none
            },
            Self::Eyrie => Spec {
                name: "Eyrie",
                purpose: "Two soldiers on it see and shoot farther than anybody and are hard to hit",
                scrap: 40.0,
                labour: 46.0,
                half: Vec3::new(1.7, 4.2, 1.7),
                toughness: 420.0,
                places: 2,
                trade: Some(Profession::Soldier),
                ..none
            },
        }
    }
}

/// What lies under a camp for miners to dig out.
pub const SEAM: f32 = 500.0;
/// Beds of an infirmary, which only the sick and wounded use.
pub const SICKBEDS: usize = 6;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Building {
    pub id: BuildingId,
    pub kind: BuildingKind,
    pub tribe: TribeId,
    pub base: BaseId,
    pub at: Vec2,
    pub yaw: f32,
    pub health: f32,
    /// How much of it stands, up to 1.
    pub built: f32,
    /// The vehicle being made here and how much of it is done.
    pub making: Option<(VehicleKind, f32)>,
    pub gone: bool,
}

impl Building {
    #[must_use]
    pub fn footprint(&self) -> Footprint {
        footprint(self.kind, self.at, self.yaw)
    }

    #[must_use]
    pub fn is_ready(&self) -> bool {
        !self.gone && self.built >= 1.0
    }

    /// The `index`th place to stand at around it, 1.3 m off its walls.
    #[must_use]
    pub fn spot(&self, index: u32) -> Vec2 {
        let half = self.kind.spec().half;
        let reach = Vec2::new(half.x + 1.3, half.z + 1.3);
        // Along the two long sides first, which face the open.
        let share = (index % 3) as f32 - 1.0;
        let local = match (index / 3) % 4 {
            0 => Vec2::new(share * half.x * 0.7, reach.y),
            1 => Vec2::new(share * half.x * 0.7, -reach.y),
            2 => Vec2::new(reach.x, share * half.z * 0.7),
            _ => Vec2::new(-reach.x, share * half.z * 0.7),
        };
        self.at + turned(local, self.yaw)
    }
}

#[must_use]
pub fn footprint(kind: BuildingKind, at: Vec2, yaw: f32) -> Footprint {
    let half = kind.spec().half;
    Footprint {
        at,
        half: Vec2::new(half.x, half.z),
        yaw,
    }
}

/// A camp, its store and who lives there.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Base {
    pub id: BaseId,
    pub tribe: TribeId,
    pub at: Vec2,
    pub camp: BuildingId,
    pub stock: Stock,
    /// What gatherers bring first, where the player asked for something.
    pub focus: Option<Resource>,
    /// The enemies who stand in it unopposed, and for how many seconds; see [`crate::conquest`].
    pub held: Option<(TribeId, f32)>,
    /// The share of its children nurses look after, 0 to 1.
    pub reared: f32,
    /// What miners can still dig out of the ground under it.
    pub seam: f32,
    /// It fell or was taken. What is taken goes on as another base.
    pub lost: bool,
}
