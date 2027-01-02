//! What sets the five peoples apart: what only each has, what it pays, and that the rules are the
//! same for whoever leads it.

use dustline_sim::combat::RIFLE;
use dustline_sim::family::GROWN;
use dustline_sim::people::{DAY, TAUGHT_YOUNG};
use dustline_sim::replay::Match;
use dustline_sim::rival::{Doctrine, Mind};
use dustline_sim::world::WELL;
use dustline_sim::{
    BaseId, BuildingKind, Clan, Command, Event, FogOfWar, Order, PersonId, Profession, Refusal,
    Resource, Setup, Sex, Target, TribeId, Unit, VehicleKind, World,
};
use glam::Vec2;

const US: TribeId = TribeId(0);
const THEM: TribeId = TribeId(1);
const HOME: BaseId = BaseId(0);

/// `clan` against a tribe nobody leads.
fn quiet(clan: Clan) -> World {
    let other = Clan::ALL.into_iter().find(|other| *other != clan).unwrap();
    let mut world = World::new(&Setup::between(3, clan, other).under(FogOfWar::Off).alone());
    world.tribes[1].mind = None;
    world
}

fn play(world: &mut World, seconds: f32) {
    let until = world.seconds() + seconds;
    while world.seconds() < until && !world.is_over() {
        for good in [Resource::Food, Resource::Water] {
            world.bases[0].stock[good] = world.bases[0].stock[good].max(60.0);
        }
        world.tick();
    }
}

fn build(world: &mut World, kind: BuildingKind) -> Result<(), Refusal> {
    world.bases[0].stock[Resource::Scrap] = 150.0;
    let at = world.find_place(HOME, kind, world.bases[0].at).unwrap();
    let (base, yaw) = (HOME, 0.0);
    let command = Command::Build {
        base,
        kind,
        at,
        yaw,
    };
    world.apply(US, &command)?;
    let building = world.buildings.last_mut().unwrap();
    building.built = 1.0;
    building.health = kind.spec().toughness;
    Ok(())
}

fn learn(world: &mut World, who: PersonId, to: Profession) -> Result<(), Refusal> {
    let people = vec![who];
    world.apply(US, &Command::Train { people, to }).map(|_| ())
}

/// Every clan begins as its ways say, and builds and makes what is its own and nobody else's.
#[test]
fn each_begins_its_own_way_and_builds_its_own() {
    for clan in Clan::ALL {
        let mut world = quiet(clan);
        let ways = clan.ways();
        assert_eq!(world.folk(US).count(), ways.founders);
        assert_eq!(world.bases[0].stock, ways.supplies);
        let brought: Vec<VehicleKind> = world.vehicles_of(US).map(|v| v.kind).collect();
        assert_eq!(brought, ways.vehicles);
        for trade in ways.skilled {
            let first = world.folk(US).find(|p| p.profession == *trade);
            let first = first.unwrap_or_else(|| panic!("{clan:?} has no {trade:?}"));
            assert_eq!(first.skill, ways.trained);
        }
        for other in Clan::ALL {
            if let Some(kind) = other.own_building() {
                let built = build(&mut world, kind);
                let ours = if other == clan {
                    Ok(())
                } else {
                    Err(Refusal::NotOurs)
                };
                assert_eq!(built, ours, "{clan:?} and the {kind:?}");
            }
        }
        build(&mut world, BuildingKind::Workshop).unwrap();
        let workshop = world.buildings.last().unwrap().id;
        for kind in VehicleKind::ALL {
            world.bases[0].stock[Resource::Scrap] = 150.0;
            world.bases[0].stock[Resource::Fuel] = 90.0;
            let made = world.apply(US, &Command::Make { workshop, kind });
            if kind.owner().is_some_and(|owner| owner != clan) {
                assert_eq!(made, Err(Refusal::NotOurs), "{clan:?} and the {kind:?}");
            } else {
                let paid = 150.0 - world.bases[0].stock[Resource::Scrap];
                assert_eq!(paid, kind.build().scrap * ways.vehicle_scrap);
                world.buildings[workshop.index()].making = None;
            }
        }
    }
}

