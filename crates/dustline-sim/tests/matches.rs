//! Whole matches and long stretches of them, played through commands alone.

use dustline_sim::people::{self, Cause, Fate, RETRAINING, RETRAINING_SCRAP};
use dustline_sim::replay::{Match, Record};
use dustline_sim::rival::{Doctrine, Mind};
use dustline_sim::world::Defeat;
use dustline_sim::{
    BaseId, BuildingKind, Clan, Command, Event, Order, PersonId, Profession, Refusal, Resource,
    Route, Setup, Source, TICKS_PER_SECOND, TribeId, Unit, VehicleId, VehicleKind, World,
};

const US: TribeId = TribeId(0);
const THEM: TribeId = TribeId(1);

/// A match in which nobody leads the other tribe, and `doctrine` leads the first.
fn alone(seed: u64, doctrine: Doctrine) -> World {
    let mut world = World::new(&Setup::duel(seed));
    world.tribes[0].mind = Some(Mind::new(doctrine));
    world.tribes[1].mind = None;
    world
}

/// Plays until `seconds` of the match have passed or it is over.
fn play(world: &mut World, seconds: f32) {
    while world.seconds() < seconds && !world.is_over() {
        world.tick();
    }
}

fn hands(world: &World, tribe: TribeId, count: usize) -> Vec<PersonId> {
    let hands = world
        .folk(tribe)
        .filter(|p| p.profession == Profession::Hand && p.training.is_none());
    hands.take(count).map(|p| p.id).collect()
}

fn starved(world: &World, tribe: TribeId) -> usize {
    let people = world.people.iter().filter(|p| p.tribe == tribe);
    people
        .filter(|p| p.fate == Fate::Dead(Cause::Hunger))
        .count()
}

fn far_site(world: &World) -> u32 {
    world
        .sites
        .iter()
        .position(|site| site.is_contested())
        .unwrap() as u32
}

/// A careful player beats the other tribe, and nobody got anything for free on the way.
#[test]
fn a_competent_player_wins() {
    for seed in [1, 5] {
        let mut world = World::new(&Setup::duel(seed));
        world.tribes[0].mind = Some(Mind::new(Doctrine::STEADY));
        let scrap = |world: &World| world.deposits.iter().map(|d| d.amount).sum::<f32>();
        let mut seen = world.deposits.len();
        let buried = scrap(&world);
        let mut wrecks = 0.0;
        let (mut placed, mut made, mut paid, mut come) = ([0.0; 2], 0, 0.0, 0);
        while !world.is_over() && world.seconds() < 3000.0 {
            world.tick();
            for deposit in &world.deposits[seen..] {
                wrecks += deposit.full;
            }
            seen = world.deposits.len();
            for event in world.take_events() {
                match event {
                    Event::Placed(id) => {
                        let building = &world.buildings[id.index()];
                        placed[building.tribe.index()] += building.kind.spec().scrap;
                    }
                    Event::Made(id) => {
                        let vehicle = &world.vehicles[id.index()];
                        made += 1;
                        paid += world.price(vehicle.tribe, vehicle.kind)[Resource::Scrap];
                    }
                    Event::Joined(_) | Event::Born(_) => come += 1,
                    _ => {}
                }
            }
            for base in &world.bases {
                for good in Resource::ALL {
                    assert!(base.stock[good] >= 0.0, "debts at {:?}", base.id);
                }
            }
        }
        assert_eq!(world.winner, Some(US), "seed {seed}");
        assert!(world.tribes[1].defeat.is_some());
        // Both tribes paid for what they built with what they started with or dug out.
        let dug = buried + wrecks - scrap(&world);
        let spent = placed[0] + placed[1] + paid;
        let clans = [Clan::Lanternfolk, Clan::Rustmarch];
        let brought = clans.map(|clan| clan.ways().supplies[Resource::Scrap]);
        assert!(spent <= brought[0] + brought[1] + dug, "seed {seed}");
        let all = world.people.len();
        assert_eq!(all, 2 * 30 + come, "people from nowhere");
        assert_eq!(world.vehicles.len(), 4 + made, "vehicles from nowhere");
    }
}

#[test]
fn an_idle_player_is_defeated() {
    for seed in [1, 3] {
        let mut world = World::new(&Setup::duel(seed));
        play(&mut world, 2400.0);
        assert_eq!(world.winner, Some(THEM), "seed {seed}");
        assert!(world.tribes[0].defeat.is_some());
        assert!(world.seconds() > 300.0, "no time to find out how to play");
    }
}

