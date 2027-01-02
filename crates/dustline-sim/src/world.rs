//! The state of a match and how a tick changes it.
//!
//! [`World::apply`] is the only way to act on it from outside and [`World::tick`] the only way time
//! passes. What people decide and do is in [`crate::work`], vehicles' errands in [`crate::drive`],
//! fighting in [`crate::combat`].

use glam::{Vec2, Vec3};

use serde::{Deserialize, Serialize};

use crate::body::{Attribute, Attributes, Sex};
use crate::building::{Base, Building, BuildingKind, SEAM};
use crate::clan::{Clan, Ways};
use crate::combat::{GEAR, HOMELAND, PLATES};
use crate::command::{Command, Order, Refusal, Source};
use crate::family::{Carrying, GROWN};
use crate::goods::{Resource, Stock};
use crate::hash::{Chance, Hasher};
use crate::ids::{BaseId, BuildingId, DepositId, PersonId, Target, TribeId, Unit, VehicleId};
use crate::land::{Land, Scenery, SiteKind, bearing, heading, turned};
use crate::nav::{Mover, Nav};
use crate::people::{
    self, CONTENT, Cause, DAY, DESPAIR, Fate, Person, Place, Profession, TAUGHT_YOUNG, Task, Terms,
    Training, Way,
};
use crate::physics::{PERSON_RADIUS, Physics, VEHICLE_RADIUS};
use crate::rival::Mind;
use crate::setup::Setup;
use crate::sight::{Knowledge, Known, Vistas};
use crate::vehicle::{Founding, Leg, METRES_PER_FUEL, TANK, Vehicle, VehicleKind};

/// Ticks in a second, and the seconds of one.
pub const TICKS_PER_SECOND: u32 = 20;
pub const TICK: f32 = 1.0 / TICKS_PER_SECOND as f32;

/// Ways on foot searched for in one tick.
const SEARCHES: u32 = 16;
/// Beyond this many a tribe takes nobody in and has no more children.
pub const CROWD: usize = 150;
/// How far from its camp a base's buildings stand.
pub const BASE_REACH: f32 = 55.0;
/// How far people carry goods to a camp on foot.
pub const CARRY_REACH: f32 = 80.0;
/// How far from a camp scavengers go.
pub const FORAY: f32 = 2.0 * CARRY_REACH;
/// Scrap in a dead machine.
pub const HULL: f32 = 100.0;
/// How near the next of the fallen lies for the same heap.
const HEAP: f32 = 9.0;
/// Food grown for each unit of water.
pub const FOOD_PER_WATER: f32 = 2.5;
/// Food a farmer without skill grows in a second.
pub const FARMING: f32 = 0.075;
/// Water a condenser draws in a day while the air is still moist.
pub const CONDENSING: f32 = 15.0;
/// The water in the air over the land for each tribe that starts there. Condensers take it, and
/// nothing gives it back; below half of it they draw less.
pub const MOISTURE: f32 = 900.0;
/// Water a deep well draws in a day, and what the ground under a tribe holds in all.
pub const WELL: f32 = 45.0;
pub const GROUNDWATER: f32 = 1000.0;
/// Water the sails of a wain draw in a day while the air is still moist.
pub const DEW: f32 = 9.0;
/// How much sooner grief heals under a lamp.
const COMFORT: f32 = 2.5;

const HUNGER: f32 = 1.0 / DAY;
/// Metres from the nearest camp from which a vehicle without orders drives home.
const OUT: f32 = 60.0;
/// How near to a vehicle with food or water its people are fed from it.
const LADLE: f32 = 26.0;
pub(crate) const THIRST: f32 = 1.2 / DAY;
const FATIGUE: f32 = 1.0 / (0.9 * DAY);

/// Something to gather until it is used up.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Deposit {
    pub id: DepositId,
    pub good: Resource,
    pub at: Vec2,
    pub amount: f32,
    pub full: f32,
    /// The number of its site in [`World::sites`]; `None` for a dead machine and what a wreck left.
    pub site: Option<u32>,
}

impl Deposit {
    /// Whether it is a machine, which only scavengers know how to take apart.
    #[must_use]
    pub fn is_wreck(&self) -> bool {
        self.site.is_none() && self.good == Resource::Scrap
    }
}

/// A place with deposits.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Site {
    pub at: Vec2,
    pub kind: SiteKind,
}

impl Site {
    /// Whether it lies between the tribes and not beside a first camp.
    #[must_use]
    pub fn is_contested(&self) -> bool {
        self.kind != SiteKind::Home
    }
}

/// How a tribe stands, as far as another knows.
#[derive(Clone, Debug, PartialEq)]
pub struct Standing {
    pub tribe: TribeId,
    /// Which people it is, once somebody saw anything of theirs.
    pub clan: Option<Clan>,
    pub defeat: Option<Defeat>,
    /// `None` while nobody has seen its camp.
    pub count: Option<Count>,
    /// The camps that are known.
    pub bases: usize,
    /// The numbers of the sites it holds.
    pub sites: Vec<u32>,
}

/// How many there are of a tribe.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Count {
    pub people: usize,
    pub soldiers: usize,
    pub vehicles: usize,
    /// Counted by a scout; otherwise there are at least so many.
    pub exact: bool,
    /// Seconds since then.
    pub age: f32,
}

/// How a tribe was beaten.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Defeat {
    /// No camp and nobody left who fights.
    Destroyed,
    /// The same, but the last camp still stands and is another tribe's now.
    Conquered,
    /// Nobody left at all, or children alone.
    Deserted,
    /// No other generation could follow: the last of them gave up.
    Childless,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Tribe {
    pub id: TribeId,
    /// Which people it is.
    pub clan: Clan,
    /// Who leads it, if the simulation does.
    pub mind: Option<Mind>,
    /// What its dead take off everybody's morale; time heals it.
    pub grief: f32,
    pub defeat: Option<Defeat>,
    pub dead: u32,
    pub left: u32,
    pub kills: u32,
    /// Who hurt it last.
    pub struck_by: Option<TribeId>,
    /// Seconds until the next wanderer joins.
    pub newcomer: f32,
    /// Whether the leader wants children to come.
    pub welcomes_children: bool,
    /// Whether its people spare who does not fight; see [`crate::conquest`].
    pub quarter: bool,
    /// Seconds until people dare to have children again.
    pub fear: f32,
    /// Seconds without a future; see [`crate::family::Census::has_future`].
    pub fading: f32,
    pub born: u32,
    /// People of beaten tribes who were taken in.
    pub taken_in: u32,
    /// Whom it had taken in and who ran away.
    pub ran: u32,
    /// Its own people medics saved, and those who bled to death for want of one.
    pub saved: u32,
    pub bled: u32,
    /// The water still in the ground, for a deep well.
    pub groundwater: f32,
}

/// What happened in a tick, for whoever shows it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Shot {
        /// Accepted gunfire identifies its source. A close blow has no firearm response.
        shooter: Option<Unit>,
        from: Vec3,
        to: Vec3,
        hit: bool,
        heavy: bool,
        by: TribeId,
        against: TribeId,
    },
    Down(PersonId),
    Died(PersonId),
    /// A medic kept one of their own people from bleeding to death.
    Saved {
        person: PersonId,
        by: PersonId,
    },
    Left(PersonId),
    Joined(PersonId),
    /// A child was born.
    Born(PersonId),
    /// The birth went wrong and the mother bleeds.
    HardBirth(PersonId),
    /// The mother of a child that did not live.
    Stillborn(PersonId),
    Miscarried(PersonId),
    /// A child grew up.
    Grown(PersonId),
    TakenIn {
        person: PersonId,
        by: TribeId,
    },
    /// Somebody taken in ran away from `from`.
    Ran {
        person: PersonId,
        from: TribeId,
    },
    /// Somebody or a vehicle was caught out on the land; see [`crate::capture`].
    Caught {
        target: Target,
        of: TribeId,
        by: TribeId,
    },
    Trained(PersonId),
    /// A camp gave itself up and is `base` now, with so many people who came with it.
    Yielded {
        base: BaseId,
        of: TribeId,
        people: u32,
    },
    /// The camp `base` was burnt down by those who had it.
    Burnt(BaseId),
    Placed(BuildingId),
    Finished(BuildingId),
    Made(VehicleId),
    Destroyed(Target),
    Dry(DepositId),
    /// Condensers draw less from now on, everywhere.
    DryAir,
    Founded(BaseId),
    Delivered(VehicleId),
    RouteEnded(VehicleId),
    Defeated {
        tribe: TribeId,
        /// Who struck it last.
        by: Option<TribeId>,
    },
}

pub struct World {
    pub setup: Setup,
    pub tick: u64,
    pub land: Land,
    pub tribes: Vec<Tribe>,
    pub people: Vec<Person>,
    pub vehicles: Vec<Vehicle>,
    pub buildings: Vec<Building>,
    pub bases: Vec<Base>,
    pub deposits: Vec<Deposit>,
    pub sites: Vec<Site>,
    /// The water still in the air, for all tribes together.
    pub moisture: f32,
    pub winner: Option<TribeId>,
    /// What each tribe knows; see [`crate::sight`].
    pub(crate) known: Vec<Knowledge>,
    pub(crate) vistas: Vistas,
    pub(crate) nav: Nav,
    /// How many ways may still be searched for on foot in this tick.
    pub(crate) searches: u32,
    pub(crate) physics: Physics,
    pub(crate) chance: Chance,
    pub(crate) events: Vec<Event>,
}