#[test]
fn lanternfolk_teach_their_young() {
    let mut world = quiet(Clan::Lanternfolk);
    let child = PersonId(20);
    world.people[child.index()].years = GROWN - 5.0;
    let to = Profession::Mechanic;
    assert_eq!(learn(&mut world, child, to), Err(Refusal::NobodyFree));
    build(&mut world, BuildingKind::LanternHouse).unwrap();
    learn(&mut world, child, to).unwrap();
    play(&mut world, 80.0);
    let person = &world.people[child.index()];
    assert!(!person.is_grown(), "grown up too soon");
    assert_eq!(person.profession, Profession::Hand);
    while !world.people[child.index()].is_grown() && world.seconds() < 900.0 {
        play(&mut world, 5.0);
    }
    play(&mut world, 60.0);
    let person = &world.people[child.index()];
    assert_eq!(person.profession, to);
    assert!(person.skill >= TAUGHT_YOUNG, "{}", person.skill);
}

#[test]
fn a_well_draws_water_until_the_ground_is_empty() {
    let mut world = quiet(Clan::Thornwell);
    build(&mut world, BuildingKind::DeepWell).unwrap();
    assert_eq!(
        build(&mut world, BuildingKind::DeepWell),
        Err(Refusal::OnlyOne)
    );
    let before = world.tribes[0].groundwater;
    world.moisture = 0.0;
    play(&mut world, DAY / 2.0);
    let drawn = before - world.tribes[0].groundwater;
    assert!((drawn - WELL / 2.0).abs() < 0.5, "{drawn}");
    world.tribes[0].groundwater = 1.0;
    play(&mut world, 30.0);
    assert_eq!(world.tribes[0].groundwater, 0.0);
}

/// Where only men bear arms, women learn everything else, and no second camp is founded.
#[test]
fn thornwell_keeps_its_customs() {
    let mut world = quiet(Clan::Thornwell);
    let one = |world: &World, sex| {
        let all = world.folk(US).filter(|p| p.sex == sex);
        all.map(|p| p.id)
            .find(|id| world.people[id.index()].profession == Profession::Hand)
    };
    let (woman, man) = (one(&world, Sex::Woman), one(&world, Sex::Man));
    let (woman, man) = (woman.unwrap(), man.unwrap());
    let refused = learn(&mut world, woman, Profession::Soldier);
    assert_eq!(refused, Err(Refusal::NotOurWay));
    learn(&mut world, man, Profession::Soldier).unwrap();
    learn(&mut world, woman, Profession::Driver).unwrap();
    assert_eq!(
        world.check_founding(US, world.sites[2].at),
        Err(Refusal::NotOurWay)
    );
}

#[test]
fn a_wain_draws_water_for_its_camp() {
    let water = |clan: Clan| {
        let mut world = quiet(clan);
        for person in &mut world.people {
            person.thirst = 0.0;
        }
        let before = world.moisture;
        for _ in 0..400 {
            world.tick();
        }
        before - world.moisture
    };
    assert!(water(Clan::Saltwalkers) > 0.5);
    assert_eq!(water(Clan::Kestrels), 0.0);
}

/// From an eyrie a soldier shoots farther than from a guard post, and the gun of a ram breaks walls.
#[test]
fn an_eyrie_reaches_far_and_a_ram_breaks_walls() {
    let reach = |clan: Clan, kind: BuildingKind| {
        let mut world = quiet(clan);
        build(&mut world, kind).unwrap();
        let post = world.buildings.last().unwrap().at;
        let guard = world.recruit(US, HOME, post + Vec2::X * 2.0);
        world.people[guard.index()].profession = Profession::Soldier;
        play(&mut world, 25.0);
        world.weapon(&world.people[guard.index()]).range
    };
    let post = reach(Clan::Lanternfolk, BuildingKind::GuardPost);
    let eyrie = reach(Clan::Kestrels, BuildingKind::Eyrie);
    assert!(post > RIFLE.range && eyrie > post + 6.0, "{eyrie}, {post}");

    let broken = |kind: VehicleKind| {
        let mut world = quiet(Clan::Rustmarch);
        let camp = world.bases[1].camp;
        let gun = world.vehicles_of(US).find(|v| v.kind.build().gun.is_some());
        let gun = gun.unwrap().id;
        let vehicle = &mut world.vehicles[gun.index()];
        vehicle.kind = kind;
        let at = vehicle.spot();
        // A gunner; their driver comes by itself.
        let gunner = world.recruit(US, HOME, at + Vec2::X * 3.0);
        world.people[gunner.index()].profession = Profession::Soldier;
        let people = vec![gunner];
        let board = Command::Board {
            people,
            vehicle: gun,
        };
        world.apply(US, &board).unwrap();
        play(&mut world, 6.0);
        let attack = Command::Order {
            units: vec![Unit::Vehicle(gun)],
            order: Order::Attack {
                target: Target::Building(camp),
            },
        };
        world.apply(US, &attack).unwrap();
        // It drives there first.
        let whole = world.buildings[camp.index()].health;
        while world.buildings[camp.index()].health >= whole && world.seconds() < 200.0 {
            play(&mut world, 0.5);
        }
        let before = world.buildings[camp.index()].health;
        play(&mut world, 8.0);
        before - world.buildings[camp.index()].health
    };
    let (buggy, ram) = (broken(VehicleKind::Buggy), broken(VehicleKind::Ram));
    assert!(ram > 2.0 * buggy && buggy > 0.0, "{ram} against {buggy}");
}

