//! The people of the tribes: who they are, what they need, what they can do and what troubles them.

use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};
use std::fmt;

use crate::body::{Attribute, Attributes, Gift, Sex};
use crate::command::Order;
use crate::family::Carrying;
use crate::goods::Resource;
use crate::hash::Chance;
use crate::ids::{BaseId, BuildingId, DepositId, PersonId, TribeId, VehicleId};
use crate::world::TICK;

/// What somebody of usual strength carries on foot.
pub const LOAD: f32 = 7.0;
/// How many times as much a scavenger does.
pub const SCAVENGED: f32 = 3.0;

/// Seconds of a day, by which needs are counted.
pub const DAY: f32 = 170.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Profession {
    /// No profession: gathers, carries and lends a hand.
    Hand,
    // Who brings something in.
    Farmer,
    Miner,
    Scavenger,
    Driver,
    // Who makes it easier.
    Mechanic,
    Scout,
    // Who bears arms.
    Soldier,
    Marksman,
    // Who looks after the others.
    Medic,
    Nurse,
}

impl Profession {
    pub const ALL: [Self; 11] = [
        Self::Hand,
        Self::Farmer,
        Self::Miner,
        Self::Scavenger,
        Self::Driver,
        Self::Mechanic,
        Self::Scout,
        Self::Soldier,
        Self::Marksman,
        Self::Medic,
        Self::Nurse,
    ];

    /// What people can be trained for.
    pub const TRADES: [Self; 10] = [
        Self::Farmer,
        Self::Miner,
        Self::Scavenger,
        Self::Driver,
        Self::Mechanic,
        Self::Scout,
        Self::Soldier,
        Self::Marksman,
        Self::Medic,
        Self::Nurse,
    ];

    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Hand => "Hand",
            Self::Farmer => "Farmer",
            Self::Miner => "Miner",
            Self::Scavenger => "Scavenger",
            Self::Driver => "Driver",
            Self::Mechanic => "Mechanic",
            Self::Scout => "Scout",
            Self::Soldier => "Soldier",
            Self::Marksman => "Marksman",
            Self::Medic => "Medic",
            Self::Nurse => "Nurse",
        }
    }

    /// Several of them.
    #[must_use]
    pub const fn plural(self) -> &'static str {
        match self {
            Self::Hand => "hands",
            Self::Farmer => "farmers",
            Self::Miner => "miners",
            Self::Scavenger => "scavengers",
            Self::Driver => "drivers",
            Self::Mechanic => "mechanics",
            Self::Scout => "scouts",
            Self::Soldier => "soldiers",
            Self::Marksman => "marksmen",
            Self::Medic => "medics",
            Self::Nurse => "nurses",
        }
    }

    #[must_use]
    pub const fn purpose(self) -> &'static str {
        match self {
            Self::Hand => "Gathers water, fuel and scrap on foot and helps to build",
            Self::Farmer => "Grows food in a greenhouse; one feeds about six people",
            Self::Miner => {
                "Digs water, scrap or fuel out of the ground in a mine, whatever is shortest"
            }
            Self::Scavenger => {
                "Takes dead machines and wrecks apart for scrap, which nobody else can; carries three times as much, and goes twice as far"
            }
            Self::Driver => "Drives vehicles; without drivers nothing moves",
            Self::Mechanic => {
                "Builds fast, makes vehicles and mends them, and makes plates: a good one from less scrap"
            }
            Self::Scout => "Explores by themselves; sees far, is hard to see, counts exactly",
            Self::Soldier => "Fights on the move and at every distance, and alone can take a camp",
            Self::Marksman => {
                "Shoots far and through plates, but slowly, badly on the move and badly up close"
            }
            Self::Medic => {
                "Saves the badly wounded, also of an enemy who fled, and puts fighters back on their feet; heals the sick in an infirmary"
            }
            Self::Nurse => {
                "Makes births safer and frees mothers sooner; children in a nursery grow up almost twice as fast and take after the better parent"
            }
        }
    }

    /// Whether they fight for a living.
    #[must_use]
    pub const fn is_armed(self) -> bool {
        matches!(self, Self::Soldier | Self::Marksman)
    }

    /// Seconds a first training takes, and the scrap for the gear.
    const fn schooling(self) -> (f32, f32) {
        match self {
            Self::Hand => (0.0, 0.0),
            Self::Farmer | Self::Miner | Self::Scavenger => (24.0, 0.0),
            Self::Driver => (28.0, 0.0),
            Self::Scout | Self::Nurse => (30.0, 0.0),
            Self::Mechanic => (36.0, 0.0),
            Self::Soldier => (36.0, 10.0),
            Self::Marksman => (44.0, 25.0),
            Self::Medic => (44.0, 0.0),
        }
    }
}

