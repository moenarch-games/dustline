//! What a tribe builds, and the bases it belongs to.

use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};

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
    pub const ALL: [Self; 9] = [
        Self::Camp,
        Self::Shelter,
        Self::Greenhouse,
        Self::Condenser,
        Self::Workshop,
        Self::Storehouse,
        Self::Barracks,
        Self::Infirmary,
        Self::GuardPost,
    ];

    /// What can be built beside a camp.
    pub const BUILDABLE: [Self; 8] = [
        Self::Shelter,
        Self::Greenhouse,
        Self::Condenser,
        Self::Workshop,
        Self::Storehouse,
        Self::Barracks,
        Self::Infirmary,
        Self::GuardPost,
    ];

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
        }
    }
}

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
    pub lost: bool,
}