/// The same seed and commands give the same match, also through a written record.
#[test]
fn a_record_replays_the_same_match() {
    let mut played = Match::new(&Setup::duel(11));
    // The player's commands come from outside here, as a person's do.
    let mut mind = Mind::new(Doctrine::STEADY);
    let mut hashes = Vec::new();
    for tick in 0..TICKS_PER_SECOND * 420 {
        if tick % 30 == 0 {
            for command in mind.think(&played.world, US) {
                let _ = played.apply(US, command);
            }
        }
        played.world.tick();
        hashes.push(played.world.hash());
    }
    let written = serde_json::to_string(&played.record()).unwrap();
    let record: Record = serde_json::from_str(&written).unwrap();
    assert!(record.commands.len() > 30);
    let again = Match::resume(record.clone()).unwrap();
    assert_eq!(again.world.hash(), *hashes.last().unwrap());

    let half = Record {
        ticks: 2000,
        commands: record
            .commands
            .iter()
            .filter(|(tick, ..)| *tick < 2000)
            .cloned()
            .collect(),
        ..record
    };
    let half = Match::resume(half).unwrap();
    assert_eq!(half.world.hash(), hashes[1999]);
    assert_ne!(
        World::new(&Setup::duel(11)).hash(),
        World::new(&Setup::duel(12)).hash()
    );
}

#[test]
fn a_tribe_without_farmers_starves_and_one_with_farmers_does_not() {
    let play_with = |farmers: usize| {
        let mut world = World::new(&Setup::duel(4));
        world.tribes[1].mind = None;
        let base = BaseId(0);
        let greenhouses = vec![BuildingKind::Greenhouse; farmers.div_ceil(3)];
        for kind in greenhouses.into_iter().chain([BuildingKind::Condenser]) {
            let at = world.find_place(base, kind, world.bases[0].at).unwrap();
            let build = Command::Build {
                base,
                kind,
                at,
                yaw: 0.0,
            };
            world.apply(US, &build).unwrap();
        }
        if farmers > 0 {
            let people = hands(&world, US, farmers);
            let to = Profession::Farmer;
            world.apply(US, &Command::Train { people, to }).unwrap();
        }
        play(&mut world, 900.0);
        world
    };
    let without = play_with(0);
    assert_eq!(without.bases[0].stock[Resource::Food], 0.0);
    let tribe = &without.tribes[0];
    assert!(
        tribe.dead + tribe.left >= 12,
        "{} dead, {} left",
        tribe.dead,
        tribe.left
    );
    let weak = without
        .folk(US)
        .filter(|p| p.hunger >= 1.0 && p.health < 90.0);
    assert_eq!(weak.count(), without.folk(US).count(), "somebody is fed");
    let with = play_with(6);
    assert_eq!(starved(&with, US), 0);
    assert!(with.folk(US).count() >= 28);
    assert!(with.bases[0].stock[Resource::Food] > 20.0);
}

#[test]
fn the_near_site_runs_dry_and_a_route_keeps_the_base_supplied() {
    let haul = |trucks| {
        let mut world = alone(
            3,
            Doctrine {
                trucks,
                ..Doctrine::PEACEFUL
            },
        );
        play(&mut world, 1300.0);
        let near = |good| {
            let near = world.deposits.iter().filter(|d| d.site == Some(0));
            near.filter(|d| d.good == good)
                .map(|d| d.amount)
                .sum::<f32>()
        };
        assert_eq!(near(Resource::Scrap), 0.0, "scrap is left beside the base");
        assert_eq!(near(Resource::Fuel), 0.0, "fuel is left beside the base");
        let delivered: f32 = world.vehicles_of(US).map(|v| v.delivered).sum();
        let stock = world.bases[0].stock;
        (delivered, stock[Resource::Fuel] + stock[Resource::Scrap])
    };
    let (delivered, supplied) = haul(1);
    let (nothing, poor) = haul(0);
    assert_eq!(nothing, 0.0);
    assert!(delivered > 300.0, "{delivered}");
    assert!(supplied > poor + 150.0, "{supplied} against {poor}");
}