/// How many times longer a second profession takes than a first.
pub const RETRAINING: f32 = 4.0;
/// Scrap a second profession costs beside its gear.
pub const RETRAINING_SCRAP: f32 = 10.0;
/// The skill of somebody who learned a trade while growing up.
pub const TAUGHT_YOUNG: f32 = 0.5;

/// What a training costs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Terms {
    pub seconds: f32,
    pub scrap: f32,
    /// Skill in the present profession that is gone for good.
    pub lost_skill: f32,
}

/// What it usually costs to make somebody of `from` with `skill` a `to`; a clan may take longer, see
/// [`crate::World::terms`].
#[must_use]
pub fn terms(from: Profession, skill: f32, to: Profession) -> Terms {
    let (seconds, scrap) = to.schooling();
    if from == Profession::Hand {
        return Terms {
            seconds,
            scrap,
            lost_skill: 0.0,
        };
    }
    Terms {
        seconds: seconds * RETRAINING,
        scrap: scrap + RETRAINING_SCRAP,
        lost_skill: skill,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Cause {
    Hunger,
    Thirst,
    Sickness,
    Wounds,
    /// A child in a building that fell.
    Ruins,
}

/// Whether somebody is still with their tribe.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Fate {
    Here,
    Dead(Cause),
    /// Gave up on the tribe and walked away.
    Left,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Place {
    Outside,
    Inside(BuildingId),
    Aboard(VehicleId),
}

/// Why somebody has nothing to do, or not what they learned.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Lack {
    NoGreenhouse,
    NoWater,
    /// Food lasts longer than water does.
    EnoughFood,
    NoMine,
    NoNursery,
    NoVehicle,
    NoErrand,
    NothingToBuild,
    NobodyHurt,
    NothingToGather,
    StoreFull,
    NoWay,
    Homeless,
    /// Heavy work is too much so shortly before or after a birth.
    Spared,
    /// Their work is out on the land, and they might run.
    Kept,
}

impl fmt::Display for Lack {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NoGreenhouse => "no free place in a greenhouse",
            Self::NoMine => "no free place in a mine that is not dug out",
            Self::NoNursery => "no free place in a nursery",
            Self::NoWater => "no water for the greenhouse",
            Self::EnoughFood => "enough food, the water is for drinking",
            Self::NoVehicle => "no vehicle to drive",
            Self::NoErrand => "no vehicle has orders",
            Self::NothingToBuild => "nothing to build or mend",
            Self::NobodyHurt => "nobody to treat",
            Self::NothingToGather => "nothing left to gather within reach on foot",
            Self::StoreFull => "the store is full",
            Self::NoWay => "cannot get there",
            Self::Homeless => "the base is lost",
            Self::Spared => "no heavy work around a birth",
            Self::Kept => "kept in, or they might run",
        })
    }
}

/// What somebody is doing.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Task {
    Idle,
    /// To the camp's kitchen to eat and drink.
    Supper,
    /// To a bed, or to a blanket beside the camp.
    Rest {
        bed: Option<BuildingId>,
    },
    Gather {
        deposit: DepositId,
        done: f32,
    },
    Deliver,
    Work {
        building: BuildingId,
        spot: u32,
    },
    Build {
        building: BuildingId,
    },
    Learn {
        building: BuildingId,
    },
    Board {
        vehicle: VehicleId,
    },
    Ride,
    Treat {
        patient: PersonId,
        done: f32,
    },
    /// On watch around the camp.
    Guard,
    /// Following the player's order.
    March,
    Fight,
    Flee,
    /// Children and expecting women, indoors while there is danger; infants always.
    Hide {
        haven: BuildingId,
    },
    /// A scout on their way to look at `to`: land nobody saw, or a place not seen for long.
    Scout {
        to: Vec2,
        unknown: bool,
    },
    Leave,
}

