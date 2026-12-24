//! What a leader does at home: teach, build, make vehicles, haul and found.

use glam::Vec2;

use super::{Mind, is_frail, is_fresh, war};
use crate::body::Sex;
use crate::building::{Base, BuildingKind};
use crate::command::{Command, Order, Route, Source};
use crate::goods::Resource;
use crate::ids::{BaseId, PersonId, TribeId, Unit, VehicleId};
use crate::land::bearing;
use crate::people::{Person, Profession};
use crate::vehicle::{Leg, VehicleKind};
use crate::world::{CARRY_REACH, World};

/// A site with less than this is not worth a drive.
const DREGS: f32 = 20.0;
/// People a second base starts with.
const SETTLERS: usize = 9;

impl Mind {
    /// Whether the tribe lost its last truck: nothing else is bought until there is a new one,
    /// for without one it lives on what lies around the camp.
    fn is_stranded(&self, world: &World, tribe: TribeId) -> bool {
        let is_truck = |v: &crate::vehicle::Vehicle| v.kind == VehicleKind::Truck;
        self.doctrine.trucks > 0
            && !world.vehicles_of(tribe).any(is_truck)
            && world
                .bases_of(tribe)
                .flat_map(|base| world.buildings_of(base.id))
                .any(|b| b.kind == BuildingKind::Workshop && b.is_ready())
    }

    pub(super) fn train(
        &self,
        world: &World,
        tribe: TribeId,
        home: BaseId,
        orders: &mut Vec<Command>,
    ) {
        let people = world.folk(tribe).count();
        let grown = world.census(tribe).grown();
        let count = |trade: Profession| {
            world
                .folk(tribe)
                .filter(|p| p.training.map_or(p.profession, |t| t.to) == trade)
                .count()
        };
        let learning = world.folk(tribe).filter(|p| p.training.is_some()).count();
        let hands: Vec<&Person> = world
            .residents(home)
            .filter(|p| p.is_up() && p.is_grown() && p.profession == Profession::Hand)
            .filter(|p| p.training.is_none() && p.order.is_none() && !p.is_wounded())
            .collect();
        // A second base grows its own food.
        for base in world.bases_of(tribe).filter(|base| base.id != home) {
            let farmers = world
                .residents(base.id)
                .filter(|p| p.training.map_or(p.profession, |t| t.to) == Profession::Farmer);
            let hand = world
                .residents(base.id)
                .filter(|p| p.is_up() && p.is_grown())
                .find(|p| p.profession == Profession::Hand && p.training.is_none());
            if let (true, Some(hand)) = (farmers.count() < 2, hand) {
                orders.push(Command::Train {
                    people: vec![hand.id],
                    to: Profession::Farmer,
                });
            }
        }
        if learning >= 5 || hands.len() <= 5 {
            return;
        }
        let farmers = people.div_ceil(self.doctrine.mouths) + 1;
        let mut share = self.doctrine.soldiers;
        if share > 0.0 {
            // What a rich tribe has too much of, and a war that does not end, become rifles.
            let rich = world.bases[home.index()].stock[Resource::Scrap] > 150.0;
            let late = ((world.seconds() - 1200.0) / 300.0).clamp(0.0, 4.0);
            share = (share + if rich { 0.08 } else { 0.0 } + 0.04 * late).min(0.58);
        }
        let mut soldiers = (grown as f32 * share) as usize;
        if self.is_stranded(world, tribe) {
            soldiers = 0;
        }
        let drivers = self.doctrine.trucks + self.doctrine.buggies;
        let goals = [
            (Profession::Mechanic, 1),
            (Profession::Farmer, 4),
            (Profession::Driver, 1),
            (Profession::Soldier, 4.min(soldiers)),
            (Profession::Medic, 1),
            (Profession::Farmer, farmers),
            (Profession::Mechanic, 2),
            (Profession::Driver, 2),
            (Profession::Soldier, soldiers.div_ceil(2)),
            (Profession::Driver, drivers),
            (Profession::Soldier, soldiers),
            (Profession::Medic, 2),
        ];
        let short = goals
            .into_iter()
            .filter(|(trade, goal)| count(*trade) < *goal);
        for (to, _) in short {
            // Women are armed up to the doctrine's share, and none while the future hangs on them.
            let women = || {
                world
                    .folk(tribe)
                    .filter(|p| p.sex == Sex::Woman && p.is_grown())
            };
            let armed = women()
                .filter(|p| p.training.map_or(p.profession, |t| t.to) == Profession::Soldier);
            let most = self.doctrine.armed_women * women().count() as f32;
            let men_only = to == Profession::Soldier
                && (armed.count() as f32 + 1.0 > most || is_frail(world, tribe));
            let suit = |p: &Person| p.attributes.suit(to);
            let best = hands
                .iter()
                .filter(|p| p.sex == Sex::Man || !men_only && p.carrying.is_none())
                .max_by(|a, b| suit(a).total_cmp(&suit(b)).then(b.id.cmp(&a.id)));
            if let Some(best) = best {
                orders.push(Command::Train {
                    people: vec![best.id],
                    to,
                });
                return;
            }
        }
    }