/// Takes `index`es out of the way of the borrow checker: calls `f` for all people or vehicles.
macro_rules! each {
    ($world:ident . $what:ident, $f:expr) => {
        for i in 0..$world.$what.len() {
            $f($world, i);
        }
    };
}

impl World {
    /// The match of `setup`: the first tribe is the player's, each other is led by a [`Mind`].
    #[must_use]
    pub fn new(setup: &Setup) -> Self {
        let setup = setup.clone().fitted();
        let land = Land::generate(setup.seed, setup.land, setup.tribes());
        Self::on(setup, land)
    }

    /// The same on another land.
    #[must_use]
    pub fn on(setup: Setup, land: Land) -> Self {
        let mut world = Self {
            tick: 0,
            tribes: Vec::new(),
            people: Vec::new(),
            vehicles: Vec::new(),
            buildings: Vec::new(),
            bases: Vec::new(),
            deposits: Vec::new(),
            sites: Vec::new(),
            moisture: MOISTURE * setup.tribes() as f32,
            winner: None,
            known: Vec::new(),
            vistas: Vistas::new(&land),
            nav: Nav::new(&land),
            searches: SEARCHES,
            physics: Physics::new(&land),
            chance: Chance::new(setup.seed, 2),
            events: Vec::new(),
            land,
            setup,
        };
        let places = world.land.places.clone();
        let clans = world.setup.clans();
        for ((start, site), clan) in places.starts.iter().zip(clans) {
            world.add_tribe(clan, *start);
            world.add_site(*site, SiteKind::Home);
        }
        for (at, kind) in &places.contested {
            world.add_site(*at, *kind);
        }
        world.add_hulls();
        for (i, rival) in world.setup.rivals.clone().into_iter().enumerate() {
            world.tribes[i + 1].mind = Some(Mind::rival(rival.skill));
        }
        for _ in &world.tribes {
            world.known.push(Knowledge::at_first(&world));
        }
        for base in 0..world.bases.len() {
            world.raise_first(BaseId(base as u32));
        }
        if world.setup.outposts {
            world.raise_outposts();
        }
        for t in 0..world.tribes.len() {
            // Each knows its outpost too.
            world.known[t] = Knowledge::at_first(&world);
            world.look_around(TribeId(t as u32));
        }
        world.events.clear();
        world
    }

    fn add_tribe(&mut self, clan: Clan, at: Vec2) {
        let ways = clan.ways();
        let id = TribeId(self.tribes.len() as u32);
        self.tribes.push(Tribe {
            id,
            clan,
            mind: None,
            grief: 0.0,
            defeat: None,
            dead: 0,
            left: 0,
            kills: 0,
            struck_by: None,
            newcomer: ways.wanderers,
            welcomes_children: true,
            quarter: true,
            fear: 0.0,
            fading: 0.0,
            born: 0,
            taken_in: 0,
            ran: 0,
            saved: 0,
            bled: 0,
            groundwater: crate::knob::knob("ground", GROUNDWATER),
        });
        let base = self.add_base(id, at, ways.supplies);
        let first = self.people.len();
        for i in 0..ways.founders {
            let around = heading(i as f32 * 2.4) * (8.0 + (i as f32 * 0.35));
            let mut morale = self.chance.between(0.6, 0.8);
            morale = morale.min(CONTENT);
            let person = self.add_person(id, base, at + around, Sex::ALL[i % 2]);
            self.people[person.index()].morale = morale;
            if i % 2 == 1 && i < 2 * ways.couples {
                self.unite(PersonId(person.0 - 1), person);
                if let Some(done) = ways.expected.get(i / 2) {
                    self.people[person.index() - 1].carrying = Some(Carrying {
                        done: *done,
                        father: person,
                    });
                }
            }
        }
        // Whoever is made for it knows a trade already.
        for trade in ways.skilled {
            let free = self.people[first..].iter().filter(|p| {
                p.profession == Profession::Hand
                    && p.carrying.is_none()
                    && self.allows(clan, p.sex, *trade)
            });
            let suit = |p: &Person| p.attributes.suit(*trade);
            let best = free.max_by(|a, b| suit(a).total_cmp(&suit(b)).then(b.id.cmp(&a.id)));
            if let Some(best) = best.map(|p| p.id.index()) {
                self.people[best].graduate(*trade, ways.trained);
            }
        }
        // Behind the camp, seen from the enemy.
        let out = at.normalize_or(Vec2::X);
        for (i, kind) in ways.vehicles.iter().copied().enumerate() {
            let aside = out.perp() * (i as f32 * 8.0 - 4.0);
            self.add_vehicle(id, base, kind, at + out * 16.0 + aside, bearing(-out));
        }
    }

    /// Finishes what stands beside a tribe's first camp when a match begins.
    fn raise_first(&mut self, home: BaseId) {
        let Base { tribe, at, .. } = self.bases[home.index()];
        for kind in self.ways(tribe).buildings.iter().copied() {
            // Beside the camp: its vehicles stand behind it.
            let about = at + at.normalize_or(Vec2::X).perp() * 14.0;
            self.put_up(home, kind, about);
        }
    }

    /// Has `kind` stand finished beside `base` near `about` when a match begins, if there is room.
    pub(crate) fn put_up(&mut self, base: BaseId, kind: BuildingKind, about: Vec2) {
        let Base { tribe, at, .. } = self.bases[base.index()];
        if let Some(place) = self.find_place(base, kind, about) {
            let id = self.add_building(tribe, base, kind, place, bearing(place - at));
            let building = &mut self.buildings[id.index()];
            building.built = 1.0;
            building.health = kind.spec().toughness;
        }
    }

    fn add_site(&mut self, at: Vec2, kind: SiteKind) {
        let site = self.sites.len() as u32;
        self.sites.push(Site { at, kind });
        let stock = kind.stock();
        // Each good in piles of its own around the middle.
        let mut piles = Vec::new();
        for good in Resource::ALL {
            let amount = stock[good];
            let count = (amount / 170.0).ceil() as usize;
            piles.extend((0..count).map(|_| (good, amount / count as f32)));
        }
        let count = piles.len() as f32;
        for (i, (good, amount)) in piles.into_iter().enumerate() {
            let radius = if kind == SiteKind::Home { 9.0 } else { 13.0 };
            let place = at + heading(i as f32 * std::f32::consts::TAU / count) * radius;
            self.add_deposit(good, place, amount, Some(site));
        }
    }

    /// The dead machines on the land are scrap for whoever can take them apart.
    fn add_hulls(&mut self) {
        let hulls = self.land.obstacles.iter();
        let hulls = hulls.filter(|o| o.kind == Scenery::Hulk);
        let beside: Vec<Vec2> = hulls
            .map(|o| o.at + turned(Vec2::Y * (o.half.z + 1.5), o.yaw))
            .collect();
        for at in beside {
            self.add_deposit(Resource::Scrap, at, HULL, None);
        }
    }

    pub(crate) fn add_deposit(&mut self, good: Resource, at: Vec2, amount: f32, site: Option<u32>) {
        self.deposits.push(Deposit {
            id: DepositId(self.deposits.len() as u32),
            good,
            at,
            amount,
            full: amount,
            site,
        });
    }

    /// A finished camp at `at` with `stock`.
    pub(crate) fn add_base(&mut self, tribe: TribeId, at: Vec2, stock: Stock) -> BaseId {
        let id = BaseId(self.bases.len() as u32);
        // Its long side towards the middle of the land.
        let yaw = bearing(at) + std::f32::consts::FRAC_PI_2;
        let camp = self.add_building(tribe, id, BuildingKind::Camp, at, yaw);
        self.buildings[camp.index()].built = 1.0;
        self.buildings[camp.index()].health = BuildingKind::Camp.spec().toughness;
        self.bases.push(Base {
            id,
            tribe,
            at,
            camp,
            stock,
            focus: None,
            held: None,
            reared: 0.0,
            seam: SEAM,
            lost: false,
        });
        id
    }

    fn add_building(
        &mut self,
        tribe: TribeId,
        base: BaseId,
        kind: BuildingKind,
        at: Vec2,
        yaw: f32,
    ) -> BuildingId {
        let id = BuildingId(self.buildings.len() as u32);
        let building = Building {
            id,
            kind,
            tribe,
            base,
            at,
            yaw,
            health: kind.spec().toughness * 0.1,
            built: 0.0,
            making: None,
            gone: false,
        };
        self.nav.block(&building.footprint());
        self.physics
            .add_building(id.0, self.land.above(at, 0.0), kind.spec().half, yaw);
        self.buildings.push(building);
        id
    }

