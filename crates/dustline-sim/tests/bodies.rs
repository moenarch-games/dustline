//! What men and women are born with changes what they get done, by as much as the rules say.

use dustline_sim::people::LOAD;
use dustline_sim::rival::{Doctrine, Mind};
use dustline_sim::{
    Attribute, Attributes, Command, Order, Profession, Resource, Setup, Sex, Task, TribeId, Unit,
    World,
};
use glam::Vec2;

const FOUNDERS: usize = 30;
const US: TribeId = TribeId(0);
const THEM: TribeId = TribeId(1);

/// A match nobody leads.
fn quiet(seed: u64) -> World {
    let mut world = World::new(&Setup::duel(seed));
    world.tribes[1].mind = None;
    // Nobody has learned anything yet.
    for person in &mut world.people {
        person.profession = Profession::Hand;
    }
    world
}

fn play(world: &mut World, seconds: f32) {
    let until = world.seconds() + seconds;
    while world.seconds() < until {
        world.tick();
    }
}

fn give(world: &mut World, tribe: TribeId, what: Attribute, value: f32) {
    for person in world.people.iter_mut().filter(|p| p.tribe == tribe) {
        person.attributes = person.attributes.with(what, value);
    }
}

#[test]
fn a_tribe_begins_with_as_many_women_as_men_and_no_two_alike() {
    let world = quiet(3);
    for tribe in [US, THEM] {
        let of = |sex| world.folk(tribe).filter(|p| p.sex == sex).count();
        assert_eq!((of(Sex::Woman), of(Sex::Man)), (FOUNDERS / 2, FOUNDERS / 2));
    }
    let strengths = |sex| {
        let all = world.people.iter().filter(move |p| p.sex == sex);
        all.map(|p| p.attributes[Attribute::Strength])
    };
    let strongest = strengths(Sex::Woman).fold(0.0, f32::max);
    let weakest = strengths(Sex::Man).fold(9.0, f32::min);
    assert!(strongest > weakest, "they do not overlap");
}

/// The strong bring home more, in proportion to what they carry.
#[test]
fn the_strong_carry_more() {
    let gathered = |strength: f32| {
        let mut world = quiet(1);
        give(&mut world, US, Attribute::Strength, strength);
        let near = |world: &World| {
            let home = world.bases[0].at;
            let piles = world.deposits.iter().filter(|d| d.at.distance(home) < 80.0);
            piles.map(|d| d.amount).sum::<f32>()
        };
        let before = near(&world);
        play(&mut world, 150.0);
        for person in world.folk(US) {
            let (_, amount) = person.load.unwrap_or((Resource::Scrap, 0.0));
            assert!(amount <= LOAD * strength + 0.001);
        }
        before - near(&world)
    };
    let more = gathered(1.25) / gathered(0.8);
    assert!((1.35..2.1).contains(&more), "{more} times as much");
}

/// Eight against eight on open ground: the steadier shots win, whichever side they are on.
#[test]
fn a_steady_hand_wins_a_fight() {
    let mut left = [0; 2];
    for seed in 0..6 {
        let mut world = quiet(seed);
        for person in &mut world.people {
            person.attributes = Attributes::usual(Sex::Woman);
        }
        let sure = TribeId((seed % 2) as u32);
        for i in 0..16 {
            let tribe = TribeId(i % 2);
            let side = if i % 2 == 0 { -9.0 } else { 9.0 };
            let at = Vec2::new(side, (i / 2) as f32 * 2.5 - 9.0);
            let id = world.recruit(tribe, world.bases[tribe.index()].id, at);
            let person = &mut world.people[id.index()];
            person.profession = Profession::Soldier;
            person.order = Some(Order::Guard { at: person.spot() });
            person.task = Task::March;
            let hand = if tribe == sure { 1.2 } else { 0.8 };
            person.attributes = Attributes::usual(Sex::Man).with(Attribute::Steadiness, hand);
        }
        play(&mut world, 40.0);
        for person in world.people[2 * FOUNDERS..].iter().filter(|p| p.is_up()) {
            left[usize::from(person.tribe == sure)] += 1;
        }
    }
    assert!(left[1] > 2 * left[0], "{left:?} are still up");
}

/// How long a medic needs beside a bleeding person falls with their care.
#[test]
fn a_caring_medic_saves_sooner() {
    let needed = |care: f32| {
        let mut world = quiet(2);
        world.tribes[0].mind = Some(Mind::new(Doctrine::PEACEFUL));
        let medic = world.recruit(US, world.bases[0].id, world.bases[0].at + Vec2::X * 9.0);
        let medic = medic.index();
        world.people[medic].profession = Profession::Medic;
        world.people[medic].attributes = Attributes::usual(Sex::Man).with(Attribute::Care, care);
        world.people[0].at = world.people[medic].at;
        world.people[0].health = 1.0;
        world.people[0].down = Some(50.0);
        let mut ticks = 0;
        while world.people[0].down.is_some() {
            world.tick();
            ticks += u32::from(
                matches!(world.people[medic].task, Task::Treat { done, .. } if done > 0.0),
            );
            assert!(world.people[0].is_here());
        }
        ticks as f32
    };
    let longer = needed(0.75) / needed(1.25);
    assert!((1.45..1.85).contains(&longer), "{longer} times as long");
}

/// Those who last longer are less tired after the same time.
#[test]
fn toughness_keeps_people_on_their_feet() {
    let tired = |tough: f32| {
        let mut world = quiet(5);
        for person in &mut world.people {
            person.fatigue = 0.0;
        }
        give(&mut world, US, Attribute::Toughness, tough);
        play(&mut world, 60.0);
        world.folk(US).map(|p| p.fatigue).sum::<f32>()
    };
    let more = tired(0.8) / tired(1.2);
    assert!((more - 1.5).abs() < 0.05, "{more}");
}

/// The swift are there sooner, by as much as they are swifter.
#[test]
fn the_swift_get_there_first() {
    let walked = |swift: f32| {
        let mut world = quiet(5);
        let id = world.people[0].id;
        give(&mut world, US, Attribute::Swiftness, swift);
        let who = &mut world.people[0];
        (who.hunger, who.thirst, who.fatigue) = (0.0, 0.0, 0.0);
        let from = world.people[0].spot();
        let order = Command::Order {
            units: vec![Unit::Person(id)],
            order: Order::Go {
                to: from * -0.8,
                engage: false,
            },
        };
        world.apply(US, &order).unwrap();
        // By the way they took, which leads around what stands there.
        let (mut way, mut last) = (0.0, from);
        for _ in 0..10 * 20 {
            world.tick();
            let now = world.people[0].spot();
            way += now.distance(last);
            last = now;
        }
        way
    };
    let more = walked(1.2) / walked(0.8);
    assert!((1.3..1.65).contains(&more), "{more} times as far");
}

/// Somebody tougher takes more before they fall, and learns no faster for it; the witty do.
#[test]
fn the_tough_take_more_and_the_witty_learn_faster() {
    let mut world = quiet(5);
    let id = world.people[0].id;
    let usual =
        world.terms(id, Profession::Medic).seconds * world.people[0].attributes[Attribute::Wits];
    let person = &mut world.people[0];
    person.attributes = Attributes::usual(Sex::Man).with(Attribute::Toughness, 1.3);
    assert_eq!(person.toughness(), 1.3);
    person.attributes = person.attributes.with(Attribute::Wits, 1.25);
    let seconds = world.terms(id, Profession::Medic).seconds;
    assert!((seconds - usual / 1.25).abs() < 0.01, "{seconds}");
}