    /// Builds what `home` lacks: everything at the `main` base, what people need to live at another.
    pub(super) fn build(&self, world: &World, home: BaseId, main: bool, orders: &mut Vec<Command>) {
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
        let coming = world
            .residents(home)
            .filter(|p| p.carrying.is_some())
            .count();
        let beds: usize = world.buildings_of(home).map(|b| b.kind.spec().beds).sum();
        let shelters = count(BuildingKind::Shelter) + usize::from(beds < people + coming + 3);
        let well: f32 = world
            .deposits
            .iter()
            .filter(|d| d.good == Resource::Water && d.at.distance(base.at) < CARRY_REACH)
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
            (B::GuardPost, 2.min(self.doctrine.posts)),
            (B::Storehouse, 1),
            (B::GuardPost, self.doctrine.posts),
        ];
        let modest = [
            (B::Greenhouse, 1),
            (B::Condenser, 2),
            (B::Shelter, usize::from(beds < people + coming)),
            (B::GuardPost, 1),
        ];
        let goals = if main { &goals[..] } else { &modest[..] };
        let Some((kind, _)) = goals.iter().find(|(kind, goal)| count(*kind) < *goal) else {
            return;
        };
        let kind = *kind;
        if self.is_stranded(world, base.tribe) && !matches!(kind, B::Greenhouse | B::Condenser) {
            return;
        }
        // Something is always kept back for rifles.
        if base.stock[Resource::Scrap] < kind.spec().scrap + 10.0 {
            return;
        }
        let foe = war::nearest_camp(world, base.tribe, base.at).map_or(Vec2::ZERO, |b| b.at);
        let ahead = (foe - base.at).normalize_or(Vec2::X);
        let about = match kind {
            B::GuardPost => {
                // Beside each other, the later ones farther out.
                let before = count(kind);
                let side = if before.is_multiple_of(2) { 1.0 } else { -1.0 };
                base.at + ahead * 24.0 + ahead.perp() * side * (9.0 + 9.0 * (before / 2) as f32)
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

    pub(super) fn motor_pool(
        &self,
        world: &World,
        tribe: TribeId,
        home: BaseId,
        orders: &mut Vec<Command>,
    ) {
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
        // Trucks haul once the walls of the base stand.
        let mut hauler: Option<VehicleId> = None;
        let mut hauled = Vec::new();
        for truck in of(VehicleKind::Truck) {
            if let Some((route, leg)) = truck.route {
                // Whoever looks ahead does not send an empty truck into a fight.
                if self.doctrine.weighs
                    && leg == Leg::Fetch
                    && truck.cargo.total() < 1.0
                    && let Source::Site(site) = route.from
                    && self.is_risky(world, tribe, site)
                    && truck.spot().distance(world.sites[site as usize].at) > 60.0
                {
                    orders.push(Command::Release {
                        units: vec![Unit::Vehicle(truck.id)],
                    });
                    continue;
                }
                hauler = hauler.or(Some(truck.id));
                hauled.push(route.from);
            } else if self.doctrine.trucks > 0
                && !truck.is_wanted()
                && world.seconds() > 110.0
                && let Some(from) = self.source(world, tribe, home, &hauled)
            {
                hauled.push(from);
                orders.push(Command::Haul {
                    vehicle: truck.id,
                    route: Route {
                        from,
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

    /// Whether other tribes' soldiers stand at `site` and ours do not outweigh them.
    fn is_risky(&self, world: &World, tribe: TribeId, site: u32) -> bool {
        let at = world.sites[site as usize].at;
        let ours = war::power_near(world, at, 60.0, |other| other == tribe);
        let theirs = war::power_near(world, at, 60.0, |other| world.is_hostile(tribe, other));
        theirs > 1.0 + ours
    }

    /// The contested sites worth going to from `home`, the best first.
    fn sites_for(&self, world: &World, tribe: TribeId, home: BaseId) -> Vec<u32> {
        let home = world.bases[home.index()].at;
        let mut sites: Vec<(f32, u32)> = (0..world.sites.len() as u32)
            .filter(|i| world.sites[*i as usize].is_contested())
            .filter(|i| world.left_at(*i).total() > DREGS)
            .filter(|i| !(self.doctrine.weighs && self.is_risky(world, tribe, *i)))
            .map(|i| {
                let at = world.sites[i as usize].at;
                let taken = war::nearest_camp(world, tribe, at)
                    .is_some_and(|camp| camp.at.distance(at) < CARRY_REACH);
                // What lies at another tribe's door is as good as farther away.
                (at.distance(home) + if taken { 250.0 } else { 0.0 }, i)
            })
            .collect();
        sites.sort_by(|a, b| a.0.total_cmp(&b.0));
        sites.into_iter().map(|(_, site)| site).collect()
    }

    /// Where the next truck loads: at another base that has plenty, or at the best site.
    fn source(
        &self,
        world: &World,
        tribe: TribeId,
        home: BaseId,
        hauled: &[Source],
    ) -> Option<Source> {
        let plenty = |base: &&Base| {
            let from = Source::Base(base.id);
            base.id != home
                && !hauled.contains(&from)
                && base.stock[Resource::Scrap] + base.stock[Resource::Fuel] > 120.0
        };
        if let Some(base) = world.bases_of(tribe).find(plenty) {
            return Some(Source::Base(base.id));
        }
        let sites = self.sites_for(world, tribe, home);
        sites.first().map(|site| Source::Site(*site))
    }

    /// Starts a second base at the best site and sends people there.
    pub(super) fn expand(
        &self,
        world: &World,
        tribe: TribeId,
        home: BaseId,
        orders: &mut Vec<Command>,
    ) {
        if self.doctrine.expands.is_none_or(|at| world.seconds() < at) {
            return;
        }
        let second = world.bases_of(tribe).find(|base| base.id != home);
        if let Some(second) = second {
            let there = world.residents(second.id).count();
            if there < SETTLERS && world.residents(home).count() > 2 * SETTLERS {
                let people: Vec<PersonId> = world
                    .residents(home)
                    .filter(|p| p.is_up() && p.is_grown() && !p.is_spared())
                    .filter(|p| p.profession == Profession::Hand && p.training.is_none())
                    .take(SETTLERS - there)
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
        if world.vehicles_of(tribe).any(|v| v.founding.is_some()) {
            return;
        }
        let truck = world
            .vehicles_of(tribe)
            .find(|v| v.kind == VehicleKind::Truck);
        let sites = self.sites_for(world, tribe, home);
        if world.bases[home.index()]
            .stock
            .covers(&crate::world::FOUNDING)
            && let Some(truck) = truck
            && let Some(at) = sites
                .into_iter()
                .find_map(|site| world.find_founding(world.sites[site as usize].at))
        {
            orders.push(Command::Found {
                vehicle: truck.id,
                at,
            });
        }
    }
}
