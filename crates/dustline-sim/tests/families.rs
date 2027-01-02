//! How a tribe goes on, and how it ends when it cannot.

use dustline_sim::family::{
    self, BIRTH_RISKS, Carrying, FADING, GROWN, Hindrance, PREGNANCY, YEAR,
};
use dustline_sim::people::Fate;
use dustline_sim::rival::{Doctrine, Mind};
use dustline_sim::world::Defeat;
use dustline_sim::{
    Attribute, Attributes, BaseId, BuildingId, BuildingKind, Command, Event, FogOfWar, Gift, Order,
    PersonId, Profession, Refusal, Resource, Setup, Sex, Target, Task, TribeId, Unit, World,
};

const US: TribeId = TribeId(0);
const THEM: TribeId = TribeId(1);
const HOME: BaseId = BaseId(0);

/// A match in which nobody leads anybody and everybody is seen.
fn quiet(seed: u64) -> World {
    let mut world = World::new(&Setup::duel(seed).under(FogOfWar::Off).alone());
    world.tribes[1].mind = None;
    // Nobody has learned anything yet.
    for person in &mut world.people {
        person.profession = Profession::Hand;
    }
    world
}

/// Whatever the rules ask for is there: food, water and beds.
fn plenty(world: &mut World) {
    for base in &mut world.bases {
        base.stock[Resource::Food] = 200.0;
        base.stock[Resource::Water] = 200.0;
    }
}

fn shelters(world: &mut World, count: usize) {
    for _ in 0..count {
        world.bases[0].stock[Resource::Scrap] = 100.0;
        let kind = BuildingKind::Shelter;
        let at = world.find_place(HOME, kind, world.bases[0].at).unwrap();
        let build = Command::Build {
            base: HOME,
            kind,
            at,
            yaw: 0.0,
        };
        world.apply(US, &build).unwrap();
        let building = world.buildings.last_mut().unwrap();
        building.built = 1.0;
        building.health = kind.spec().toughness;
    }
}

/// Plays `seconds`, with full stores if `fed`, and returns what happened.
fn play(world: &mut World, seconds: f32, fed: bool) -> Vec<Event> {
    let until = world.seconds() + seconds;
    let mut all = Vec::new();
    while world.seconds() < until && !world.is_over() {
        if fed && world.tick.is_multiple_of(100) {
            plenty(world);
        }
        world.tick();
        all.extend(world.take_events());
    }
    all
}

/// How many children were born to our tribe.
fn births(world: &World, events: &[Event]) -> usize {
    let ours = |id: &PersonId| world.people[id.index()].tribe == US;
    let born = events
        .iter()
        .filter(|e| matches!(e, Event::Born(id) if ours(id)));
    born.count()
}

/// Lets only those stay who are of `sex`, and nobody expect a child.
fn only(world: &mut World, tribe: TribeId, sex: Sex) {
    for person in world.people.iter_mut().filter(|p| p.tribe == tribe) {
        person.sex = sex;
        person.partner = None;
        person.carrying = None;
    }
}

#[test]
fn a_tribe_of_one_sex_has_no_children_and_is_told_so_before_it_ends() {
    for (sex, why) in [
        (Sex::Woman, Hindrance::NoMen),
        (Sex::Man, Hindrance::NoWomen),
    ] {
        let mut world = quiet(3);
        shelters(&mut world, 4);
        only(&mut world, US, sex);
        let events = play(&mut world, FADING - 20.0, true);
        assert_eq!(births(&world, &events), 0);
        assert_eq!(world.hindrance(HOME), Some(why));
        assert!(!world.census(US).has_future());
        assert!(world.tribes[0].fading > FADING - 30.0);
        assert_eq!(world.tribes[0].defeat, None);
        play(&mut world, 40.0, true);
        assert_eq!(world.tribes[0].defeat, Some(Defeat::Childless));
        assert_eq!(world.winner, Some(THEM));
    }
}

#[test]
fn children_come_while_there_is_enough_and_stop_when_there_is_not() {
    let born = |spoil: fn(&mut World), fed: bool| {
        let mut world = quiet(4);
        for person in &mut world.people {
            person.carrying = None;
        }
        shelters(&mut world, 5);
        plenty(&mut world);
        spoil(&mut world);
        let conceived = |world: &World| world.census(US).expecting;
        let mut most = 0;
        for _ in 0..12 {
            play(&mut world, 10.0, fed);
            most = most.max(conceived(&world));
        }
        most
    };
    assert!(born(|_| {}, true) >= 3);
    let hungry = |world: &mut World| world.bases[0].stock[Resource::Food] = 10.0;
    assert_eq!(born(hungry, false), 0);
    let wait = |world: &mut World| {
        let command = Command::Children { welcome: false };
        world.apply(US, &command).unwrap();
    };
    assert_eq!(born(wait, true), 0);
    let homeless = |world: &mut World| {
        for building in world.buildings.iter_mut().skip(2) {
            building.built = 0.5;
        }
        for person in &mut world.people {
            person.profession = Profession::Soldier;
        }
    };
    assert_eq!(born(homeless, true), 0);
}