    pub(crate) fn add_person(
        &mut self,
        tribe: TribeId,
        base: BaseId,
        at: Vec2,
        sex: Sex,
    ) -> PersonId {
        let id = PersonId(self.people.len() as u32);
        let at = self.nav.open_near(at, Mover::Foot).unwrap_or(at);
        let feet = self.land.above(at, 0.05);
        self.people.push(Person {
            id,
            tribe,
            base,
            name: people::name(sex, &mut self.chance),
            sex,
            attributes: Attributes::draw(sex, &mut self.chance),
            years: GROWN,
            origin: tribe,
            uprooted: 0.0,
            ease: 1.0,
            kept: false,
            parents: None,
            gifts: None,
            nursed: 0.0,
            partner: None,
            carrying: None,
            recovery: 0.0,
            loss: 0.0,
            profession: Profession::Hand,
            skill: 0.0,
            plated: false,
            training: None,
            hunger: self.chance.between(0.0, 0.35),
            thirst: self.chance.between(0.0, 0.35),
            fatigue: self.chance.between(0.0, 0.6),
            health: 100.0,
            morale: 0.7,
            sick: false,
            bedded: true,
            regret: 0.0,
            despair: 0.0,
            fate: Fate::Here,
            down: None,
            at: feet,
            velocity: Vec2::ZERO,
            facing: 0.0,
            place: Place::Outside,
            task: Task::Idle,
            lack: None,
            order: None,
            squad: None,
            load: None,
            rations: 0.0,
            way: Way::default(),
            aim: None,
            reload: 0.0,
            shaken: 0.0,
        });
        self.physics.add(Unit::Person(id), feet);
        id
    }

    /// Adds somebody who owes nothing to the rules, for measurements and tests.
    pub fn recruit(&mut self, tribe: TribeId, base: BaseId, at: Vec2) -> PersonId {
        let sex = Sex::ALL[self.chance.below(2)];
        self.add_person(tribe, base, at, sex)
    }

    /// Puts a unit somewhere else, for measurements and tests.
    pub fn place(&mut self, unit: Unit, at: Vec2) {
        let feet = self.land.above(at, 0.05);
        match unit {
            Unit::Person(id) => self.people[id.index()].at = feet,
            Unit::Vehicle(id) => self.vehicles[id.index()].at = feet,
        }
        self.physics.add(unit, feet);
    }

    pub(crate) fn add_vehicle(
        &mut self,
        tribe: TribeId,
        base: BaseId,
        kind: VehicleKind,
        at: Vec2,
        heading: f32,
    ) -> VehicleId {
        let id = VehicleId(self.vehicles.len() as u32);
        let at = self.nav.open_near(at, Mover::Wheels).unwrap_or(at);
        let feet = self.land.above(at, 0.05);
        self.vehicles.push(Vehicle {
            id,
            tribe,
            base,
            kind,
            health: kind.build().toughness,
            fuel: TANK * 0.6,
            cargo: Stock::default(),
            driver: None,
            riders: Vec::new(),
            at: feet,
            heading,
            speed: 0.0,
            order: None,
            route: None,
            founding: None,
            halt: None,
            delivered: 0.0,
            way: Way::default(),
            backing: 0.0,
            aim: None,
            reload: 0.0,
            gone: false,
        });
        self.physics.add(Unit::Vehicle(id), feet);
        id
    }

    // What the rules and their readers ask.

    #[must_use]
    pub fn clan(&self, tribe: TribeId) -> Clan {
        self.tribes[tribe.index()].clan
    }

