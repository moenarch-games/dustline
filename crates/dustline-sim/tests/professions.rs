//! What each of the ten professions does that no other does.

use dustline_sim::building::SEAM;
use dustline_sim::combat::{GEAR, LONG_RIFLE, PLATES, RIFLE};
use dustline_sim::{
    Attribute, Attributes, BuildingKind, Command, FogOfWar, Order, PersonId, Profession, Resource,
    Setup, Sex, Task, TribeId, Unit, VehicleKind, World,
};
use glam::Vec2;

const US: TribeId = TribeId(0);
const THEM: TribeId = TribeId(1);

fn quiet(seed: u64) -> World {
    let mut world = World::new(&Setup::duel(seed).under(FogOfWar::Off));
    for tribe in &mut world.tribes {
        tribe.mind = None;
    }
    for person in &mut world.people {
        person.profession = Profession::Hand;
    }
    world
}

fn play(world: &mut World, seconds: f32) {
    let until = world.seconds() + seconds;
    while world.seconds() < until {
        world.tick();
        world.take_events();
    }
}

/// Somebody usual of a trade, rested and fed.
fn somebody(world: &mut World, tribe: TribeId, trade: Profession, at: Vec2) -> PersonId {
    let base = world.bases_of(tribe).next().unwrap().id;
    let id = world.recruit(tribe, base, at);
    let person = &mut world.people[id.index()];
    person.profession = trade;
    person.skill = 0.5;
    person.attributes = Attributes::usual(Sex::Man);
    (person.hunger, person.thirst, person.fatigue) = (0.0, 0.0, 0.0);
    id
}

/// Eight of each on open ground, `apart` metres from each other; how many of the first and of the
/// second are up when one side is beaten or time is up.
fn duel(first: Profession, second: Profession, apart: f32) -> [usize; 2] {
    let mut up = [0; 2];
    for seed in 0..4 {
        let mut world = quiet(seed);
        let mut all = [Vec::new(), Vec::new()];
        for i in 0..8 {
            for (tribe, trade, side) in [(US, first, -0.5), (THEM, second, 0.5)] {
                let at = Vec2::new(side * apart, i as f32 * 2.5 - 9.0);
                let id = somebody(&mut world, tribe, trade, at);
                let person = &mut world.people[id.index()];
                person.task = Task::March;
                person.order = Some(Order::Guard { at });
                all[tribe.index()].push(id);
            }
        }
        play(&mut world, 45.0);
        for (side, ids) in all.iter().enumerate() {
            up[side] += ids
                .iter()
                .filter(|id| {
                    let person = &world.people[id.index()];
                    person.is_up() && person.tribe.index() == side
                })
                .count();
        }
    }
    up
}

/// Marksmen beat soldiers from afar, soldiers beat them up close.
#[test]
fn everybody_who_bears_arms_has_a_distance() {
    const { assert!(LONG_RIFLE.range > RIFLE.range) };
    let [marksmen, soldiers] = duel(Profession::Marksman, Profession::Soldier, 36.0);
    assert!(marksmen > soldiers + 8, "{marksmen} against {soldiers}");
    let [marksmen, soldiers] = duel(Profession::Marksman, Profession::Soldier, 10.0);
    assert!(soldiers > marksmen, "{marksmen} against {soldiers}");
}

/// `kind`, ready, at our camp.
fn stands(world: &mut World, kind: BuildingKind) {
    let base = &world.bases[0];
    let (id, about) = (base.id, base.at + Vec2::Y * 14.0);
    let at = world.find_place(id, kind, about).unwrap();
    world.bases[0].stock[Resource::Scrap] = 100.0;
    let order = Command::Build {
        base: id,
        kind,
        at,
        yaw: 0.0,
    };
    world.apply(US, &order).unwrap();
    let building = world.buildings.last_mut().unwrap();
    assert_eq!(building.kind, kind);
    (building.built, building.health) = (1.0, kind.spec().toughness);
}

/// Scavengers bring home more scrap than hands.
#[test]
fn scavengers_bring_more() {
    let brought = |trade: Profession| {
        let mut world = quiet(1);
        world.bases[0].focus = Some(Resource::Scrap);
        world.bases[0].stock = dustline_sim::Stock::new(100.0, 100.0, 100.0, 0.0);
        // Six of them gather; the others would lend a hand, and are kept from it.
        let grown = world.folk(US).filter(|p| p.is_grown());
        let ids: Vec<PersonId> = grown.map(|p| p.id).collect();
        for id in &ids[..6] {
            world.people[id.index()].profession = trade;
        }
        let order = Command::Order {
            units: ids[6..].iter().copied().map(Unit::Person).collect(),
            order: Order::Guard {
                at: world.bases[0].at,
            },
        };
        world.apply(US, &order).unwrap();
        play(&mut world, 60.0);
        world.bases[0].stock[Resource::Scrap]
    };
    let (hands, scavengers) = (brought(Profession::Hand), brought(Profession::Scavenger));
    assert!(
        scavengers > 1.4 * hands && hands > 0.0,
        "{scavengers} against {hands}"
    );
}