#[test]
fn a_raid_on_an_unescorted_hauler_all_but_stops_the_deliveries() {
    let haul = |seed: u64, raided: bool| {
        let mut world = alone(seed, Doctrine::PEACEFUL);
        let far = world.sites[far_site(&world) as usize].at;
        let raiders = hands(&world, THEM, 6);
        if raided {
            let to = Profession::Soldier;
            let people = raiders.clone();
            world.apply(THEM, &Command::Train { people, to }).unwrap();
        }
        play(&mut world, 190.0);
        if raided {
            let order = Order::Go {
                to: far,
                engage: true,
            };
            let units = raiders.into_iter().map(Unit::Person).collect();
            world.apply(THEM, &Command::Order { units, order }).unwrap();
        }
        play(&mut world, 420.0);
        let truck = world.vehicles[0].clone();
        assert_eq!(truck.kind, VehicleKind::Truck);
        while raided && seed == 4 && world.seconds() < 840.0 {
            let t = world.seconds() + 10.0;
            play(&mut world, t);
            let v = &world.vehicles[0];
            let v2 = glam::Vec2::new(v.at.x, v.at.z);
            eprintln!(
                "{t} truck {:.0} from site, health {:.0} driver {:?} got {:.0} | {:?}",
                v2.distance(far),
                v.health,
                v.driver
                    .map(|d| (d.0, world.people[d.index()].health as i32)),
                v.delivered,
                (0..world.people.len())
                    .filter(|i| world.people[*i].tribe == THEM
                        && world.people[*i].profession == Profession::Soldier)
                    .map(|i| {
                        let p = &world.people[i];
                        (
                            p.spot().distance(far) as i32,
                            p.is_up(),
                            p.thirst,
                            p.rations,
                            format!("{:?}", p.task).chars().take(3).collect::<String>(),
                        )
                    })
                    .collect::<Vec<_>>()
            );
        }
        play(&mut world, 840.0);
        eprintln!(
            "{seed} {raided} gone {} {} delivered {}",
            truck.gone,
            world.vehicles[0].gone,
            world.vehicles[0].delivered - truck.delivered
        );
        (truck.gone, world.vehicles[0].delivered - truck.delivered)
    };
    let (mut before, mut after) = (0.0, 0.0);
    for seed in 3..=8 {
        let (gone, usual) = haul(seed, false);
        assert!(!gone && usual > 50.0, "seed {seed}: {usual}");
        // Wrecked, or left standing where its driver died; a single load may slip through.
        let (_, delivered) = haul(seed, true);
        assert!(
            delivered < 6.6 * usual,
            "seed {seed}: {delivered} of {usual}"
        );
        before += usual;
        after += delivered;
    }
    assert!(after < 0.3 * before, "{after} of {before}");
}

#[test]
fn a_second_profession_costs_what_the_rules_say() {
    let mut world = World::new(&Setup::duel(8));
    world.tribes[1].mind = None;
    let person = hands(&world, US, 1);
    let id = person[0];
    let learn = |world: &mut World, to| {
        let terms = world.terms(id, to);
        let before = world.bases[0].stock[Resource::Scrap];
        let people = vec![id];
        world.apply(US, &Command::Train { people, to }).unwrap();
        assert_eq!(before - world.bases[0].stock[Resource::Scrap], terms.scrap);
        let at_least = world.seconds() + terms.seconds;
        while world.people[id.index()].training.is_some() && world.seconds() < 900.0 {
            world.tick();
        }
        assert!(world.seconds() >= at_least - 0.1, "trained too fast");
        assert_eq!(world.people[id.index()].profession, to);
        terms
    };
    let first = learn(&mut world, Profession::Farmer);
    assert_eq!(
        first,
        people::terms(Profession::Hand, 0.0, Profession::Farmer)
    );
    assert_eq!(first.lost_skill, 0.0);
    let farmed = world.people[id.index()].skill;
    let second = learn(&mut world, Profession::Mechanic);
    let fresh = people::terms(Profession::Hand, 0.0, Profession::Mechanic);
    assert_eq!(second.seconds, fresh.seconds * RETRAINING);
    assert_eq!(second.scrap, fresh.scrap + RETRAINING_SCRAP);
    assert!(second.lost_skill >= farmed);
    let person = &world.people[id.index()];
    assert_eq!(person.skill, world.ways(US).trained);
    assert!(person.regret > 0.0, "nobody gives a trade up gladly");
}

