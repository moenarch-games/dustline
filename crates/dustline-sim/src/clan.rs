//! The peoples of the wasteland: what a tribe *is*. Each has a way of surviving, and its strength and
//! its price both follow from it.
//!
//! A [`Clan`]'s [`Ways`] are data the rules read, alike for the player and for a tribe led by a
//! [`crate::rival::Mind`]. How *well* a tribe is led is its [`crate::rival::Doctrine`] and has no
//! place here; how a leader makes the best of a clan is [`crate::rival::Bent`]. Another clan is
//! another entry of [`Clan::ALL`] with its ways, its bent and the few things only it has.

use serde::{Deserialize, Serialize};

use crate::body::Sex;
use crate::building::BuildingKind;
use crate::goods::Stock;
use crate::people::Profession;
use crate::vehicle::VehicleKind;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Clan {
    Lanternfolk,
    Rustmarch,
    Saltwalkers,
    Thornwell,
    Kestrels,
}

/// What is told about a clan, on the setup screen and of a neighbour somebody has seen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lore {
    /// The way they survive, in a line.
    pub idea: &'static str,
    /// Two lines each: what they are strong in, and what it costs them.
    pub strength: [&'static str; 2],
    pub price: [&'static str; 2],
    /// What only they have.
    pub only: &'static str,
    /// Their women, men and children.
    pub custom: &'static str,
    /// How they tend to fight, for whoever has to fight them.
    pub fights: &'static str,
}

/// The rules a clan lives by. A factor of 1 is what is usual.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ways {
    // How they begin.
    pub founders: usize,
    pub couples: usize,
    /// How far on the first children are.
    pub expected: &'static [f32],
    pub supplies: Stock,
    pub vehicles: &'static [VehicleKind],
    /// What stands beside the camp already.
    pub buildings: &'static [BuildingKind],
    /// Who among the founders has a profession already.
    pub skilled: &'static [Profession],

    // What they get and keep.
    /// Food a farmer grows.
    pub farming: f32,
    /// What somebody carries on foot.
    pub load: f32,
    /// How much a store holds.
    pub store: f32,
    /// Water somebody drinks in a day.
    pub thirst: f32,

    // What they build.
    /// How fast they build and mend.
    pub building: f32,
    /// How much a building of theirs withstands.
    pub walls: f32,
    /// The share of its scrap a building gives when they take it down themselves.
    pub salvage: f32,
    /// What a camp costs to found, and how near to the next it may stand; `None` never founds another.
    pub founding: Option<(Stock, f32)>,
    /// Scrap a vehicle costs, how fast it is made, and what it burns.
    pub vehicle_scrap: f32,
    pub vehicle_making: f32,
    pub thirst_of_engines: f32,

    // How they learn and work.
    /// How long a training takes, and the skill one leaves it with.
    pub schooling: f32,
    pub trained: f32,
    /// Who may become a soldier.
    pub bear_arms: &'static [Sex],
    pub pace: f32,

    // How they go on.
    /// Seconds a couple waits for a child on average.
    pub wait: f32,
    /// How long a childhood is.
    pub childhood: f32,
    /// How long a mother is spared after a birth.
    pub recovery: f32,
    /// How likely a birth goes wrong.
    pub birth_risk: f32,
    /// Whether they give birth on the way as safely as at home, and a march costs no child.
    pub born_on_the_road: bool,
    /// How much a death weighs on everybody.
    pub grief: f32,
    /// Seconds between wanderers who join them.
    pub wanderers: f32,

    // How they fight.
    /// How well they shoot, near their own camp and away from it.
    pub aim_at_home: f32,
    pub aim_abroad: f32,
    /// Metres a rifle of theirs reaches farther.
    pub reach: f32,
    pub sight: f32,
    /// Whether their scouts carry a rifle and use it.
    pub armed_scouts: bool,

    // What others who know them reckon with.
    /// How much harder their camp is to take than their soldiers alone would make it.
    pub stands_firm: f32,
    /// How much a raid on what they haul and gather hurts them.
    pub raid_hurts: f32,
}

const BOTH: &[Sex] = &Sex::ALL;

/// What is usual: nobody's ways, but where everybody's begin.
const USUAL: Ways = Ways {
    founders: 30,
    couples: 6,
    expected: &[0.2, 0.55],
    supplies: Stock::new(90.0, 90.0, 30.0, 130.0),
    vehicles: &[VehicleKind::Truck, VehicleKind::Buggy],
    buildings: &[],
    skilled: &[],
    farming: 1.0,
    load: 1.0,
    store: 1.0,
    building: 1.0,
    walls: 1.0,
    salvage: 0.5,
    founding: Some((Stock::new(30.0, 30.0, 0.0, 60.0), 80.0)),
    vehicle_scrap: 1.0,
    vehicle_making: 1.0,
    thirst_of_engines: 1.0,
    schooling: 1.0,
    trained: 0.25,
    bear_arms: BOTH,
    pace: 1.0,
    wait: 1.0,
    childhood: 1.0,
    recovery: 1.0,
    birth_risk: 1.0,
    born_on_the_road: false,
    grief: 1.0,
    thirst: 1.0,
    wanderers: 240.0,
    aim_at_home: 1.0,
    aim_abroad: 1.0,
    reach: 0.0,
    sight: 1.0,
    armed_scouts: false,
    stands_firm: 1.0,
    raid_hurts: 1.0,
};