#[test]
fn a_child_grows_up_and_learns_a_profession() {
    let mut world = quiet(6);
    shelters(&mut world, 5);
    let events = play(&mut world, PREGNANCY, true);
    let child = events.iter().find_map(|e| match e {
        Event::Born(id) if world.people[id.index()].tribe == US => Some(*id),
        _ => None,
    });
    let child = child.expect("nobody was born");
    let teach = Command::Train {
        people: vec![child],
        to: Profession::Medic,
    };
    assert_eq!(world.apply(US, &teach), Err(Refusal::NobodyFree));
    let parents = world.people[child.index()].parents.unwrap();
    assert_eq!(world.people[parents[0].index()].sex, Sex::Woman);
    let events = play(&mut world, GROWN * YEAR + 1.0, true);
    assert!(events.contains(&Event::Grown(child)));
    // Perhaps asleep on the day.
    let up = |world: &World| world.people[child.index()].is_outside();
    for _ in 0..60 {
        if !up(&world) {
            play(&mut world, 1.0, true);
        }
    }
    let grown = &world.people[child.index()];
    assert!(grown.is_here() && grown.is_grown() && grown.is_outside());
    world.apply(US, &teach).unwrap();
    play(&mut world, 120.0, true);
    assert_eq!(world.people[child.index()].profession, Profession::Medic);
}

/// Medics and an infirmary make a birth safer, and it happens as often as the risk says.
#[test]
fn births_are_safer_with_help() {
    let bad = |help: bool| {
        let (mut bad, mut all) = (0, 0);
        for seed in 0..12 {
            let mut world = quiet(seed);
            shelters(&mut world, 1);
            if help {
                let infirmary = world.buildings.last_mut().unwrap();
                infirmary.kind = BuildingKind::Infirmary;
                world.people[1].profession = Profession::Nurse;
                world.people[3].profession = Profession::Nurse;
            }
            for i in 0..world.people.len() {
                let person = &mut world.people[i];
                if person.sex == Sex::Woman && person.tribe == US {
                    person.carrying = Some(Carrying {
                        done: 0.98,
                        father: PersonId(1),
                    });
                }
            }
            for event in play(&mut world, 12.0, true) {
                bad += usize::from(
                    matches!(event, Event::HardBirth(id) if world.people[id.index()].tribe == US),
                );
                all += usize::from(
                    matches!(event, Event::Born(id) | Event::Stillborn(id) if world.people[id.index()].tribe == US),
                );
            }
        }
        bad as f32 / all as f32
    };
    let alone = bad(false);
    assert!((alone - BIRTH_RISKS[0]).abs() < 0.05, "{alone}");
    assert!(bad(true) < 0.5 * alone);
}

/// A child is no target: not to be ordered, not to be picked, not to be hurt.
#[test]
fn nobody_attacks_a_child() {
    let mut world = quiet(2);
    let theirs = world.folk(THEM).next().unwrap().id;
    let child = &mut world.people[theirs.index()];
    child.years = 9.0;
    let at = child.spot();
    let ours = world.recruit(US, HOME, at + glam::Vec2::X * 4.0);
    world.people[ours.index()].profession = Profession::Soldier;
    let attack = Command::Order {
        units: vec![Unit::Person(ours)],
        order: Order::Attack {
            target: Target::Person(theirs),
        },
    };
    assert_eq!(world.apply(US, &attack), Err(Refusal::AChild));
    assert_eq!(world.target_spot(Target::Person(theirs)), None);
    // Everybody else of the tribe is a child too: the soldier finds nobody to shoot at.
    for person in world.people.iter_mut().filter(|p| p.tribe == THEM) {
        person.years = 9.0;
        person.carrying = None;
    }
    for _ in 0..200 {
        world.tick();
        let aim = world.people[ours.index()].aim;
        assert!(!matches!(aim, Some(Target::Person(_))), "{aim:?}");
    }
}

/// Of a tribe whose camp is torn down the children go with the victor, and the grown only with one who
/// gave quarter.
#[test]
fn the_victor_takes_in_who_was_spared() {
    for quarter in [true, false] {
        let mut world = quiet(2);
        world
            .apply(US, &Command::Quarter { give: quarter })
            .unwrap();
        let children: Vec<PersonId> = world.folk(THEM).take(5).map(|p| p.id).collect();
        for id in &children {
            world.people[id.index()].years = 8.0;
        }
        world.tribes[1].struck_by = Some(US);
        // A third tribe would go on; with two the match ends here.
        let camp = world.bases[1].camp;
        world.buildings[camp.index()].health = 0.4;
        let gunner = world.recruit(US, HOME, world.bases[1].at + glam::Vec2::new(16.0, 0.0));
        world.people[gunner.index()].profession = Profession::Soldier;
        let attack = Command::Order {
            units: vec![Unit::Person(gunner)],
            order: Order::Attack {
                target: Target::Building(camp),
            },
        };
        world.apply(US, &attack).unwrap();
        play(&mut world, 30.0, true);
        assert_eq!(world.tribes[1].defeat, Some(Defeat::Destroyed));
        let lost = Fate::Dead(dustline_sim::people::Cause::Ruins);
        for id in &children {
            let child = &world.people[id.index()];
            assert!(child.fate == lost || child.tribe == US);
        }
        let grown = world.folk(US).filter(|p| p.origin == THEM && p.is_grown());
        assert_eq!(grown.count() > 20, quarter);
    }
}