/// A way being walked.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Way {
    pub goal: Vec2,
    pub corners: Vec<Vec2>,
    pub next: usize,
    /// Seconds without getting anywhere.
    pub stuck: f32,
    pub lost: bool,
}

impl Way {
    pub fn clear(&mut self) {
        self.corners.clear();
        self.next = 0;
        self.stuck = 0.0;
        self.lost = false;
    }
}

/// What troubles somebody; [`Person::grievances`] says how much.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Grievance {
    Hungry,
    Thirsty,
    Tired,
    NoBed,
    Hurt,
    Sick,
    Mourning,
    /// Lost a partner, a parent or a child.
    Bereaved,
    Retrained,
}

impl fmt::Display for Grievance {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Hungry => "hungry",
            Self::Thirsty => "thirsty",
            Self::Tired => "exhausted",
            Self::NoBed => "no bed",
            Self::Hurt => "wounded",
            Self::Sick => "sick",
            Self::Mourning => "mourns the dead",
            Self::Bereaved => "lost somebody close",
            Self::Retrained => "misses the old trade",
        })
    }
}

/// Learning a profession.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Training {
    pub to: Profession,
    /// Begun as a child: they are what they learned on the day they are grown.
    pub young: bool,
    pub seconds: f32,
    pub left: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Person {
    pub id: PersonId,
    pub tribe: TribeId,
    pub base: BaseId,
    pub name: String,
    pub sex: Sex,
    /// The age of a child; it stays at [`crate::family::GROWN`] for the grown.
    pub years: f32,
    /// The tribe they were born into, or came to on their own.
    pub origin: TribeId,
    /// Until they settled among those who took them: how likely they run within a day of open
    /// work, see [`crate::custody`].
    pub uprooted: f32,
    /// How fast that fades, 1 as usual; see [`crate::World::ease`].
    pub ease: f32,
    /// Kept to work in the camp, from where nobody runs.
    pub kept: bool,
    /// The mother and the father, of those born in the tribe.
    pub parents: Option<[PersonId; 2]>,
    /// Which of the two each attribute is from.
    pub gifts: Option<[Gift; Attribute::ALL.len()]>,
    /// The years of childhood spent in a nurse's care.
    pub nursed: f32,
    pub partner: Option<PersonId>,
    /// The child she expects.
    pub carrying: Option<Carrying>,
    /// Seconds she is spared after a birth.
    pub recovery: f32,
    /// How much the loss of somebody close still hurts.
    pub loss: f32,
    pub attributes: Attributes,
    pub profession: Profession,
    /// Skill in the profession, 0 to 1.
    pub skill: f32,
    /// Whether they wear plates; see [`crate::Command::Plate`].
    pub plated: bool,
    pub training: Option<Training>,
    /// Needs grow from 0; at 1 they do harm.
    pub hunger: f32,
    pub thirst: f32,
    pub fatigue: f32,
    /// 100 is whole.
    pub health: f32,
    pub morale: f32,
    pub sick: bool,
    /// Whether they slept in a bed last.
    pub bedded: bool,
    /// How much the change of profession still hurts.
    pub regret: f32,
    /// Seconds spent close to leaving.
    pub despair: f32,
    pub fate: Fate,
    /// Lies on the ground and bleeds for so many more seconds.
    pub down: Option<f32>,
    /// Where the feet are.
    pub at: Vec3,
    /// Metres a second over the ground.
    pub velocity: Vec2,
    pub facing: f32,
    pub place: Place,
    pub task: Task,
    /// Why not what they learned, or nothing at all.
    pub lack: Option<Lack>,
    pub order: Option<Order>,
    pub squad: Option<u8>,
    pub load: Option<(Resource, f32)>,
    /// Days of food and water for the road, up to [`Person::pack`].
    pub rations: f32,
    pub way: Way,
    /// Whom they shoot at.
    pub aim: Option<crate::ids::Target>,
    /// Seconds until the next shot.
    pub reload: f32,
    /// Seconds until a vehicle can hit them again.
    pub shaken: f32,
}