const LANTERNFOLK: Ways = Ways {
    skilled: &[Profession::Medic],
    thirst: 0.85,
    wanderers: 150.0,
    grief: 1.4,
    raid_hurts: 1.3,
    ..USUAL
};

const RUSTMARCH: Ways = Ways {
    couples: 5,
    expected: &[0.3],
    supplies: Stock::new(85.0, 80.0, 45.0, 150.0),
    buildings: &[BuildingKind::Workshop],
    skilled: &[Profession::Mechanic, Profession::Driver],
    farming: 0.75,
    vehicle_scrap: 0.75,
    vehicle_making: 1.6,
    thirst_of_engines: 1.35,
    wait: 1.3,
    childhood: 0.9,
    recovery: 0.3,
    birth_risk: 1.6,
    raid_hurts: 1.5,
    ..USUAL
};

const SALTWALKERS: Ways = Ways {
    supplies: Stock::new(110.0, 90.0, 35.0, 110.0),
    vehicles: &[VehicleKind::Wain, VehicleKind::Truck],
    skilled: &[Profession::Driver, Profession::Driver],
    load: 1.15,
    store: 0.7,
    building: 1.9,
    walls: 0.75,
    salvage: 1.0,
    founding: Some((Stock::new(15.0, 15.0, 0.0, 15.0), 55.0)),
    pace: 1.12,
    born_on_the_road: true,
    stands_firm: 0.9,
    ..USUAL
};

const THORNWELL: Ways = Ways {
    couples: 9,
    expected: &[0.2, 0.4, 0.7],
    skilled: &[Profession::Farmer, Profession::Farmer],
    farming: 1.3,
    walls: 1.5,
    founding: None,
    bear_arms: &[Sex::Man],
    wait: 0.7,
    aim_at_home: 1.3,
    aim_abroad: 0.85,
    stands_firm: 1.1,
    ..USUAL
};

const KESTRELS: Ways = Ways {
    founders: 24,
    couples: 5,
    expected: &[0.4],
    skilled: &[Profession::Scout, Profession::Scout],
    building: 0.85,
    schooling: 1.8,
    trained: 0.35,
    wait: 1.5,
    childhood: 1.25,
    reach: 3.0,
    sight: 1.15,
    armed_scouts: true,
    stands_firm: 1.3,
    ..USUAL
};

