//! Tribes led by the simulation. A [`Mind`] sees the [`World`] as a player does and answers with
//! the same [`Command`]s; it gets nothing for free. Its [`Doctrine`] says what kind of leader it is.

use glam::Vec2;

use crate::building::BuildingKind;
use crate::command::{Command, Order, Route, Source};
use crate::goods::Resource;
use crate::ids::{BaseId, PersonId, TribeId, Unit, VehicleId};
use crate::land::bearing;
use crate::people::{Person, Profession};
use crate::vehicle::VehicleKind;
use crate::world::{BASE_REACH, World};

/// Ticks between two thoughts.
pub const THINKS_EVERY: u64 = 30;

/// What kind of leader somebody is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Doctrine {
    /// The share of the tribe that is to be soldiers.
    pub soldiers: f32,
    /// Seconds until the first raid and between raids; `None` never raids.
    pub raids: Option<(f32, f32)>,
    pub raid_size: usize,
    /// Rested soldiers it wants before it goes for the enemy's camp, and how many more than the
    /// enemy's.
    pub strike_size: usize,
    pub advantage: f32,
    pub trucks: usize,
    pub buggies: usize,
    /// Seconds after which it starts a second base at the far site.
    pub expands: Option<f32>,
}

impl Doctrine {
    /// The other tribe: raids early and often, and attacks late.
    pub const RAIDERS: Self = Self {
        soldiers: 0.28,
        raids: Some((280.0, 150.0)),
        raid_size: 5,
        strike_size: 20,
        advantage: 1.7,
        trucks: 2,
        buggies: 1,
        expands: None,
    };

    /// Feeds and houses its people and hauls with one truck, and never fights.
    pub const PEACEFUL: Self = Self {
        soldiers: 0.0,
        raids: None,
        raid_size: 0,
        strike_size: usize::MAX,
        advantage: 1.0,
        trucks: 1,
        buggies: 0,
        expands: None,
    };

    /// A careful player: feeds everybody, arms steadily and strikes once with all it has.
    pub const STEADY: Self = Self {
        soldiers: 0.46,
        raids: None,
        raid_size: 0,
        strike_size: 15,
        advantage: 1.25,
        trucks: 2,
        buggies: 2,
        expands: None,
    };
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Aim {
    /// To the place, until so many seconds of the match.
    Raid(Vec2, f32),
    Strike,
}

/// Soldiers sent out together.
#[derive(Clone, Debug, PartialEq)]
struct Party {
    people: Vec<PersonId>,
    sent: usize,
    aim: Aim,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Mind {
    pub doctrine: Doctrine,
    party: Option<Party>,
    /// The second of the match before which nobody is sent out.
    rests_until: f32,
}

fn is_fresh(person: &Person) -> bool {
    person.is_soldier()
        && person.is_up()
        && person.order.is_none()
        && person.health > 65.0
        && person.hunger < 0.6
        && person.thirst < 0.6
        && person.fatigue < 0.7
}

impl Mind {
    #[must_use]
    pub fn new(doctrine: Doctrine) -> Self {
        Self {
            doctrine,
            party: None,
            rests_until: doctrine.raids.map_or(0.0, |(first, _)| first),
        }
    }

    /// The leader of the enemy tribe.
    #[must_use]
    pub fn rival() -> Self {
        Self::new(Doctrine::RAIDERS)
    }

    /// The commands `tribe` gives now.
    pub fn think(&mut self, world: &World, tribe: TribeId) -> Vec<Command> {
        let mut orders = Vec::new();
        let home = world
            .bases_of(tribe)
            .max_by_key(|base| (world.residents(base.id).count(), std::cmp::Reverse(base.id)));
        if let Some(home) = home {
            let home = home.id;
            self.train(world, tribe, home, &mut orders);
            self.build(world, home, &mut orders);
            self.motor_pool(world, tribe, home, &mut orders);
            self.expand(world, tribe, home, &mut orders);
        }
        self.war(world, tribe, &mut orders);
        orders
    }