impl Person {
    #[must_use]
    pub fn is_here(&self) -> bool {
        self.fate == Fate::Here
    }

    /// Alive, with the tribe and on their feet.
    #[must_use]
    pub fn is_up(&self) -> bool {
        self.is_here() && self.down.is_none()
    }

    #[must_use]
    pub fn is_outside(&self) -> bool {
        self.place == Place::Outside
    }

    /// The place on the map.
    #[must_use]
    pub fn spot(&self) -> Vec2 {
        Vec2::new(self.at.x, self.at.z)
    }

    /// Whether they bear arms: soldiers and marksmen.
    #[must_use]
    pub fn is_soldier(&self) -> bool {
        self.profession.is_armed() && self.training.is_none() && !self.is_spared()
    }

    #[must_use]
    pub fn is_wounded(&self) -> bool {
        self.health < WOUNDED
    }

    /// Whether their work takes them away from the camp's kitchen.
    #[must_use]
    pub fn takes_rations(&self) -> bool {
        matches!(
            self.profession,
            Profession::Soldier
                | Profession::Marksman
                | Profession::Driver
                | Profession::Medic
                | Profession::Scout
        )
    }

    /// For how many days they take food and water along.
    #[must_use]
    pub fn pack(&self) -> f32 {
        if self.profession == Profession::Scout {
            2.0
        } else {
            1.0
        }
    }

    /// Whether they look around as a scout does.
    #[must_use]
    pub fn is_scout(&self) -> bool {
        self.profession == Profession::Scout && self.training.is_none()
    }

    /// Whether a nurse looked after them for a good part of their childhood.
    #[must_use]
    pub fn is_nursed(&self) -> bool {
        self.nursed > 0.25 * crate::family::GROWN
    }

    /// Whether they are asleep.
    #[must_use]
    pub fn is_resting(&self) -> bool {
        matches!(self.task, Task::Rest { .. }) && self.velocity == Vec2::ZERO
    }

    /// How well they do anything, from their body and their morale; 1 is a fit and content person.
    #[must_use]
    pub fn vigour(&self) -> f32 {
        let over = |need: f32| (1.0 - (need - 0.8).clamp(0.0, 0.6)).min(1.0);
        let body = over(self.hunger) * over(self.thirst) * over(self.fatigue);
        let hurt = if self.is_wounded() { 0.6 } else { 1.0 };
        let sick = if self.sick { 0.6 } else { 1.0 };
        body * hurt * sick * (0.55 + 0.6 * self.morale).min(1.0)
    }

    /// How fast they work at what their profession taught them.
    #[must_use]
    pub fn craft(&self) -> f32 {
        self.vigour() * self.mastery()
    }

    /// How good they are at their trade, rested and fed: what they learnt, and what they were born with.
    #[must_use]
    pub fn mastery(&self) -> f32 {
        (0.8 + 0.8 * self.skill) * self.attributes.gift(self.profession)
    }

    /// How much they carry on foot.
    #[must_use]
    pub fn load_limit(&self) -> f32 {
        let share = match () {
            () if !self.is_grown() => 0.4,
            () if self.is_spared() => 0.5,
            () => 1.0,
        };
        let able = match self.profession {
            Profession::Scavenger => SCAVENGED * self.attributes.gift(Profession::Scavenger),
            _ => self.attributes[Attribute::Strength],
        };
        LOAD * able * share
    }

    /// What a blow or a shot takes off them is divided by it.
    #[must_use]
    pub fn toughness(&self) -> f32 {
        self.attributes[Attribute::Toughness]
    }

    /// How fast they get hungry; the strong eat more and children less.
    #[must_use]
    pub fn appetite(&self) -> f32 {
        self.attributes.share(Attribute::Strength, 0.4) * self.growth()
    }