/// A wound, a march, a raid on the homes: what war does to a tribe's future.
#[test]
fn a_home_that_falls_costs_more_than_a_storehouse() {
    let mut world = quiet(7);
    shelters(&mut world, 1);
    let shelter = BuildingId(world.buildings.len() as u32 - 1);
    play(&mut world, 30.0, true);
    let grief = world.tribes[0].grief;
    world.buildings[shelter.index()].health = 0.4;
    let raider = world.recruit(
        THEM,
        BaseId(1),
        world.buildings[shelter.index()].at + glam::Vec2::X * 9.0,
    );
    world.people[raider.index()].profession = Profession::Soldier;
    let attack = Command::Order {
        units: vec![Unit::Person(raider)],
        order: Order::Attack {
            target: Target::Building(shelter),
        },
    };
    world.apply(THEM, &attack).unwrap();
    play(&mut world, 5.0, true);
    assert!(world.buildings[shelter.index()].gone);
    assert!(world.tribes[0].grief > grief + 0.05);
    assert!(world.tribes[0].fear > family::TERROR - 10.0);
    assert_eq!(world.hindrance(HOME), Some(Hindrance::Afraid));
}

/// Whoever is about to give birth does not fight, and is not sent to.
#[test]
fn an_expecting_soldier_is_spared() {
    let mut world = quiet(1);
    let mother = PersonId(0);
    let person = &mut world.people[0];
    person.profession = Profession::Soldier;
    person.carrying = Some(Carrying {
        done: 0.6,
        father: PersonId(1),
    });
    assert!(!world.people[0].is_soldier() && world.people[0].is_spared());
    play(&mut world, 5.0, true);
    assert!(!matches!(
        world.people[mother.index()].task,
        Task::Guard | Task::Fight | Task::Gather { .. }
    ));
    world.tribes[0].mind = Some(Mind::new(Doctrine::STEADY));
    play(&mut world, 60.0, true);
    assert_eq!(world.people[mother.index()].order, None);
}

/// The player brings two together, and what their children are like can be told from both.
#[test]
fn couples_can_be_introduced_and_children_take_after_them() {
    let mut world = quiet(4);
    shelters(&mut world, 5);
    for person in &mut world.people {
        person.partner = None;
        person.carrying = None;
    }
    let first = |sex| world.folk(US).find(|p| p.sex == sex).unwrap().id;
    let (woman, man) = (first(Sex::Woman), first(Sex::Man));
    let other = world
        .folk(US)
        .find(|p| p.sex == Sex::Man && p.id != man)
        .unwrap()
        .id;
    let strong = |world: &mut World, id: PersonId| {
        let person = &mut world.people[id.index()];
        let more = Attribute::Strength.mean(person.sex) + 0.35;
        person.attributes = Attributes::usual(person.sex).with(Attribute::Strength, more);
    };
    strong(&mut world, woman);
    strong(&mut world, man);
    assert_eq!(world.promise(woman, man), world.promise(man, woman));
    assert_eq!(world.promise(woman, man).0, Profession::Miner);
    let introduce = |a, b| Command::Introduce { a, b };
    // Whoever still misses their own people wants nobody, nor do two of one sex.
    world.people[man.index()].uprooted = 0.3;
    assert_eq!(
        world.apply(US, &introduce(woman, man)),
        Err(Refusal::NoMatch)
    );
    world.people[man.index()].uprooted = 0.0;
    assert_eq!(
        world.apply(US, &introduce(man, other)),
        Err(Refusal::NoMatch)
    );
    assert_eq!(
        world.apply(THEM, &introduce(woman, man)),
        Err(Refusal::NotYours)
    );
    world.apply(US, &introduce(man, woman)).unwrap();
    assert_eq!(world.people[woman.index()].partner, Some(man));
    assert_eq!(
        world.apply(US, &introduce(woman, other)),
        Err(Refusal::NoMatch)
    );
    world.people[woman.index()].carrying = Some(Carrying {
        done: 0.99,
        father: man,
    });
    let events = play(&mut world, 10.0, true);
    let born = events.iter().find_map(|e| match e {
        Event::Born(id) if world.people[id.index()].tribe == US => Some(*id),
        _ => None,
    });
    let child = &world.people[born.expect("a child").index()];
    assert_eq!(child.parents, Some([woman, man]));
    let gift = child.gifts.unwrap()[Attribute::Strength as usize];
    let above = child.attributes[Attribute::Strength] - Attribute::Strength.mean(child.sex);
    assert!(gift == Gift::Own || (above - 0.35).abs() < 0.12, "{above}");
    assert!(world.people[woman.index()].is_kin(child));
}