    fn train(&self, world: &World, tribe: TribeId, home: BaseId, orders: &mut Vec<Command>) {
        let people = world.folk(tribe).count();
        let count = |trade: Profession| {
            world
                .folk(tribe)
                .filter(|p| p.training.map_or(p.profession, |t| t.to) == trade)
                .count()
        };
        let learning = world.folk(tribe).filter(|p| p.training.is_some()).count();
        let hands: Vec<PersonId> = world
            .residents(home)
            .filter(|p| p.is_up() && p.profession == Profession::Hand)
            .filter(|p| p.training.is_none() && p.order.is_none() && !p.is_wounded())
            .map(|p| p.id)
            .collect();
        if learning >= 5 || hands.len() <= 5 {
            return;
        }
        let farmers = people.div_ceil(6) + 1;
        let soldiers = (people as f32 * self.doctrine.soldiers) as usize;
        let drivers = self.doctrine.trucks + self.doctrine.buggies;
        let goals = [
            (Profession::Mechanic, 1),
            (Profession::Farmer, 4),
            (Profession::Driver, 1),
            (Profession::Soldier, 4.min(soldiers)),
            (Profession::Farmer, farmers),
            (Profession::Mechanic, 2),
            (Profession::Driver, 2),
            (Profession::Soldier, soldiers / 2 + 1),
            (Profession::Medic, 1),
            (Profession::Driver, drivers),
            (Profession::Soldier, soldiers),
            (Profession::Medic, 2),
        ];
        if let Some((to, _)) = goals
            .into_iter()
            .find(|(trade, goal)| count(*trade) < *goal)
        {
            orders.push(Command::Train {
                people: vec![hands[0]],
                to,
            });
        }
    }

    fn build(&self, world: &World, home: BaseId, orders: &mut Vec<Command>) {
        let base = &world.bases[home.index()];
        let count = |kind| world.buildings_of(home).filter(|b| b.kind == kind).count();
        let unfinished = world.buildings_of(home).filter(|b| b.built < 1.0).count();
        if unfinished >= 2 {
            return;
        }
        let people = world.residents(home).count();
        let farmers = world
            .residents(home)
            .filter(|p| p.training.map_or(p.profession, |t| t.to) == Profession::Farmer)
            .count();
        let beds: usize = world.buildings_of(home).map(|b| b.kind.spec().beds).sum();
        let shelters = count(BuildingKind::Shelter) + usize::from(beds < people + 3);
        let well: f32 = world
            .deposits
            .iter()
            .filter(|d| {
                d.good == Resource::Water && d.at.distance(base.at) < crate::world::CARRY_REACH
            })
            .map(|d| d.amount)
            .sum();
        let condensers = if well < 130.0 {
            people.div_ceil(13) + 1
        } else {
            1
        };
        use BuildingKind as B;
        let goals = [
            (B::Greenhouse, 1),
            (B::Shelter, 1),
            (B::Condenser, 1),
            (B::Greenhouse, farmers.div_ceil(3)),
            (B::Condenser, condensers),
            (B::Barracks, 1),
            (B::Shelter, shelters),
            (B::Workshop, 1),
            (B::GuardPost, 1),
            (B::Infirmary, 1),
            (B::GuardPost, 2),
            (B::Storehouse, 1),
        ];
        let Some((kind, _)) = goals.into_iter().find(|(kind, goal)| count(*kind) < *goal) else {
            return;
        };
        // Something is always kept back for rifles.
        if base.stock[Resource::Scrap] < kind.spec().scrap + 10.0 {
            return;
        }
        let foe = world
            .bases
            .iter()
            .find(|b| b.tribe != base.tribe && !b.lost)
            .map_or(Vec2::ZERO, |b| b.at);
        let ahead = (foe - base.at).normalize_or(Vec2::X);
        let about = match kind {
            B::GuardPost => {
                let side = if count(kind) == 0 { 1.0 } else { -1.0 };
                base.at + ahead * 24.0 + ahead.perp() * side * 9.0
            }
            _ => base.at - ahead * 6.0,
        };
        if let Some(at) = world.find_place(home, kind, about) {
            orders.push(Command::Build {
                base: home,
                kind,
                at,
                yaw: bearing(at - base.at) + std::f32::consts::FRAC_PI_2,
            });
        }
    }