    /// What troubles them, the worst first, as what it takes off their morale. `grief` is their
    /// tribe's.
    #[must_use]
    pub fn grievances(&self, grief: f32) -> Vec<(Grievance, f32)> {
        let over = |need: f32, from: f32, weight: f32| {
            let starving = if need >= 1.0 { 0.2 } else { 0.0 };
            ((need - from) / (1.1 - from)).clamp(0.0, 1.0) * weight + starving
        };
        let mut all = vec![
            (Grievance::Hungry, over(self.hunger, 0.7, 0.35)),
            (Grievance::Thirsty, over(self.thirst, 0.7, 0.35)),
            (Grievance::Tired, over(self.fatigue, 0.9, 0.12).min(0.12)),
            (Grievance::NoBed, if self.bedded { 0.0 } else { 0.1 }),
            (Grievance::Hurt, if self.is_wounded() { 0.12 } else { 0.0 }),
            (Grievance::Sick, if self.sick { 0.12 } else { 0.0 }),
            (Grievance::Mourning, grief),
            (Grievance::Bereaved, self.loss),
            (Grievance::Retrained, self.regret),
        ];
        all.retain(|(_, weight)| *weight > 0.01);
        all.sort_by(|a, b| b.1.total_cmp(&a.1));
        all
    }

    /// One tick of getting used to who took them in.
    pub fn settle(&mut self) {
        if self.uprooted > 0.0 {
            self.uprooted = (self.uprooted - self.ease * SETTLING * TICK / DAY).max(0.0);
            self.kept &= self.uprooted > 0.0;
        }
    }

    /// How likely they are to run on a whole day of open work, as they feel now.
    #[must_use]
    pub fn flight_risk(&self) -> f32 {
        1.0 - libm::expf(-self.uprooted)
    }

    /// Seconds until they no longer think of running away, if they go on living and working as they do.
    #[must_use]
    pub fn settles_in(&self) -> f32 {
        self.uprooted / (self.ease * SETTLING) * DAY
    }

    /// The morale their life leads to.
    #[must_use]
    pub fn outlook(&self, grief: f32) -> f32 {
        let troubles: f32 = self.grievances(grief).iter().map(|(_, w)| w).sum();
        (CONTENT - troubles).clamp(0.0, 1.0)
    }
}

/// How much of [`Person::uprooted`] is gone after a day.
pub const SETTLING: f32 = 0.2;
/// The morale of somebody who lacks nothing.
pub const CONTENT: f32 = 0.85;
/// Below this health somebody is wounded: slow, and in need of a bed or a medic.
pub const WOUNDED: f32 = 45.0;
/// Below this morale people think of leaving.
pub const DESPAIR: f32 = 0.25;
/// Seconds of despair after which they go.
pub const PATIENCE: f32 = 0.55 * DAY;

/// A name of this world.
pub fn name(sex: Sex, chance: &mut Chance) -> String {
    const WOMEN: [&str; 24] = [
        "Ada", "Bri", "Cleo", "Dara", "Eda", "Fay", "Greta", "Hana", "Ilse", "June", "Kes", "Lia",
        "Mab", "Nell", "Oda", "Pia", "Runa", "Sabe", "Tess", "Una", "Vera", "Wren", "Yara", "Zoe",
    ];
    const MEN: [&str; 24] = [
        "Ash", "Bram", "Cal", "Dov", "Enno", "Finn", "Gar", "Hugo", "Ivo", "Jon", "Karl", "Leo",
        "Milo", "Nils", "Osk", "Piet", "Rolf", "Sam", "Tam", "Udo", "Vik", "Wim", "Yan", "Zev",
    ];
    const LAST: [&str; 24] = [
        "Alder", "Brack", "Cinder", "Dray", "Ember", "Flint", "Gravel", "Hollow", "Iron", "Kettle",
        "Lark", "Marrow", "Nettle", "Ochre", "Pike", "Quill", "Rusk", "Salt", "Thorn", "Umber",
        "Vane", "Wick", "Yarrow", "Zinc",
    ];
    let first = match sex {
        Sex::Woman => WOMEN,
        Sex::Man => MEN,
    };
    let first = first[chance.below(first.len())];
    let last = LAST[chance.below(LAST.len())];
    format!("{first} {last}")
}