    /// The rules `tribe` lives by.
    #[must_use]
    pub fn ways(&self, tribe: TribeId) -> &'static Ways {
        self.clan(tribe).ways()
    }

    /// Whether the customs of `clan` let somebody of this sex learn `trade`.
    fn allows(&self, clan: Clan, sex: Sex, trade: Profession) -> bool {
        !trade.is_armed() || clan.ways().bear_arms.contains(&sex)
    }

    /// Whether the customs of their people let `person` learn `trade`.
    #[must_use]
    pub fn allows_trade(&self, person: &Person, trade: Profession) -> bool {
        self.allows(self.clan(person.tribe), person.sex, trade)
    }

    /// Whether `person` could learn `to` now, as far as it is up to them and their people.
    ///
    /// # Errors
    ///
    /// Why not.
    pub fn may_learn(&self, person: &Person, to: Profession) -> Result<(), Refusal> {
        let free = person.is_up() && person.training.is_none() && person.task != Task::Leave;
        if !free || person.profession == to {
            return Err(Refusal::NobodyFree);
        }
        let taught = |b: &Building| b.kind == BuildingKind::LanternHouse && b.is_ready();
        let young = !crate::knob::on("lamp")
            && person.is_helping()
            && self.buildings_of(person.base).any(taught);
        if !person.is_grown() && !young {
            return Err(Refusal::NobodyFree);
        }
        if !self.allows(self.clan(person.tribe), person.sex, to) {
            return Err(Refusal::NotOurWay);
        }
        if to.is_armed() && person.uprooted > 0.0 {
            return Err(Refusal::Untrusted);
        }
        Ok(())
    }

    /// Whether `person` could put plates on now: armed, without any, and at their camp, while a workshop
    /// of their tribe stands somewhere.
    #[must_use]
    pub fn may_wear_plates(&self, person: &Person) -> bool {
        let base = &self.bases[person.base.index()];
        person.is_up()
            && person.is_soldier()
            && !person.plated
            && !base.lost
            && person.spot().distance(base.at) < HOMELAND
            && self.plates_cost(person.tribe).is_some()
    }

    /// The scrap a set of plates costs `tribe`: the best mechanic at a workshop makes it, and the
    /// better the hands the less they waste. Without one there are none.
    #[must_use]
    pub fn plates_cost(&self, tribe: TribeId) -> Option<f32> {
        let workshop = |b: &Building| b.kind == BuildingKind::Workshop && b.is_ready();
        self.folk(tribe)
            .filter(|p| p.profession == Profession::Mechanic && p.is_up())
            .filter(|p| self.buildings_of(p.base).any(workshop))
            .map(Person::mastery)
            .max_by(f32::total_cmp)
            .map(|able| (PLATES / able).clamp(0.5 * PLATES, 2.0 * PLATES))
    }

    /// What `tribe` pays for a vehicle.
    #[must_use]
    pub fn price(&self, tribe: TribeId, kind: VehicleKind) -> Stock {
        let build = kind.build();
        let scrap = build.scrap * self.ways(tribe).vehicle_scrap;
        Stock::new(0.0, 0.0, build.fuel, scrap)
    }

    /// Whether `tribe` could build a `kind`, if it had the scrap and a place.
    ///
    /// # Errors
    ///
    /// Why not.
    pub fn may_build(&self, tribe: TribeId, kind: BuildingKind) -> Result<(), Refusal> {
        if kind
            .owner()
            .is_some_and(|clan| !self.has_craft(tribe, clan))
        {
            return Err(Refusal::NotOurs);
        }
        let stands = |b: &Building| b.tribe == tribe && b.kind == kind && !b.gone;
        if kind.is_single() && self.buildings.iter().any(stands) {
            return Err(Refusal::OnlyOne);
        }
        Ok(())
    }

    /// Seconds played.
    #[must_use]
    pub fn seconds(&self) -> f32 {
        self.tick as f32 * TICK
    }

    #[must_use]
    pub fn is_over(&self) -> bool {
        self.winner.is_some()
    }

    /// The people of `tribe` who are still with it.
    pub fn folk(&self, tribe: TribeId) -> impl Iterator<Item = &Person> {
        self.people
            .iter()
            .filter(move |p| p.tribe == tribe && p.is_here())
    }

    /// The people who live at `base`.
    pub fn residents(&self, base: BaseId) -> impl Iterator<Item = &Person> {
        self.people
            .iter()
            .filter(move |p| p.base == base && p.is_here())
    }

    /// The standing buildings of `base`.
    pub fn buildings_of(&self, base: BaseId) -> impl Iterator<Item = &Building> {
        self.buildings
            .iter()
            .filter(move |b| b.base == base && !b.gone)
    }

    /// The bases `tribe` still has.
    pub fn bases_of(&self, tribe: TribeId) -> impl Iterator<Item = &Base> {
        self.bases
            .iter()
            .filter(move |b| b.tribe == tribe && !b.lost)
    }

    /// The vehicles `tribe` still has.
    pub fn vehicles_of(&self, tribe: TribeId) -> impl Iterator<Item = &Vehicle> {
        self.vehicles
            .iter()
            .filter(move |v| v.tribe == tribe && !v.gone)
    }

    /// How much of every resource `base` can keep.
    #[must_use]
    pub fn capacity(&self, base: BaseId) -> f32 {
        self.buildings_of(base)
            .filter(|b| b.is_ready())
            .map(|b| b.kind.spec().store * self.ways(b.tribe).store)
            .sum()
    }

    #[must_use]
    pub fn beds(&self, base: BaseId) -> usize {
        self.buildings_of(base)
            .filter(|b| b.is_ready())
            .map(|b| b.kind.spec().beds)
            .sum()
    }

    /// How many beds those who live at `base` need: children sleep beside their parents, and captives with closed
    /// work where they work.
    #[must_use]
    pub fn sleepers(&self, base: BaseId) -> usize {
        let mut grown = 0;
        let mut kept = [0; Profession::ALL.len()];
        for person in self.residents(base).filter(|p| p.is_grown()) {
            let trade = person.training.map_or(person.profession, |t| t.to);
            grown += 1;
            kept[trade as usize] += usize::from(person.kept);
        }
        // Whoever is kept in sleeps where they work, if there is a place for them.
        let closed = Profession::TRADES.into_iter().filter(|t| t.is_closed());
        let at_work = closed.map(|t| kept[t as usize].min(self.places_for(base, t)));
        grown - at_work.sum::<usize>()
    }

    /// Who works in or is on the way to a place of `building`.
    pub fn staff(&self, building: BuildingId) -> impl Iterator<Item = &Person> {
        self.people.iter().filter(move |p| {
            p.is_up() && matches!(p.task, Task::Work { building: at, .. } if at == building)
        })
    }

    /// What `unit` is on the map, if it is still there.
    #[must_use]
    pub fn unit_spot(&self, unit: Unit) -> Option<Vec2> {
        match unit {
            Unit::Person(id) => {
                let person = self.people.get(id.index())?;
                person.is_here().then(|| person.spot())
            }
            Unit::Vehicle(id) => {
                let vehicle = self.vehicles.get(id.index())?;
                (!vehicle.gone).then(|| vehicle.spot())
            }
        }
    }

    #[must_use]
    pub fn unit_tribe(&self, unit: Unit) -> Option<TribeId> {
        match unit {
            Unit::Person(id) => self.people.get(id.index()).map(|p| p.tribe),
            Unit::Vehicle(id) => self.vehicles.get(id.index()).map(|v| v.tribe),
        }
    }

    /// Whether people of `a` and `b` shoot at each other. Every tribe is every other's enemy until
    /// one of them is defeated; a pact between tribes would be asked for here.
    #[must_use]
    pub fn is_hostile(&self, a: TribeId, b: TribeId) -> bool {
        a != b && self.tribes[a.index()].defeat.is_none() && self.tribes[b.index()].defeat.is_none()
    }

    /// The tribes that can still win, but for `tribe`.
    pub fn rivals_of(&self, tribe: TribeId) -> impl Iterator<Item = TribeId> {
        self.tribes
            .iter()
            .filter(move |t| t.id != tribe && t.defeat.is_none())
            .map(|t| t.id)
    }

    /// How much a condenser still draws, as a share of what it draws from moist air.
    #[must_use]
    pub fn humidity(&self) -> f32 {
        let moist = 0.5 * MOISTURE * self.setup.tribes() as f32;
        (self.moisture / moist).clamp(0.0, 1.0)
    }

    /// What is left at `site`.
    #[must_use]
    pub fn left_at(&self, site: u32) -> Stock {
        let mut left = Stock::default();
        for deposit in self.deposits.iter().filter(|d| d.site == Some(site)) {
            left[deposit.good] += deposit.amount;
        }
        left
    }

    /// Who has `site` as far as `tribe` knows: whose camp is the nearest within reach on foot;
    /// without one, whose soldiers stand there, or whose vehicles haul from it, if it is one tribe
    /// alone.
    #[must_use]
    pub fn holder(&self, tribe: TribeId, site: u32) -> Option<TribeId> {
        let at = self.sites.get(site as usize)?.at;
        let view = self.view(tribe);
        let own = self.bases_of(tribe).map(|b| (b.at, b.tribe));
        let camp = own
            .chain(view.camps().map(|camp| (camp.at, camp.tribe)))
            .map(|(camp, tribe)| (camp.distance(at), tribe))
            .filter(|(distance, _)| *distance < CARRY_REACH)
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, tribe)) = camp {
            return Some(tribe);
        }
        let alone = |mut tribes: &mut dyn Iterator<Item = TribeId>| {
            let first = tribes.next()?;
            Iterator::all(&mut tribes, |other| other == first).then_some(first)
        };
        let near = |spot: Vec2| spot.distance_squared(at) < 34.0 * 34.0;
        let ours = self
            .folk(tribe)
            .filter(|p| p.is_soldier() && p.is_up() && near(p.spot()));
        let theirs = view.foes().filter(|s| s.power > 0.0 && near(s.at));
        let mut guards = ours.map(|p| p.tribe).chain(theirs.map(|s| s.tribe));
        let mut guards = guards.by_ref().peekable();
        if guards.peek().is_some() {
            return alone(&mut guards);
        }
        let hauls =
            |v: &&Vehicle| matches!(v.route, Some((route, _)) if route.from == Source::Site(site));
        let ours = self.vehicles_of(tribe).filter(hauls).map(|v| v.tribe);
        let theirs = view.vehicles().filter(|(_, spot)| near(*spot));
        alone(&mut ours.chain(theirs.map(|(tribe, _)| tribe)))
    }

    /// How every tribe stands, as far as `tribe` knows. It is known everywhere when one is beaten.
    #[must_use]
    pub fn standings(&self, tribe: TribeId) -> Vec<Standing> {
        let holders: Vec<_> = (0..self.sites.len() as u32)
            .map(|site| (site, self.holder(tribe, site)))
            .collect();
        let view = self.view(tribe);
        self.tribes
            .iter()
            .map(|other| {
                let id = other.id;
                let alive = other.defeat.is_none();
                Standing {
                    tribe: id,
                    clan: view.clan(id),
                    defeat: other.defeat,
                    count: alive.then(|| view.count(id)).flatten(),
                    bases: if id == tribe {
                        self.bases_of(id).count()
                    } else {
                        view.camps().filter(|camp| camp.tribe == id).count()
                    },
                    sites: holders
                        .iter()
                        .filter(|(_, holder)| *holder == Some(id))
                        .map(|(site, _)| *site)
                        .collect(),
                }
            })
            .collect()
    }

    /// The good `base` is shortest of among those `offered`: the emptiest against what it uses.
    #[must_use]
    pub fn shortest(&self, base: BaseId, offered: impl Fn(Resource) -> bool) -> Option<Resource> {
        let base = &self.bases[base.index()];
        let capacity = self.capacity(base.id);
        let people = self.residents(base.id).count() as f32;
        let wanted = |good: Resource| match good {
            Resource::Water => people * 3.0 + 10.0,
            Resource::Food => people * 2.5 + 10.0,
            Resource::Fuel => 45.0,
            Resource::Scrap => 110.0,
        };
        Resource::ALL
            .into_iter()
            .filter(|good| offered(*good) && base.stock[*good] < capacity - 1.0)
            .min_by(|a, b| {
                let share = |good: Resource| base.stock[good] / wanted(good);
                share(*a).total_cmp(&share(*b))
            })
    }

    /// What training `person` for `to` costs now.
    #[must_use]
    pub fn terms(&self, person: PersonId, to: Profession) -> Terms {
        let person = &self.people[person.index()];
        let terms = people::terms(person.profession, person.skill, to);
        Terms {
            seconds: terms.seconds * self.ways(person.tribe).schooling
                / person.attributes[Attribute::Wits],
            ..terms
        }
    }

    /// Whether `kind` fits at `at` beside `base`.
    ///
    /// # Errors
    ///
    /// Why it does not.
    pub fn check_place(&self, base: BaseId, kind: BuildingKind, at: Vec2) -> Result<(), Refusal> {
        let base = self.bases.get(base.index()).ok_or(Refusal::Nonsense)?;
        let clan = self.clan(base.tribe).name().to_lowercase();
        if at.distance(base.at) > crate::knob::knob(&format!("{clan}.spread"), BASE_REACH) {
            return Err(Refusal::TooFar);
        }
        self.check_ground(base.tribe, kind, at)
    }

    pub(crate) fn check_ground(
        &self,
        tribe: TribeId,
        kind: BuildingKind,
        at: Vec2,
    ) -> Result<(), Refusal> {
        let half = kind.spec().half;
        let reach = Vec2::new(half.x, half.z).length();
        let level = self.land.slope(at, reach) < 0.16 && self.land.slope(at, reach * 0.5) < 0.2;
        // Vehicles pass between buildings, and every camp keeps a yard.
        let yard = |b: &Building| {
            if BuildingKind::Camp == b.kind || kind == BuildingKind::Camp {
                6.5
            } else {
                3.4
            }
        };
        // What nobody of the tribe has seen is found out on the spot.
        let known = &self.known[tribe.index()];
        let is_known =
            |b: &Building| b.tribe == tribe || self.sees_all(tribe) || known.remembers(b.id);
        let parked = |v: &Vehicle| {
            !v.gone
                && v.spot().distance(at) < reach + 2.0
                && self.sees(tribe, Target::Vehicle(v.id))
        };
        let view = self.view(tribe);
        let founder = kind == BuildingKind::Camp;
        let free = self.land.contains(at, 22.0)
            && (founder || !self.vehicles.iter().any(parked))
            && self
                .buildings
                .iter()
                .filter(|b| !b.gone && is_known(b))
                .all(|b| b.footprint().gap(at) > reach + yard(b))
            && self
                .land
                .obstacles
                .iter()
                .all(|o| o.at.distance(at) > o.reach() + reach + 1.0)
            && self
                .deposits
                .iter()
                .all(|d| d.at.distance(at) > reach + 4.0 || view.left_of(d.id) <= 0.0);
        (level && free).then_some(()).ok_or(Refusal::NoRoom)
    }

    /// Whether `tribe` may set a camp up at `at`.
    ///
    /// # Errors
    ///
    /// Why not.
    pub fn check_founding(&self, tribe: TribeId, at: Vec2) -> Result<(), Refusal> {
        if self.known(tribe, at) == Known::No {
            return Err(Refusal::Unexplored);
        }
        let Some((_, apart)) = self.ways(tribe).founding else {
            return Err(Refusal::NotOurWay);
        };
        let own = self.bases_of(tribe).map(|base| base.at);
        let theirs = self.view(tribe);
        let mut camps = own.chain(theirs.camps().map(|camp| camp.at));
        if camps.any(|camp| camp.distance(at) < apart) {
            return Err(Refusal::TooNear);
        }
        self.check_ground(tribe, BuildingKind::Camp, at)
    }

    /// The place nearest to `about` where `kind` fits beside `base`.
    #[must_use]
    pub fn find_place(&self, base: BaseId, kind: BuildingKind, about: Vec2) -> Option<Vec2> {
        let clan = self
            .clan(self.bases[base.index()].tribe)
            .name()
            .to_lowercase();
        let far = crate::knob::knob(&format!("{clan}.spread"), 32.0);
        let far = far.max(crate::knob::knob("room", 32.0));
        let count = (far / 1.55) * (far / 1.55);
        spiral(about, 2.5, count as usize).find(|at| self.check_place(base, kind, *at).is_ok())
    }

    /// The place nearest to `about` for a new camp.
    #[must_use]
    pub fn find_founding(&self, tribe: TribeId, about: Vec2) -> Option<Vec2> {
        spiral(about, 2.5, 260).find(|at| self.check_founding(tribe, *at).is_ok())
    }

    // Commands.

    /// Carries `command` out for `tribe`.
    ///
    /// # Errors
    ///
    /// Why it is refused; then nothing changed.
    pub fn apply(&mut self, tribe: TribeId, command: &Command) -> Result<(), Refusal> {
        if self.is_over() || self.tribes[tribe.index()].defeat.is_some() {
            return Err(Refusal::Over);
        }
        let finite = |at: Vec2| {
            (at.is_finite() && self.land.contains(at, 0.0))
                .then_some(at)
                .ok_or(Refusal::Nonsense)
        };
        match command {
            Command::Train { people, to } => self.train(tribe, people, *to),
            Command::Build {
                base,
                kind,
                at,
                yaw,
            } => {
                self.own_base(tribe, *base)?;
                if *kind == BuildingKind::Camp || !yaw.is_finite() {
                    return Err(Refusal::Nonsense);
                }
                self.may_build(tribe, *kind)?;
                self.check_place(*base, *kind, finite(*at)?)?;
                let stock = &mut self.bases[base.index()].stock;
                if stock[Resource::Scrap] < kind.spec().scrap {
                    return Err(Refusal::TooExpensive);
                }
                stock[Resource::Scrap] -= kind.spec().scrap;
                let id = self.add_building(tribe, *base, *kind, *at, *yaw);
                self.events.push(Event::Placed(id));
                Ok(())
            }
            Command::Demolish { building } => {
                let found = self
                    .buildings
                    .get(building.index())
                    .filter(|b| b.tribe == tribe && !b.gone && b.kind != BuildingKind::Camp)
                    .ok_or(Refusal::NotYours)?;
                let salvage = self.ways(tribe).salvage * found.built.max(0.5);
                let (base, scrap) = (found.base, found.kind.spec().scrap * salvage);
                self.wreck_building(building.index());
                self.store(base, Resource::Scrap, scrap);
                Ok(())
            }
            Command::Burn { base } => self.burn_camp(tribe, *base),
            Command::LetGo { people } => self.let_go(tribe, people),
            Command::Make { workshop, kind } => {
                if kind
                    .owner()
                    .is_some_and(|clan| !self.has_craft(tribe, clan))
                {
                    return Err(Refusal::NotOurs);
                }
                let found = self
                    .buildings
                    .get(workshop.index())
                    .filter(|b| b.tribe == tribe && b.kind == BuildingKind::Workshop)
                    .ok_or(Refusal::NotYours)?;
                if !found.is_ready() {
                    return Err(Refusal::Unready);
                }
                if found.making.is_some() {
                    return Err(Refusal::Busy);
                }
                let cost = self.price(tribe, *kind);
                let stock = &mut self.bases[found.base.index()].stock;
                if !stock.covers(&cost) {
                    return Err(Refusal::TooExpensive);
                }
                stock.subtract(&cost);
                self.buildings[workshop.index()].making = Some((*kind, 0.0));
                Ok(())
            }
            Command::Order { units, order } => self.order(tribe, units, *order),
            Command::Release { units } => {
                for unit in self.own_units(tribe, units)? {
                    self.release(unit);
                    self.send_home(unit);
                }
                Ok(())
            }
            Command::Board { people, vehicle } => {
                let found = self.own_vehicle(tribe, *vehicle)?;
                let taken = self
                    .people
                    .iter()
                    .filter(|p| {
                        p.is_up()
                            && p.order == Some(Order::Man { vehicle: *vehicle })
                            && !people.contains(&p.id)
                    })
                    .count();
                let mut free = found.kind.build().seats.saturating_sub(taken);
                let units: Vec<Unit> = people.iter().map(|id| Unit::Person(*id)).collect();
                let units = self.own_units(tribe, &units)?;
                if free == 0 {
                    return Err(Refusal::NoSeat);
                }
                for unit in units {
                    let Unit::Person(id) = unit else { continue };
                    let is_driver = self.vehicles[vehicle.index()].driver == Some(id);
                    if free > 0 && !is_driver {
                        self.people[id.index()].order = Some(Order::Man { vehicle: *vehicle });
                        free -= 1;
                    }
                }
                Ok(())
            }
            Command::Unload { vehicle } => {
                self.own_vehicle(tribe, *vehicle)?;
                let aboard = Order::Man { vehicle: *vehicle };
                for i in 0..self.people.len() {
                    if self.people[i].order == Some(aboard) {
                        self.get_out(i);
                        let at = self.people[i].spot();
                        self.people[i].order = Some(Order::Guard { at });
                    }
                }
                Ok(())
            }
            Command::Haul { vehicle, route } => {
                self.own_vehicle(tribe, *vehicle)?;
                self.own_base(tribe, route.to)?;
                match route.from {
                    Source::Site(site) if (site as usize) < self.sites.len() => {
                        if !self.view(tribe).has_found(site) {
                            return Err(Refusal::Unexplored);
                        }
                    }
                    Source::Base(from) if from != route.to => {
                        self.own_base(tribe, from)?;
                    }
                    _ => return Err(Refusal::Nonsense),
                }
                self.release(Unit::Vehicle(*vehicle));
                let vehicle = &mut self.vehicles[vehicle.index()];
                vehicle.route = Some((*route, Leg::Fetch));
                Ok(())
            }
            Command::Found { vehicle, at } => {
                let found = self.own_vehicle(tribe, *vehicle)?;
                if !found.kind.hauls() {
                    return Err(Refusal::NotATruck);
                }
                self.check_founding(tribe, finite(*at)?)?;
                self.release(Unit::Vehicle(*vehicle));
                self.vehicles[vehicle.index()].founding = Some(Founding {
                    at: *at,
                    loaded: false,
                    unpacked: 0.0,
                });
                Ok(())
            }
            Command::Settle { people, base } => {
                self.own_base(tribe, *base)?;
                let units: Vec<Unit> = people.iter().map(|id| Unit::Person(*id)).collect();
                let mut movers = Vec::new();
                for unit in self.own_units(tribe, &units)? {
                    let Unit::Person(id) = unit else { continue };
                    movers.push(id);
                    // Children go with their mother.
                    let young = self.people.iter().filter(|p| {
                        p.is_up()
                            && !p.is_grown()
                            && p.tribe == tribe
                            && p.parents.is_some_and(|parents| parents[0] == id)
                    });
                    movers.extend(young.map(|p| p.id));
                }
                for id in movers {
                    self.get_out(id.index());
                    let person = &mut self.people[id.index()];
                    person.base = *base;
                    person.order = None;
                    person.task = Task::Idle;
                    person.way.clear();
                }
                Ok(())
            }
            Command::Focus { base, good } => {
                self.own_base(tribe, *base)?;
                self.bases[base.index()].focus = *good;
                Ok(())
            }
            Command::Children { welcome } => {
                self.tribes[tribe.index()].welcomes_children = *welcome;
                Ok(())
            }
            Command::Introduce { a, b } => {
                self.may_unite(tribe, *a, *b)?;
                self.unite(*a, *b);
                Ok(())
            }
            Command::Quarter { give } => {
                self.tribes[tribe.index()].quarter = *give;
                Ok(())
            }
            Command::Keep { people, kept } => {
                let units: Vec<Unit> = people.iter().map(|id| Unit::Person(*id)).collect();
                for unit in self.own_units(tribe, &units)? {
                    let Unit::Person(id) = unit else { continue };
                    let person = &mut self.people[id.index()];
                    person.kept = *kept && person.uprooted > 0.0;
                    if person.kept && person.order.is_none() {
                        person.task = Task::Idle;
                        person.way.clear();
                    }
                }
                Ok(())
            }
            Command::Plate { people } => {
                let ready = |p: &Person| self.may_wear_plates(p);
                let ours = people.iter().filter_map(|id| self.people.get(id.index()));
                let mut wearers: Vec<PersonId> = ours
                    .filter(|p| p.tribe == tribe && ready(p))
                    .map(|p| p.id)
                    .collect();
                wearers.sort_unstable();
                wearers.dedup();
                if wearers.is_empty() {
                    return Err(Refusal::NoWorkshop);
                }
                let price = self.plates_cost(tribe).unwrap_or(PLATES);
                let mut served = false;
                for id in wearers {
                    let person = &mut self.people[id.index()];
                    let stock = &mut self.bases[person.base.index()].stock;
                    if stock[Resource::Scrap] >= price {
                        stock[Resource::Scrap] -= price;
                        person.plated = true;
                        served = true;
                    }
                }
                served.then_some(()).ok_or(Refusal::TooExpensive)
            }
            Command::Squad { people, squad } => {
                let units: Vec<Unit> = people.iter().map(|id| Unit::Person(*id)).collect();
                for unit in self.own_units(tribe, &units)? {
                    if let Unit::Person(id) = unit {
                        self.people[id.index()].squad = *squad;
                    }
                }
                Ok(())
            }
        }
    }

    fn own_base(&self, tribe: TribeId, base: BaseId) -> Result<(), Refusal> {
        self.bases
            .get(base.index())
            .filter(|b| b.tribe == tribe && !b.lost)
            .map(|_| ())
            .ok_or(Refusal::NotYours)
    }

    fn own_vehicle(&self, tribe: TribeId, vehicle: VehicleId) -> Result<&Vehicle, Refusal> {
        self.vehicles
            .get(vehicle.index())
            .filter(|v| v.tribe == tribe && !v.gone)
            .ok_or(Refusal::NotYours)
    }

    /// Those of `units` that belong to `tribe` and can act, each once.
    fn own_units(&self, tribe: TribeId, units: &[Unit]) -> Result<Vec<Unit>, Refusal> {
        let mut own: Vec<Unit> = units
            .iter()
            .copied()
            .filter(|unit| match unit {
                Unit::Person(id) => {
                    self.people
                        .get(id.index())
                        .is_some_and(|p| p.tribe == tribe && p.is_up() && p.is_grown())
                        && self.people[id.index()].task != Task::Leave
                }
                Unit::Vehicle(id) => self.own_vehicle(tribe, *id).is_ok(),
            })
            .collect();
        own.sort_unstable();
        own.dedup();
        (!own.is_empty()).then_some(own).ok_or(Refusal::NobodyFree)
    }

    fn train(
        &mut self,
        tribe: TribeId,
        people: &[PersonId],
        to: Profession,
    ) -> Result<(), Refusal> {
        if to == Profession::Hand {
            return Err(Refusal::Nonsense);
        }
        let mut learners = people.to_vec();
        learners.sort_unstable();
        learners.dedup();
        let mut trained = 0;
        let mut poor = false;
        let mut barred = None;
        for id in learners {
            let person = self.people.get(id.index());
            let Some(person) = person.filter(|p| p.tribe == tribe) else {
                continue;
            };
            if let Err(why) = self.may_learn(person, to) {
                if matches!(why, Refusal::NotOurWay | Refusal::Untrusted) {
                    barred = Some(why);
                }
                continue;
            }
            let terms = self.terms(id, to);
            let stock = &mut self.bases[person.base.index()].stock;
            if stock[Resource::Scrap] < terms.scrap {
                poor = true;
                continue;
            }
            stock[Resource::Scrap] -= terms.scrap;
            self.get_out(id.index());
            let person = &mut self.people[id.index()];
            if person.profession != Profession::Hand {
                // The old trade is over the day the new one begins.
                person.regret = 0.18;
                person.profession = Profession::Hand;
                person.skill = 0.0;
            }
            person.training = Some(Training {
                to,
                young: !person.is_grown(),
                seconds: terms.seconds,
                left: terms.seconds,
            });
            person.order = None;
            person.task = Task::Idle;
            trained += 1;
        }
        match (trained, poor) {
            (0, true) => Err(Refusal::TooExpensive),
            (0, false) => Err(barred.unwrap_or(Refusal::NobodyFree)),
            _ => Ok(()),
        }
    }

    fn order(&mut self, tribe: TribeId, units: &[Unit], order: Order) -> Result<(), Refusal> {
        let own = self.own_units(tribe, units)?;
        match order {
            Order::Go { to: at, .. } | Order::Guard { at }
                if !(at.is_finite() && self.land.contains(at, 0.0)) =>
            {
                return Err(Refusal::Nonsense);
            }
            Order::Home if self.bases_of(tribe).next().is_none() => return Err(Refusal::NoCamp),
            Order::Attack { target } if self.target_tribe(target) == Some(tribe) => {
                return Err(Refusal::Nonsense);
            }
            Order::Attack {
                target: Target::Person(id),
            } if self.people.get(id.index()).is_some_and(|p| !p.is_grown()) => {
                return Err(Refusal::AChild);
            }
            Order::Attack { target } if self.believed(tribe, target).is_none() => {
                return Err(Refusal::Unexplored);
            }
            Order::Man { .. } => return Err(Refusal::Nonsense),
            _ => {}
        }
        // A group keeps apart where it goes: rings of people, wider ones of vehicles outside.
        let (mut placed, mut wide) = (0, 0);
        for unit in own {
            // Who rides goes where the vehicle does.
            if let Unit::Person(id) = unit
                && matches!(self.people[id.index()].place, Place::Aboard(_))
            {
                continue;
            }
            let mut given = order;
            match (&mut given, unit) {
                (Order::Go { to, .. } | Order::Guard { at: to }, Unit::Person(_)) => {
                    *to = self.formation(*to, placed, 1.9, Mover::Foot);
                    placed += 1;
                }
                (Order::Go { to, .. } | Order::Guard { at: to }, Unit::Vehicle(_)) => {
                    *to = self.formation(*to, wide, 6.5, Mover::Wheels);
                    wide += 1;
                }
                (Order::Escort { unit: other }, _) if *other == unit => continue,
                _ => {}
            }
            match unit {
                Unit::Person(id) => {
                    self.get_out(id.index());
                    let person = &mut self.people[id.index()];
                    person.order = Some(given);
                    person.task = Task::March;
                    person.aim = None;
                    person.way.clear();
                }
                Unit::Vehicle(id) => {
                    self.unpack(id.index());
                    let vehicle = &mut self.vehicles[id.index()];
                    vehicle.order = Some(given);
                    vehicle.route = None;
                    vehicle.aim = None;
                    vehicle.way.clear();
                }
            }
        }
        Ok(())
    }

    fn formation(&self, to: Vec2, index: usize, apart: f32, mover: Mover) -> Vec2 {
        let at = spiral(to, apart, index + 1).last().unwrap_or(to);
        self.nav.open_near(at, mover).unwrap_or(to)
    }

    pub(crate) fn release(&mut self, unit: Unit) {
        match unit {
            Unit::Person(id) => {
                self.get_out(id.index());
                let person = &mut self.people[id.index()];
                person.order = None;
                person.aim = None;
                person.task = Task::Idle;
                person.way.clear();
            }
            Unit::Vehicle(id) => {
                self.unpack(id.index());
                let vehicle = &mut self.vehicles[id.index()];
                vehicle.order = None;
                vehicle.route = None;
                vehicle.way.clear();
            }
        }
    }

    /// A vehicle nobody needs far out does not stand there without its crew: it drives home.
    fn send_home(&mut self, unit: Unit) {
        let Unit::Vehicle(id) = unit else { return };
        let vehicle = &self.vehicles[id.index()];
        let camp = self.nearest_own_camp(vehicle.tribe, vehicle.spot());
        let far = camp.is_some_and(|camp| camp.distance(vehicle.spot()) > OUT);
        if far && vehicle.driver.is_some() {
            self.vehicles[id.index()].order = Some(Order::Home);
        }
    }

    /// Puts `amount` of `good` into `base`'s store; what does not fit is lost.
    pub(crate) fn store(&mut self, base: BaseId, good: Resource, amount: f32) {
        let capacity = self.capacity(base);
        let stock = &mut self.bases[base.index()].stock;
        stock[good] = (stock[good] + amount).min(capacity.max(stock[good]));
    }

    /// Whoever is out under orders eats and drinks from a vehicle of their own that carries it.
    fn eat_from_wagon(&mut self, i: usize) {
        let person = &self.people[i];
        let at = person.spot();
        let (hunger, thirst) = (person.hunger, person.thirst);
        let serves = |v: &&mut crate::Vehicle| {
            !v.gone
                && v.tribe == person.tribe
                && (hunger > 0.5 && v.cargo[Resource::Food] > 0.0
                    || thirst > 0.5 && v.cargo[Resource::Water] > 0.0)
                && v.spot().distance_squared(at) < LADLE * LADLE
        };
        let Some(wagon) = self.vehicles.iter_mut().find(serves) else {
            return;
        };
        let person = &mut self.people[i];
        person.hunger -= wagon.cargo.take(Resource::Food, person.hunger);
        person.thirst -= wagon.cargo.take(Resource::Water, person.thirst);
    }

    // Time.

    /// Takes what happened since the last call.
    pub fn take_events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.events)
    }

    /// Plays one tick.
    pub fn tick(&mut self) {
        if self.is_over() {
            return;
        }
        self.tick += 1;
        self.searches = SEARCHES;
        self.lead();
        each!(self.people, Self::live);
        each!(self.people, Self::grow);
        each!(self.people, |world: &mut Self, i: usize| {
            if (world.tick + i as u64).is_multiple_of(8) {
                world.decide(i);
            }
            world.act(i);
        });
        each!(self.vehicles, Self::run_vehicle);
        self.fight();
        self.shift();
        self.look();
        self.run_buildings();
        self.settle_tribes();
    }

    /// Lets the minds of the tribes give their commands.
    fn lead(&mut self) {
        for i in 0..self.tribes.len() {
            if !(self.tick + 13 * i as u64).is_multiple_of(crate::rival::THINKS_EVERY)
                || self.tribes[i].defeat.is_some()
            {
                continue;
            }
            if let Some(mut mind) = self.tribes[i].mind.take() {
                let tribe = self.tribes[i].id;
                for command in mind.think(self, tribe) {
                    // A refusal is an answer like any other: it thinks again later.
                    let _ = self.apply(tribe, &command);
                }
                self.tribes[i].mind = Some(mind);
            }
        }
    }

    /// What a tick does to a body and its mood.
    fn live(&mut self, i: usize) {
        let person = &self.people[i];
        if !person.is_here() {
            return;
        }
        if let Some(left) = person.down {
            if left <= TICK {
                self.tribes[person.tribe.index()].bled += 1;
                self.die(i, Cause::Wounds);
            } else {
                self.people[i].down = Some(left - TICK);
            }
            return;
        }
        let grief = self.tribes[person.tribe.index()].grief;
        let resting = person.is_resting();
        // How well the best of those who look after them there does it.
        let nursing = match person.place {
            Place::Inside(building)
                if self.buildings[building.index()].kind == BuildingKind::Infirmary =>
            {
                let there = self.staff(building).filter(|p| p.velocity == Vec2::ZERO);
                there
                    .map(|p| p.attributes.gift(Profession::Medic))
                    .fold(0.0, f32::max)
            }
            _ => 0.0,
        };
        let treated = nursing > 0.0;
        // Falling ill comes from want and dirt; asked twice a second.
        let falls_ill = (self.tick + i as u64).is_multiple_of(10) && {
            let person = &self.people[i];
            let risk = [
                (person.hunger > 0.95, 0.35),
                (person.thirst > 0.95, 0.35),
                (person.is_wounded(), 0.25),
                (!person.bedded, 0.12),
            ]
            .iter()
            .filter_map(|(bad, risk)| bad.then_some(risk))
            .sum::<f32>();
            risk > 0.0 && !person.sick && {
                let risk = risk / person.toughness();
                self.chance.unit() < risk * 10.0 * TICK / DAY
            }
        };
        let person = &mut self.people[i];
        person.sick |= falls_ill;
        person.reload = (person.reload - TICK).max(0.0);
        person.shaken = (person.shaken - TICK).max(0.0);
        person.hunger = (person.hunger + HUNGER * person.appetite() * TICK).min(1.4);
        let frugal = self.tribes[person.tribe.index()].clan.ways().thirst;
        person.thirst = (person.thirst + frugal * THIRST * person.growth() * TICK).min(1.4);
        if person.is_infant() {
            // Fed and put to bed by whoever is near.
            let stock = &mut self.bases[person.base.index()].stock;
            person.hunger -= stock.take(Resource::Food, person.hunger.min(TICK / 10.0));
            person.thirst -= stock.take(Resource::Water, person.thirst.min(TICK / 10.0));
            person.fatigue = 0.0;
        }
        // On the road they live on what they carry.
        if person.rations > 0.0 && person.hunger.max(person.thirst) > 0.75 {
            let share = person.rations.min(0.7);
            person.rations -= share;
            person.hunger = (person.hunger - share).max(0.0);
            person.thirst = (person.thirst - share).max(0.0);
        }
        let hungry = person.hunger.max(person.thirst) > 0.5 && !person.is_infant();
        if hungry && person.order.is_some() {
            self.eat_from_wagon(i);
        }
        let person = &mut self.people[i];
        let aboard = matches!(person.place, Place::Aboard(_));
        if !resting {
            let effort = if aboard { 0.6 } else { 1.0 } / person.attributes[Attribute::Toughness];
            person.fatigue = (person.fatigue + FATIGUE * TICK * effort).min(1.3);
        }
        person.regret = (person.regret - 0.18 * TICK / (4.0 * DAY)).max(0.0);
        person.settle();
        let mut change = 0.0;
        if person.hunger >= 1.0 {
            change -= 34.0;
        }
        if person.thirst >= 1.0 {
            change -= 60.0;
        }
        if person.sick {
            change -= if treated { 0.0 } else { 14.0 };
        }
        if change == 0.0 {
            // Wounds do not close on the march.
            change = match (treated, resting, person.is_wounded()) {
                (true, ..) => 260.0 * nursing,
                (false, true, _) => 60.0,
                (false, false, false) => 25.0,
                (false, false, true) => 0.0,
            } * person.attributes[Attribute::Toughness];
        }
        if treated && person.sick && person.health > 60.0 {
            person.sick = false;
        }
        person.health = (person.health + change * TICK / DAY).min(100.0);
        // Most illness passes with rest.
        if person.sick && resting && person.health > 90.0 {
            person.sick = false;
        }
        let outlook = person.outlook(grief);
        let pace = 0.9 * TICK / DAY;
        person.morale += (outlook - person.morale).clamp(-pace, pace);
        // Children stay with their people.
        if person.morale < DESPAIR && person.is_grown() {
            person.despair += TICK;
        } else {
            person.despair = (person.despair - TICK).max(0.0);
        }
        if person.health <= 0.0 {
            let cause = if person.thirst >= 1.0 {
                Cause::Thirst
            } else if person.hunger >= 1.0 {
                Cause::Hunger
            } else {
                Cause::Sickness
            };
            self.die(i, cause);
        } else if self.people[i].sick && self.people[i].health < 25.0 && change < 0.0 {
            // An illness alone rarely kills who is looked after.
            let person = &mut self.people[i];
            if person.hunger < 1.0 && person.thirst < 1.0 && resting {
                person.sick = false;
            }
        }
    }

    pub(crate) fn die(&mut self, i: usize, cause: Cause) {
        self.get_out(i);
        let person = &mut self.people[i];
        person.fate = Fate::Dead(cause);
        person.velocity = Vec2::ZERO;
        person.order = None;
        let (id, tribe) = (person.id, person.tribe);
        self.physics.remove(Unit::Person(id));
        self.mourn(i);
        self.leave_gear(i);
        let weight = self.ways(tribe).grief;
        let tribe = &mut self.tribes[tribe.index()];
        tribe.dead += 1;
        tribe.grief = (tribe.grief + 0.025 * weight).min(0.2 * weight);
        self.events.push(Event::Died(id));
    }

    /// What the fallen bore is scrap for scavengers: in one heap with what lies there already.
    fn leave_gear(&mut self, i: usize) {
        let person = &self.people[i];
        if !person.profession.is_armed() {
            return;
        }
        let gear = GEAR + if person.plated { PLATES } else { 0.0 };
        let at = person.spot();
        let near = |d: &&mut Deposit| d.is_wreck() && d.amount > 0.0 && d.at.distance(at) < HEAP;
        if let Some(heap) = self.deposits.iter_mut().find(near) {
            heap.amount += gear;
            heap.full = heap.full.max(heap.amount);
        } else {
            self.add_deposit(Resource::Scrap, at, gear, None);
        }
    }

    /// Has everything that hangs on luck go otherwise from here on, for measurements.
    pub fn reseed(&mut self, luck: u64) {
        self.chance = Chance::new(self.setup.seed ^ luck << 32, 2);
    }

    pub(crate) fn leave(&mut self, i: usize) {
        self.get_out(i);
        let person = &mut self.people[i];
        person.fate = Fate::Left;
        person.velocity = Vec2::ZERO;
        let (id, tribe) = (person.id, person.tribe);
        self.physics.remove(Unit::Person(id));
        self.tribes[tribe.index()].left += 1;
        self.events.push(Event::Left(id));
        self.take_children(i);
    }

    /// The vehicle that stands in the way of `person`. Ways are found around buildings, not around what is parked,
    /// and between a wall and a vehicle there may be no room to step aside: they climb over it.
    fn slips_past(&self, person: &Person) -> Option<VehicleId> {
        if person.velocity == Vec2::ZERO {
            return None;
        }
        let touch = VEHICLE_RADIUS + PERSON_RADIUS;
        let reach = if person.way.stuck > 0.4 {
            touch + 0.06
        } else {
            touch - 0.02
        };
        let far = |v: &Vehicle| v.spot().distance_squared(person.spot());
        let near = |v: &&Vehicle| !v.gone && v.speed.abs() < 1.0 && far(v) < reach * reach;
        let held = self.vehicles.iter().filter(near);
        held.min_by(|a, b| far(a).total_cmp(&far(b))).map(|v| v.id)
    }

    /// Moves everybody outside and every vehicle through the physics world.
    fn shift(&mut self) {
        self.make_way();
        let mut wants = Vec::with_capacity(self.people.len() + self.vehicles.len());
        for person in &self.people {
            if person.is_here() && person.is_outside() {
                let past = self.slips_past(person).map(Unit::Vehicle);
                wants.push((Unit::Person(person.id), person.velocity * TICK, past));
            }
        }
        let (past, aside) = self.let_pass();
        for vehicle in self.vehicles.iter().filter(|v| !v.gone) {
            let i = vehicle.id.index();
            let by = vehicle.stride(TICK) + aside[i] * TICK;
            wants.push((Unit::Vehicle(vehicle.id), by, past[i].map(Unit::Vehicle)));
        }
        let tribes = &self.tribes;
        let (people, vehicles) = (&mut self.people, &mut self.vehicles);
        self.physics.shift(&wants, |unit, feet| match unit {
            Unit::Person(id) => {
                let person = &mut people[id.index()];
                let wanted = person.velocity;
                let got = (Vec2::new(feet.x, feet.z) - person.spot()) / TICK;
                person.at = feet;
                if wanted != Vec2::ZERO {
                    person.facing = bearing(wanted);
                    let ahead = got.dot(wanted) / wanted.length_squared();
                    if ahead < 0.25 {
                        person.way.stuck += TICK;
                    } else {
                        person.way.stuck = (person.way.stuck - TICK).max(0.0);
                    }
                }
            }
            Unit::Vehicle(id) => {
                let vehicle = &mut vehicles[id.index()];
                let got = Vec2::new(feet.x, feet.z) - vehicle.spot();
                vehicle.at = feet;
                let burns = tribes[vehicle.tribe.index()].clan.ways().thirst_of_engines;
                vehicle.fuel = (vehicle.fuel - burns * got.length() / METRES_PER_FUEL).max(0.0);
                let along = got.dot(heading(vehicle.heading)) / TICK;
                if vehicle.speed.abs() > 1.0 && along * vehicle.speed.signum() < 0.3 {
                    vehicle.way.stuck += TICK;
                    vehicle.speed *= 0.8;
                } else {
                    vehicle.way.stuck = (vehicle.way.stuck - TICK).max(0.0);
                }
            }
        });
    }

    fn run_buildings(&mut self) {
        let moist = self.humidity() >= 1.0;
        for i in 0..self.buildings.len() {
            let building = &self.buildings[i];
            if building.is_ready() && building.kind == BuildingKind::Condenser {
                let base = building.base;
                let drawn = (CONDENSING * self.humidity() * TICK / DAY).min(self.moisture);
                let room = self.capacity(base) - self.bases[base.index()].stock[Resource::Water];
                // A full store takes nothing out of the air.
                if !self.bases[base.index()].lost && room > 0.0 {
                    self.store(base, Resource::Water, drawn);
                    self.moisture -= drawn;
                }
            }
            let building = &self.buildings[i];
            if building.is_ready() && building.kind == BuildingKind::DeepWell {
                let (base, tribe) = (building.base, building.tribe.index());
                let room = self.capacity(base) - self.bases[base.index()].stock[Resource::Water];
                if !self.bases[base.index()].lost && room > 0.0 {
                    let drawn = (crate::knob::knob("well", WELL) * TICK / DAY)
                        .min(self.tribes[tribe].groundwater);
                    self.store(base, Resource::Water, drawn);
                    self.tribes[tribe].groundwater -= drawn;
                }
            }
            if let Some((kind, done)) = self.buildings[i].making
                && done >= 1.0
            {
                let building = &mut self.buildings[i];
                building.making = None;
                let (tribe, base, at, yaw) = (
                    building.tribe,
                    building.base,
                    building.spot(1),
                    building.yaw,
                );
                let out = at + (at - building.at).normalize_or(Vec2::Y) * 3.0;
                let id = self.add_vehicle(tribe, base, kind, out, yaw);
                self.events.push(Event::Made(id));
            }
        }
        if moist && self.humidity() < 1.0 {
            self.events.push(Event::DryAir);
        }
    }

    /// Wanderers, grief, camps that yield and defeat.
    fn settle_tribes(&mut self) {
        if self.tick.is_multiple_of(u64::from(TICKS_PER_SECOND)) {
            self.besiege();
            self.keep_custody();
            self.look_after();
        }
        if self.tick.is_multiple_of(u64::from(TICKS_PER_SECOND / 2)) {
            self.round_up();
        }
        for t in 0..self.tribes.len() {
            let lamp = |b: &Building| {
                b.kind == BuildingKind::LanternHouse && b.is_ready() && b.tribe.index() == t
            };
            let comfort = if self.tribes[t].grief > 0.0 && self.buildings.iter().any(lamp) {
                COMFORT
            } else {
                1.0
            };
            let tribe = &mut self.tribes[t];
            tribe.grief = (tribe.grief - comfort * 0.12 * TICK / DAY).max(0.0);
            tribe.fear = (tribe.fear - TICK).max(0.0);
            if tribe.defeat.is_some() {
                continue;
            }
            let id = tribe.id;
            if !(self.tick + t as u64).is_multiple_of(u64::from(TICKS_PER_SECOND)) {
                continue;
            }
            if let Some(base) = self.welcoming(id) {
                self.tribes[t].newcomer -= 1.0;
                if self.tribes[t].newcomer <= 0.0 {
                    self.tribes[t].newcomer = self.ways(id).wanderers;
                    let at = self.bases[base.index()].at;
                    let from = at + at.normalize_or(Vec2::X) * 34.0;
                    let sex = Sex::ALL[self.chance.below(2)];
                    let id = self.add_person(id, base, from, sex);
                    self.events.push(Event::Joined(id));
                }
            }
            let camps = self.bases_of(id).count();
            let people = self.folk(id).filter(|p| p.is_grown()).count();
            let fighters = self
                .folk(id)
                .filter(|p| p.is_soldier() && p.down.is_none())
                .count();
            let faded = self.fade(id);
            let defeat = if camps == 0 && fighters == 0 && self.is_conquered(id) {
                Some(Defeat::Conquered)
            } else if people == 0 {
                Some(Defeat::Deserted)
            } else if camps == 0 && fighters == 0 {
                Some(Defeat::Destroyed)
            } else {
                faded
            };
            if defeat.is_some() {
                self.tribes[t].defeat = defeat;
                self.scatter(id);
                self.events.push(Event::Defeated {
                    tribe: id,
                    by: self.tribes[t].struck_by,
                });
            }
        }
        let mut standing = self.tribes.iter().filter(|t| t.defeat.is_none());
        if let (Some(last), None) = (standing.next(), standing.next()) {
            self.winner = Some(last.id);
        }
    }

    /// The base of `tribe` that wanderers would join now: one with supplies, free beds, children
    /// and people who speak well of it.
    #[must_use]
    pub fn welcoming(&self, tribe: TribeId) -> Option<BaseId> {
        let people = self.folk(tribe).count();
        if people == 0 || people >= CROWD {
            return None;
        }
        let morale = self.folk(tribe).map(|p| p.morale).sum::<f32>() / people as f32;
        let census = self.census(tribe);
        if morale < 0.6 || census.children() + census.expecting == 0 {
            return None;
        }
        self.bases_of(tribe)
            .find(|base| {
                let here = self.residents(base.id).count();
                self.sleepers(base.id) < self.beds(base.id)
                    && base.stock[Resource::Food] > here as f32 * 0.8
                    && base.stock[Resource::Water] > here as f32 * 0.8
            })
            .map(|base| base.id)
    }

    /// Hashes everything that decides what happens next.
    #[must_use]
    pub fn hash(&self) -> u64 {
        let mut h = Hasher::default();
        h.word(self.tick);
        h.word(self.chance.drawn());
        for p in &self.people {
            h.word(p.profession as u64 | (u64::from(p.is_here()) << 8) | (u64::from(p.sick) << 9));
            h.word(u64::from(p.base.0) | (p.sex as u64) << 32 | u64::from(p.tribe.0) << 40);
            h.word(p.partner.map_or(0, |id| u64::from(id.0) + 1));
            h.real(p.years);
            h.real(p.carrying.map_or(-1.0, |c| c.done));
            h.real(p.recovery + p.loss + p.uprooted);
            h.real(p.nursed);
            h.word(u64::from(p.kept) | u64::from(p.plated) << 1);
            Attribute::ALL.iter().for_each(|a| h.real(p.attributes[*a]));
            for value in [
                p.skill, p.hunger, p.thirst, p.fatigue, p.health, p.morale, p.at.x, p.at.y, p.at.z,
            ] {
                h.real(value);
            }
            h.real(p.load.map_or(0.0, |(_, amount)| amount));
            h.real(p.rations);
        }
        for tribe in &self.tribes {
            h.word(tribe.clan as u64 | u64::from(tribe.quarter) << 8);
            for value in [
                tribe.grief,
                tribe.fear,
                tribe.fading,
                tribe.newcomer,
                tribe.groundwater,
            ] {
                h.real(value);
            }
        }
        for v in &self.vehicles {
            h.point(v.spot());
            for value in [v.heading, v.speed, v.health, v.fuel, v.cargo.total()] {
                h.real(value);
            }
        }
        for b in &self.buildings {
            h.real(b.health);
            h.real(b.built);
        }
        for base in &self.bases {
            h.real(base.held.map_or(-1.0, |(_, seconds)| seconds));
            for good in Resource::ALL {
                h.real(base.stock[good]);
            }
        }
        for deposit in &self.deposits {
            h.real(deposit.amount);
        }
        h.real(self.moisture);
        self.known.iter().for_each(|known| known.hash(&mut h));
        h.finish()
    }
}

/// Places on a sunflower spiral around `about`, each about `apart` from the next.
pub(crate) fn spiral(about: Vec2, apart: f32, count: usize) -> impl Iterator<Item = Vec2> {
    (0..count)
        .map(move |i| about + heading(i as f32 * 2.399_963) * (apart * 0.62 * (i as f32).sqrt()))
}

/// What somebody learns by doing for a second.
pub(crate) const PRACTICE: f32 = 0.5 / (6.0 * DAY);

impl Person {
    pub(crate) fn practise(&mut self, share: f32) {
        let pace = PRACTICE * self.attributes[Attribute::Wits];
        self.skill = (self.skill + pace * share * TICK).min(1.0);
    }

    /// Ends the training with `skill`.
    pub(crate) fn graduate(&mut self, to: Profession, skill: f32) {
        let young = self.training.take().is_some_and(|t| t.young);
        self.profession = to;
        let young = young && !(to.is_armed() && crate::knob::on("taught"));
        self.skill = if young {
            skill.max(TAUGHT_YOUNG)
        } else {
            skill
        };
        self.task = Task::Idle;
    }
}