/// A leader of each clan uses what only its people have, whatever its level, and pays for all of it.
#[test]
fn every_leader_uses_what_only_its_people_have() {
    std::thread::scope(|scope| {
        for clan in Clan::ALL {
            for doctrine in [Doctrine::DRIFTERS, Doctrine::RAIDERS, Doctrine::WARLORDS] {
                scope.spawn(move || {
                    let mut world = quiet(clan);
                    // It arms, but wins no match before it has built anything.
                    world.tribes[0].mind = Some(Mind::new(Doctrine {
                        raids: None,
                        strike_size: usize::MAX,
                        ..doctrine
                    }));
                    let has = |world: &World| {
                        world.buildings.iter().any(|b| b.kind.owner() == Some(clan))
                            || world.vehicles.iter().any(|v| v.kind.owner() == Some(clan))
                    };
                    while !has(&world) && world.seconds() < 1200.0 && !world.is_over() {
                        world.tick();
                    }
                    assert!(has(&world), "{clan:?} after {} s", world.seconds());
                });
            }
        }
    });
}

/// Two escorts that wait between two houses once kept every truck of theirs at home for good.
#[test]
fn trucks_get_past_their_own_escorts() {
    let mut world = World::new(&Setup::between(5, Clan::Rustmarch, Clan::Saltwalkers));
    // Or it would take their camp before the trucks have gone twice.
    world.tribes[0].mind = Some(Mind::new(Doctrine {
        strike_size: usize::MAX,
        ..Doctrine::STEADY
    }));
    world.tribes[1].mind = Some(Mind::new(Doctrine::PEACEFUL));
    let mut brought = 0;
    while world.seconds() < 1100.0 && !world.is_over() {
        world.tick();
        for event in world.take_events() {
            let ours =
                matches!(event, Event::Delivered(id) if world.vehicles[id.index()].tribe == US);
            brought += u32::from(ours && world.seconds() > 400.0);
        }
    }
    assert!(brought >= 4, "{brought} loads in {} s", world.seconds());
}

/// A save in which a tribe is another people than it began as does not belong here.
#[test]
fn a_save_keeps_who_is_who() {
    let game = Match::new(&Setup::between(2, Clan::Kestrels, Clan::Thornwell));
    let saved = game.save().unwrap();
    let loaded = Match::load(&saved).unwrap();
    assert_eq!(loaded.world.clan(US), Clan::Kestrels);
    assert_eq!(loaded.world.clan(THEM), Clan::Thornwell);
}

/// Guards stay on their post when enemies come, and shoot from up there.
#[test]
fn a_guard_holds_the_post() {
    let mut world = quiet(Clan::Kestrels);
    build(&mut world, BuildingKind::Eyrie).unwrap();
    let post = world.buildings.last().unwrap().at;
    let guard = world.recruit(US, HOME, post + Vec2::X * 2.0);
    world.people[guard.index()].profession = Profession::Soldier;
    play(&mut world, 25.0);
    let raider = world.recruit(TribeId(1), world.bases[1].id, post + Vec2::X * 38.0);
    world.people[raider.index()].profession = Profession::Soldier;
    let mut shot = false;
    for _ in 0..40 {
        play(&mut world, 0.25);
        let guard = &world.people[guard.index()];
        assert_eq!(world.post_of(guard), Some(BuildingKind::Eyrie));
        shot |= guard.aim.is_some();
    }
    assert!(shot, "nobody shot from it");
}