/// Miners bring in scrap without leaving the camp, until nothing is left under it.
#[test]
fn miners_dig_at_home() {
    let dug = |left: f32| {
        let mut world = quiet(1);
        stands(&mut world, BuildingKind::Mine);
        world.bases[0].stock = dustline_sim::Stock::new(100.0, 100.0, 100.0, 0.0);
        world.bases[0].seam = left;
        for person in world.people.iter_mut().filter(|p| p.tribe == US) {
            person.profession = Profession::Miner;
            person.kept = person.is_grown();
        }
        play(&mut world, 60.0);
        let base = &world.bases[0];
        assert!((left - base.seam - base.stock[Resource::Scrap]).abs() < 0.1);
        base.stock[Resource::Scrap]
    };
    let usual = dug(SEAM);
    assert!((8.0..40.0).contains(&usual), "{usual}");
    assert!((dug(3.0) - 3.0).abs() < 0.1);
}

/// What miners dig for is what the camp is shortest of: when people are thirsty, water.
#[test]
fn miners_find_water() {
    let mut world = quiet(1);
    stands(&mut world, BuildingKind::Mine);
    world.bases[0].stock = dustline_sim::Stock::new(0.0, 100.0, 100.0, 100.0);
    for person in world.people.iter_mut().filter(|p| p.tribe == US) {
        person.profession = Profession::Miner;
        (person.kept, person.thirst) = (person.is_grown(), 0.6);
    }
    play(&mut world, 60.0);
    let base = &world.bases[0];
    let dug = SEAM - base.seam;
    assert!((3.0..20.0).contains(&dug), "{dug}");
    assert!(base.stock[Resource::Scrap] <= 100.0, "they dug scrap");
    assert!(base.stock[Resource::Water] < dug, "nobody drank of it");
}

/// With a nurse in a nursery children grow up sooner; with a nurse near, births are safer.
#[test]
fn nurses_are_for_mothers_and_children() {
    let grown_by = |trade: Profession, nursery: bool| {
        let mut world = quiet(2);
        let at = world.bases[0].at + Vec2::X * 10.0;
        if nursery {
            stands(&mut world, BuildingKind::Nursery);
        }
        somebody(&mut world, US, trade, at);
        let child = somebody(&mut world, US, Profession::Hand, at);
        world.people[child.index()].years = 5.0;
        let mother = world.folk(US).find(|p| p.sex == Sex::Woman).unwrap().id;
        let risk = world.birth_risk(&world.people[mother.index()]);
        play(&mut world, 40.0);
        (world.people[child.index()].years - 5.0, risk)
    };
    let alone = grown_by(Profession::Hand, true);
    let outside = grown_by(Profession::Nurse, false);
    let nurse = grown_by(Profession::Nurse, true);
    assert_eq!(alone, grown_by(Profession::Medic, true));
    assert!((outside.0 - alone.0).abs() < 1e-3);
    assert!(nurse.0 > 1.1 * alone.0, "{nurse:?} against {alone:?}");
    assert!(nurse.1 < 0.7 * alone.1);
}

/// A nurse brings out in a child what the better of its parents has.
#[test]
fn a_nurse_brings_out_the_better_parent() {
    let raised = |nursed: f32| {
        let mut world = quiet(2);
        let at = world.bases[0].at + Vec2::X * 10.0;
        let usual = |sex| Attributes::usual(sex);
        let people = [(Sex::Woman, 1.4), (Sex::Man, 0.7)].map(|(sex, wits)| {
            let id = somebody(&mut world, US, Profession::Hand, at);
            let person = &mut world.people[id.index()];
            person.sex = sex;
            person.attributes = usual(sex).with(Attribute::Wits, wits);
            id
        });
        let child = somebody(&mut world, US, Profession::Hand, at);
        let child = child.index();
        world.people[child].parents = Some(people);
        world.people[child].attributes = usual(Sex::Man).with(Attribute::Wits, 0.7);
        (world.people[child].years, world.people[child].nursed) = (15.9, nursed);
        play(&mut world, 10.0);
        assert!(world.people[child].is_grown());
        world.people[child].attributes[Attribute::Wits]
    };
    assert!((raised(0.0) - 0.7).abs() < 0.02, "{}", raised(0.0));
    let (half, whole) = (raised(8.0), raised(16.0));
    assert!(half > 0.85 && whole > half + 0.1, "{half}, {whole}");
}