/// The other answer to a dry site: a second base beside the far one, which feeds itself from it.
#[test]
fn a_truck_founds_a_second_base_that_lives_off_the_far_site() {
    let mut world = alone(
        2,
        Doctrine {
            trucks: 0,
            ..Doctrine::PEACEFUL
        },
    );
    play(&mut world, 240.0);
    let far = far_site(&world);
    let at = world
        .find_founding(US, world.sites[far as usize].at)
        .unwrap();
    let vehicle = VehicleId(0);
    let refused = world.apply(
        US,
        &Command::Found {
            vehicle,
            at: world.bases[0].at,
        },
    );
    assert_eq!(refused, Err(Refusal::TooNear));
    // Nothing more is built until the scrap for a new camp is together.
    world.tribes[0].mind = None;
    let (needs, _) = world.ways(US).founding.unwrap();
    while !world.bases[0].stock.covers(&needs) && world.seconds() < 600.0 {
        world.tick();
    }
    world.apply(US, &Command::Found { vehicle, at }).unwrap();
    while world.bases_of(US).count() < 2 && world.seconds() < 900.0 {
        world.tick();
    }
    let second = world.bases_of(US).nth(1).expect("no second base").id;
    let people = hands(&world, US, 9);
    world
        .apply(
            US,
            &Command::Settle {
                people,
                base: second,
            },
        )
        .unwrap();
    let scrap = |world: &World| {
        let piles = world.deposits.iter().filter(|d| d.site == Some(far));
        piles.map(|d| d.amount).sum::<f32>()
    };
    let before = scrap(&world);
    let until = world.seconds() + 260.0;
    play(&mut world, until);
    let there = world.residents(second).count();
    assert!(there >= 9, "{there} live there");
    assert!(scrap(&world) < before - 60.0, "nobody gathers there");
    assert!(world.bases[second.index()].stock[Resource::Scrap] > 20.0);
    // The first base's truck can now haul from the second.
    let route = Route {
        from: Source::Base(second),
        to: BaseId(0),
        good: Some(Resource::Scrap),
    };
    world.apply(US, &Command::Haul { vehicle, route }).unwrap();
    let until = world.seconds() + 240.0;
    play(&mut world, until);
    assert!(world.vehicles[0].delivered > 0.0);
}

#[test]
fn a_medic_saves_who_would_bleed_to_death() {
    let fight = |medics: usize| {
        let mut world = World::new(&Setup::duel(9));
        world.tribes[1].mind = None;
        for person in &mut world.people {
            person.profession = Profession::Hand;
        }
        let base = BaseId(0);
        let kind = BuildingKind::Infirmary;
        let at = world.find_place(base, kind, world.bases[0].at).unwrap();
        let build = Command::Build {
            base,
            kind,
            at,
            yaw: 0.0,
        };
        world.apply(US, &build).unwrap();
        if medics > 0 {
            let people = hands(&world, US, medics);
            let to = Profession::Medic;
            world.apply(US, &Command::Train { people, to }).unwrap();
        }
        play(&mut world, 130.0);
        // Four of us have an accident beside the camp.
        let hurt: Vec<PersonId> = world
            .folk(US)
            .filter(|p| p.is_outside() && p.profession == Profession::Hand)
            .take(4)
            .map(|p| p.id)
            .collect();
        for id in &hurt {
            let person = &mut world.people[id.index()];
            person.health = 1.0;
            person.down = Some(dustline_sim::combat::BLEEDING);
        }
        play(&mut world, 300.0);
        hurt.iter()
            .filter(|id| world.people[id.index()].is_here())
            .count()
    };
    assert_eq!(fight(0), 0);
    assert!(fight(3) >= 3);
}

/// Neglected people leave: without beds, food and water a tribe falls apart by itself.
#[test]
fn a_neglected_tribe_loses_its_people() {
    let mut world = World::new(&Setup::duel(10));
    world.tribes[1].mind = None;
    play(&mut world, 3000.0);
    assert!(world.is_over(), "somebody still lives in the ruins");
    let tribe = &world.tribes[0];
    assert!(tribe.left > 0, "nobody left, {} died", tribe.dead);
    assert!(matches!(tribe.defeat, Some(Defeat::Deserted) | None));
}

/// Buildings that go up around a parked truck do not hold it for good.
#[test]
fn trucks_keep_hauling_while_the_base_grows() {
    for seed in 1..=8 {
        let mut world = alone(seed, Doctrine::PEACEFUL);
        play(&mut world, 330.0);
        for until in [480.0, 630.0] {
            let before = world.vehicles[0].delivered;
            play(&mut world, until);
            let hauled = world.vehicles[0].delivered - before;
            assert!(hauled > 30.0, "seed {seed}: {hauled} until {until}");
        }
    }
}

/// Whatever lies beside a truck, in the middle of the circle it can drive, it gets there: it once
/// drove around such a corner until its tank was empty.
#[test]
fn a_truck_never_circles_a_corner_forever() {
    let world = World::new(&Setup::duel(1));
    let truck = &world.vehicles[0];
    for step in 0..36 {
        for distance in [3.0, 5.5, 7.0, 11.0] {
            let mut truck = truck.clone();
            let mut at = truck.spot();
            let corner = at + dustline_sim::land::heading(step as f32 * 0.1745) * distance;
            truck.speed = 6.0;
            let mut seconds = 0.0;
            while at.distance(corner) > 3.85 && seconds < 30.0 {
                truck.steer(Some((corner, false)), 0.0, 0.05);
                at += truck.stride(0.05);
                truck.at = glam::Vec3::new(at.x, truck.at.y, at.y);
                seconds += 0.05;
            }
            assert!(seconds < 30.0, "{step} at {distance} m");
        }
    }
}