    fn motor_pool(&self, world: &World, tribe: TribeId, home: BaseId, orders: &mut Vec<Command>) {
        let base = &world.bases[home.index()];
        let of = |kind| world.vehicles_of(tribe).filter(move |v| v.kind == kind);
        let workshop = world
            .buildings_of(home)
            .find(|b| b.kind == BuildingKind::Workshop && b.is_ready() && b.making.is_none());
        if let Some(workshop) = workshop {
            let next = if of(VehicleKind::Truck).count() < self.doctrine.trucks.min(1) {
                Some(VehicleKind::Truck)
            } else if of(VehicleKind::Buggy).count() < self.doctrine.buggies {
                Some(VehicleKind::Buggy)
            } else if of(VehicleKind::Truck).count() < self.doctrine.trucks {
                Some(VehicleKind::Truck)
            } else {
                None
            };
            if let Some(kind) = next
                && base.stock[Resource::Scrap] > kind.build().scrap + 15.0
            {
                orders.push(Command::Make {
                    workshop: workshop.id,
                    kind,
                });
            }
        }
        // Trucks haul from the far site once the walls of the base stand.
        let far = world.sites.iter().position(|site| site.far);
        let Some(far) = far else { return };
        let rich = world
            .deposits
            .iter()
            .any(|d| d.site == Some(far as u32) && d.amount > 0.0);
        let mut hauler: Option<VehicleId> = None;
        for truck in of(VehicleKind::Truck) {
            if truck.route.is_some() {
                hauler = hauler.or(Some(truck.id));
            } else if self.doctrine.trucks > 0
                && rich
                && !truck.is_wanted()
                && world.seconds() > 110.0
            {
                orders.push(Command::Haul {
                    vehicle: truck.id,
                    route: Route {
                        from: Source::Site(far as u32),
                        to: home,
                        good: None,
                    },
                });
            }
        }
        // A buggy with a gunner goes with them.
        for buggy in of(VehicleKind::Buggy) {
            let crew = Order::Man { vehicle: buggy.id };
            let has_gunner = world
                .folk(tribe)
                .any(|p| p.is_up() && p.order == Some(crew));
            if !has_gunner {
                let gunner = world.residents(home).find(|p| is_fresh(p));
                let soldiers = world.folk(tribe).filter(|p| p.is_soldier()).count();
                if let (Some(gunner), true) = (gunner, soldiers >= 4) {
                    orders.push(Command::Board {
                        people: vec![gunner.id],
                        vehicle: buggy.id,
                    });
                }
            } else if buggy.order.is_none()
                && let Some(hauler) = hauler
            {
                orders.push(Command::Order {
                    units: vec![Unit::Vehicle(buggy.id)],
                    order: Order::Escort {
                        unit: Unit::Vehicle(hauler),
                    },
                });
            }
        }
    }

    /// Starts a second base at the far site and sends people there.
    fn expand(&self, world: &World, tribe: TribeId, home: BaseId, orders: &mut Vec<Command>) {
        if self.doctrine.expands.is_none_or(|at| world.seconds() < at) {
            return;
        }
        let Some(site) = world.sites.iter().find(|site| site.far) else {
            return;
        };
        let second = world.bases_of(tribe).find(|base| base.id != home);
        if let Some(second) = second {
            let there = world.residents(second.id).count();
            if there < 8 {
                let people: Vec<PersonId> = world
                    .residents(home)
                    .filter(|p| {
                        p.profession == Profession::Hand && p.training.is_none() && p.is_up()
                    })
                    .take(8 - there)
                    .map(|p| p.id)
                    .collect();
                if !people.is_empty() {
                    orders.push(Command::Settle {
                        people,
                        base: second.id,
                    });
                }
            }
            return;
        }
        let mut trucks = world
            .vehicles_of(tribe)
            .filter(|v| v.kind == VehicleKind::Truck);
        if world.vehicles_of(tribe).any(|v| v.founding.is_some()) {
            return;
        }
        if world.bases[home.index()]
            .stock
            .covers(&crate::world::FOUNDING)
            && let Some(truck) = trucks.next()
            && let Some(at) = world.find_founding(site.at)
        {
            orders.push(Command::Found {
                vehicle: truck.id,
                at,
            });
        }
    }