/// Marksmen shoot at whoever mans a gun, not at the vehicle: it falls silent, and is whole.
#[test]
fn marksmen_silence_a_gun() {
    let mut world = quiet(1);
    let at = Vec2::new(30.0, 0.0);
    let buggy = world.vehicles.iter();
    let buggy = { buggy }.find(|v| v.tribe == THEM && v.kind == VehicleKind::Buggy);
    let Some(buggy) = buggy.map(|v| v.id) else {
        panic!("they have no gun on wheels")
    };
    let gunner = somebody(&mut world, THEM, Profession::Soldier, at);
    world.place(Unit::Vehicle(buggy), at);
    let mans = Command::Board {
        people: vec![gunner],
        vehicle: buggy,
    };
    world.apply(THEM, &mans).unwrap();
    play(&mut world, 5.0);
    assert!(world.vehicles[buggy.index()].is_manned());
    let whole = world.vehicles[buggy.index()].health;
    for i in 0..8 {
        let from = Vec2::new(-6.0, i as f32 * 3.0 - 12.0);
        let id = somebody(&mut world, US, Profession::Marksman, from);
        world.people[id.index()].order = Some(Order::Guard { at: from });
        world.people[id.index()].task = Task::March;
    }
    play(&mut world, 40.0);
    let buggy = &world.vehicles[buggy.index()];
    assert!(!buggy.is_manned() && buggy.health >= whole);
}

/// Whoever bore arms leaves scrap where they fell, and only once for a place.
#[test]
fn the_fallen_leave_their_gear() {
    let mut world = quiet(1);
    let at = world.bases[0].at + Vec2::new(30.0, 0.0);
    let before = world.deposits.len();
    for i in 0..3 {
        let id = somebody(&mut world, US, Profession::Soldier, at + Vec2::Y * i as f32);
        world.people[id.index()].plated = i == 0;
        world.people[id.index()].down = Some(0.01);
    }
    play(&mut world, 1.0);
    assert_eq!(world.tribes[0].bled, 3);
    assert_eq!(world.deposits.len(), before + 1);
    let heap = &world.deposits[before];
    assert!(
        heap.is_wreck() && heap.amount == 3.0 * GEAR + PLATES,
        "{heap:?}"
    );
}

/// Whom a good medic saves goes on with what they were told to; whom a poor one saves goes home.
#[test]
fn a_good_medic_gives_a_fighter_back() {
    let saved = |care: f32| {
        let mut world = quiet(1);
        let at = world.bases[0].at + Vec2::Y * 20.0;
        let medic = somebody(&mut world, US, Profession::Medic, at + Vec2::X * 4.0);
        let person = &mut world.people[medic.index()];
        person.attributes = person.attributes.with(Attribute::Care, care);
        let hurt = somebody(&mut world, US, Profession::Soldier, at);
        let person = &mut world.people[hurt.index()];
        (person.health, person.down) = (1.0, Some(60.0));
        person.order = Some(Order::Guard { at });
        play(&mut world, 15.0);
        let person = &world.people[hurt.index()];
        assert!(person.is_up());
        person.order.is_some()
    };
    assert!(saved(1.5));
    assert!(!saved(0.7));
}

/// Arms are made from scrap: without it nobody learns to bear them.
#[test]
fn arms_cost_scrap() {
    let mut world = quiet(1);
    let grown = |p: &&dustline_sim::Person| p.tribe == US && p.is_grown() && p.sex == Sex::Man;
    let one = world.people.iter().find(grown).unwrap().id;
    let mut teach = |scrap: f32, to: Profession| {
        world.bases[0].stock[Resource::Scrap] = scrap;
        let people = vec![one];
        let answer = world.apply(US, &Command::Train { people, to });
        world.people[one.index()].training = None;
        answer.is_ok()
    };
    assert!(!teach(1.0, Profession::Soldier) && !teach(20.0, Profession::Marksman));
    assert!(teach(12.0, Profession::Soldier) && teach(0.0, Profession::Farmer));
}

/// A medic who goes along patches up the wounded who still stand, and they go on.
#[test]
fn a_medic_patches_up_who_fights_on() {
    let health = |trade: Profession| {
        let mut world = quiet(1);
        // On open land, on the way to the middle of it.
        let ahead = -world.bases[0].at.normalize();
        let at = world.bases[0].at + ahead * 100.0;
        let along = somebody(&mut world, US, trade, at + Vec2::X * 6.0);
        let hurt = somebody(&mut world, US, Profession::Soldier, at);
        for id in [along, hurt] {
            world.people[id.index()].order = Some(Order::Go {
                to: at + ahead * 40.0,
                engage: true,
            });
        }
        world.people[hurt.index()].health = 30.0;
        play(&mut world, 20.0);
        let person = &world.people[hurt.index()];
        assert!(person.order.is_some());
        person.health
    };
    assert!(health(Profession::Medic) > 50.0);
    assert!(health(Profession::Hand) < 45.0);
}