impl Clan {
    pub const ALL: [Self; 5] = [
        Self::Lanternfolk,
        Self::Rustmarch,
        Self::Saltwalkers,
        Self::Thornwell,
        Self::Kestrels,
    ];

    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Lanternfolk => "Lanternfolk",
            Self::Rustmarch => "Rustmarch",
            Self::Saltwalkers => "Saltwalkers",
            Self::Thornwell => "Thornwell",
            Self::Kestrels => "Kestrels",
        }
    }

    #[must_use]
    pub fn ways(self) -> &'static Ways {
        crate::knob::ways(self)
    }

    pub(crate) fn turned_ways(self) -> Ways {
        let mut w = *self.plain_ways();
        let name = self.name().to_lowercase();
        macro_rules! turn { ($($f:ident),*) => { $( w.$f = crate::knob::knob(&format!("{name}.{}", stringify!($f)), w.$f); )* } }
        turn!(
            farming,
            load,
            store,
            thirst,
            building,
            walls,
            salvage,
            vehicle_scrap,
            vehicle_making,
            thirst_of_engines,
            schooling,
            trained,
            pace,
            wait,
            childhood,
            recovery,
            birth_risk,
            grief,
            wanderers,
            aim_at_home,
            aim_abroad,
            reach,
            sight,
            stands_firm,
            raid_hurts
        );
        w.founders = crate::knob::knob(&format!("{name}.founders"), w.founders as f32) as usize;
        w.couples = crate::knob::knob(&format!("{name}.couples"), w.couples as f32) as usize;
        w.supplies[crate::goods::Resource::Scrap] +=
            crate::knob::knob(&format!("{name}.scrap"), 0.0);
        w.supplies[crate::goods::Resource::Water] +=
            crate::knob::knob(&format!("{name}.water"), 0.0);
        w.supplies[crate::goods::Resource::Food] += crate::knob::knob(&format!("{name}.food"), 0.0);
        if crate::knob::on(&format!("{name}.unarmed_scouts")) {
            w.armed_scouts = false;
        }
        if crate::knob::on(&format!("{name}.unskilled")) {
            w.skilled = &[];
        }
        if crate::knob::on(&format!("{name}.two_soldiers")) {
            w.skilled = &[
                Profession::Scout,
                Profession::Scout,
                Profession::Soldier,
                Profession::Soldier,
            ];
        }
        if crate::knob::on(&format!("{name}.women_armed")) {
            w.bear_arms = BOTH;
        }
        if crate::knob::on(&format!("{name}.settles")) {
            w.founding = USUAL.founding;
        }
        w
    }

    pub(crate) const fn plain_ways(self) -> &'static Ways {
        match self {
            Self::Lanternfolk => &LANTERNFOLK,
            Self::Rustmarch => &RUSTMARCH,
            Self::Saltwalkers => &SALTWALKERS,
            Self::Thornwell => &THORNWELL,
            Self::Kestrels => &KESTRELS,
        }
    }

    /// The building nobody else can build.
    #[must_use]
    pub fn own_building(self) -> Option<BuildingKind> {
        BuildingKind::ALL
            .into_iter()
            .find(|kind| kind.owner() == Some(self))
    }

    /// The vehicle nobody else can make.
    #[must_use]
    pub fn own_vehicle(self) -> Option<VehicleKind> {
        VehicleKind::ALL
            .into_iter()
            .find(|kind| kind.owner() == Some(self))
    }

    #[must_use]
    pub const fn lore(self) -> Lore {
        match self {
            Self::Lanternfolk => Lore {
                idea: "They keep a lamp burning, and nobody is left out in the dark.",
                strength: [
                    "Children learn a trade from ten on and grow up skilled.",
                    "Wanderers join them more often, and they share water: each needs less.",
                ],
                price: [
                    "Every death weighs far more on all of them, and grief drives them away.",
                    "Nothing they have makes a soldier better than others.",
                ],
                only: "Lantern house: a school under a lamp that is seen from afar and heals grief",
                custom: "Women and men share every trade and every danger; the young are everybody's to teach.",
                fights: "Many hands and quick to replace the fallen, but losses break their heart: bleed them.",
            },
            Self::Rustmarch => Lore {
                idea: "What can be mended will outlive what is born. They trust in engines.",
                strength: [
                    "Vehicles cost a quarter less and are made much faster.",
                    "Nobody else puts armour on wheels.",
                ],
                price: [
                    "Their engines burn a third more fuel, and nobody can make fuel.",
                    "Poor farmers with few children, born at a higher risk.",
                ],
                only: "Ram: an armoured rig whose gun breaks walls",
                custom: "Who works belongs. A mother is back at her work within days, and the young grow up early.",
                fights: "They come on wheels and break walls. Take their fuel and their trucks, and they stand still.",
            },
            Self::Saltwalkers => Lore {
                idea: "What they cannot carry they do not own. The whole tribe is a convoy.",
                strength: [
                    "A new camp costs next to nothing and may stand close to the last.",
                    "They walk faster, build twice as fast and get all scrap back.",
                ],
                price: [
                    "Walls of sailcloth: their buildings fall much sooner.",
                    "Small stores: they cannot hoard for bad days.",
                ],
                only: "Salt wain: a great wagon whose sails draw water from the air as it goes",
                custom: "Families travel together. Children are born on the road as safely as at home.",
                fights: "Hard to starve and never where they were, but their camps are cloth: strike them at home.",
            },
            Self::Thornwell => Lore {
                idea: "One well, dug deep and never left. Everything grows around it.",
                strength: [
                    "Water from the ground, rich greenhouses and large families.",
                    "Thick walls, and they shoot better beside their own camp.",
                ],
                price: [
                    "They never found a second camp, and shoot worse far from home.",
                    "Women do not bear arms: only half of them can fight.",
                ],
                only: "Deep well: draws water from the ground, whatever the air holds",
                custom: "The well passes from mother to daughter: women hold it and decide, men stand guard.",
                fights: "They outgrow and outlast you behind thick walls. Meet them on the road, not at home.",
            },
            Self::Kestrels => Lore {
                idea: "Few, and none of them wasted. They see you long before you see them.",
                strength: [
                    "They see and shoot farther, and leave training better than others.",
                    "Their scouts carry rifles.",
                ],
                price: [
                    "They begin with 24 instead of 30 and have few children.",
                    "Training takes almost twice as long, and so does growing up.",
                ],
                only: "Eyrie: a tall lookout from which two shoot farther than anybody",
                custom: "Daughters and sons alike are raised long and by both parents, for there is no second chance.",
                fights: "Deadly from afar and few. Come close, come many: they cannot replace whom they lose.",
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_clan_has_something_of_its_own() {
        for clan in Clan::ALL {
            let building = clan.own_building().map(|kind| kind.spec().name);
            let own = building.or(clan.own_vehicle().map(|kind| kind.build().name));
            let own = own.unwrap_or_else(|| panic!("{clan:?} has nothing"));
            assert!(clan.lore().only.starts_with(own), "{clan:?}: {own}");
            for other in Clan::ALL.into_iter().filter(|other| *other != clan) {
                assert_ne!(clan.ways(), other.ways());
            }
        }
    }

    /// No clan is closed to women or men; where one keeps them from arms, it says so.
    #[test]
    fn who_does_not_bear_arms_is_told() {
        for clan in Clan::ALL {
            let all = clan.ways().bear_arms.len() == Sex::ALL.len();
            let told = clan.lore().price.iter().any(|line| line.contains("arms"));
            assert_eq!(all, !told, "{clan:?}");
            assert!(!clan.ways().bear_arms.is_empty());
        }
    }
}