    fn war(&mut self, world: &World, tribe: TribeId, orders: &mut Vec<Command>) {
        let now = world.seconds();
        let foes = world
            .people
            .iter()
            .filter(|p| p.tribe != tribe && p.is_soldier() && p.is_up())
            .count();
        let foe_camp = world
            .bases
            .iter()
            .find(|b| b.tribe != tribe && !b.lost)
            .map(|b| b.at);
        if let Some(mut party) = self.party.take() {
            party.people.retain(|id| {
                let person = &world.people[id.index()];
                person.is_up() && person.order.is_some()
            });
            let alive = party.people.len();
            let spent = |id: &PersonId| {
                let p = &world.people[id.index()];
                p.thirst > 1.0 || p.hunger > 1.0 || p.is_wounded()
            };
            let worn = party.people.iter().filter(|id| spent(id)).count();
            let done = matches!(party.aim, Aim::Raid(_, until) if now > until);
            let medics = world.folk(tribe).filter(|p| {
                p.profession == Profession::Medic
                    && matches!(p.order, Some(Order::Escort { .. } | Order::Hold))
            });
            let medics = medics.map(|p| Unit::Person(p.id));
            if alive * 5 < party.sent * 2 || worn * 2 > alive || done || alive == 0 {
                orders.push(Command::Release {
                    units: party
                        .people
                        .into_iter()
                        .map(Unit::Person)
                        .chain(medics)
                        .collect(),
                });
                let pause = self.doctrine.raids.map_or(70.0, |(_, every)| every);
                self.rests_until = now + pause;
                return;
            }
            // On to whatever is left when a camp has fallen.
            if party.aim == Aim::Strike {
                let last = world
                    .people
                    .iter()
                    .find(|p| p.tribe != tribe && p.is_soldier() && p.is_up())
                    .map(Person::spot);
                if let Some(next) = foe_camp.or(last) {
                    let units: Vec<Unit> = party
                        .people
                        .iter()
                        .filter(|id| match world.people[id.index()].order {
                            Some(Order::Go { to, .. }) => to.distance(next) > 30.0,
                            _ => true,
                        })
                        .map(|id| Unit::Person(*id))
                        .collect();
                    if !units.is_empty() {
                        orders.push(go(units, next));
                    }
                }
            }
            self.party = Some(party);
            return;
        }
        if now < self.rests_until {
            return;
        }
        let fresh: Vec<PersonId> = world
            .folk(tribe)
            .filter(|p| is_fresh(p))
            .map(|p| p.id)
            .collect();
        // The longer it lasts, the more it dares.
        let late = ((now - 900.0) / 300.0).max(0.0);
        let enough = fresh.len() + 2 * late as usize >= self.doctrine.strike_size
            && fresh.len() >= 5
            && fresh.len() as f32 >= foes as f32 * (self.doctrine.advantage - 0.1 * late);
        // A tribe that cannot defend itself any more is not left alone.
        let helpless = foes < 3 && fresh.len() >= 6 && now > 240.0;
        if (enough || helpless)
            && let Some(camp) = foe_camp
        {
            let first = Unit::Person(fresh[0]);
            self.send(fresh, camp, Aim::Strike, orders);
            let medic = world.folk(tribe).find(|p| {
                p.profession == Profession::Medic
                    && p.training.is_none()
                    && p.is_up()
                    && p.thirst < 0.6
            });
            if let Some(medic) = medic {
                orders.push(Command::Order {
                    units: vec![Unit::Person(medic.id)],
                    order: Order::Escort { unit: first },
                });
            }
            let buggies = world
                .vehicles_of(tribe)
                .filter(|v| v.kind == VehicleKind::Buggy && v.is_manned())
                .map(|v| Unit::Vehicle(v.id))
                .collect::<Vec<_>>();
            if !buggies.is_empty() {
                orders.push(go(buggies, camp));
            }
        } else if self.doctrine.raids.is_some() && fresh.len() > self.doctrine.raid_size {
            // Whoever hauls is met at the far site; otherwise the near one is raided.
            let hauling = world
                .vehicles
                .iter()
                .any(|v| v.tribe != tribe && !v.gone && v.route.is_some());
            let site = world
                .sites
                .iter()
                .find(|site| {
                    site.far == hauling
                        && (site.far
                            || foe_camp.is_some_and(|at| at.distance(site.at) < BASE_REACH))
                })
                .map(|site| site.at);
            if let Some(site) = site {
                let people = fresh[..self.doctrine.raid_size].to_vec();
                self.send(people, site, Aim::Raid(site, now + 130.0), orders);
            }
        }
    }

    fn send(&mut self, people: Vec<PersonId>, to: Vec2, aim: Aim, orders: &mut Vec<Command>) {
        orders.push(go(people.iter().map(|id| Unit::Person(*id)).collect(), to));
        self.party = Some(Party {
            sent: people.len(),
            people,
            aim,
        });
    }
}

fn go(units: Vec<Unit>, to: Vec2) -> Command {
    Command::Order {
        units,
        order: Order::Go { to, engage: true },
    }
}
