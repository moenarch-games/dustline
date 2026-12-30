//! What it means to leave the camp: who is caught out on the land, what keeps somebody from it, and what
//! makes a march easier.

use dustline_sim::land::heading;
use dustline_sim::{
    BaseId, Command, Event, FogOfWar, Order, PersonId, Profession, Resource, Setup, Target, Task,
    TribeId, Unit, VehicleId, VehicleKind, World,
};
use glam::Vec2;

const US: TribeId = TribeId(0);
const THEM: TribeId = TribeId(1);
const THEIR_TRUCK: VehicleId = VehicleId(2);

/// A match on even ground in which nobody leads anybody and everybody is seen.
fn quiet() -> World {
    quiet_in(2)
}

fn quiet_in(seed: u64) -> World {
    let setup = Setup::duel(seed).under(FogOfWar::Off);
    let land = World::new(&setup).land.flattened();
    let mut world = World::on(setup, land);
    for tribe in &mut world.tribes {
        tribe.mind = None;
    }
    world
}

fn play(world: &mut World, seconds: f32) -> Vec<Event> {
    let until = world.seconds() + seconds;
    let mut all = Vec::new();
    while world.seconds() < until && !world.is_over() {
        world.tick();
        all.extend(world.take_events());
    }
    all
}

/// Somebody of `trade`, rested, who guards `at`.
fn posted(world: &mut World, tribe: TribeId, trade: Profession, at: Vec2) -> PersonId {
    let id = world.recruit(tribe, BaseId(tribe.0), at);
    let person = &mut world.people[id.index()];
    person.profession = trade;
    person.skill = 0.5;
    (person.hunger, person.thirst, person.fatigue) = (0.0, 0.0, 0.0);
    person.task = Task::March;
    person.order = Some(Order::Guard { at });
    id
}

/// Three soldiers of ours in the middle of the land, and their truck with a load and a driver beside
/// them.
fn ambush(world: &mut World) -> PersonId {
    for i in 0..3 {
        posted(
            world,
            US,
            Profession::Soldier,
            heading(i as f32 * 2.1) * 3.0,
        );
    }
    let driver = posted(world, THEM, Profession::Driver, Vec2::X * 8.0);
    world.place(Unit::Vehicle(THEIR_TRUCK), Vec2::X * 8.0);
    let truck = &mut world.vehicles[THEIR_TRUCK.index()];
    assert_eq!((truck.kind, truck.tribe), (VehicleKind::Truck, THEM));
    truck.cargo[Resource::Scrap] = 50.0;
    truck.driver = Some(driver);
    truck.order = Some(Order::Guard { at: Vec2::X * 8.0 });
    let person = &mut world.people[driver.index()];
    person.order = None;
    person.task = Task::Ride;
    person.place = dustline_sim::people::Place::Aboard(THEIR_TRUCK);
    driver
}

/// A truck that nobody guards is taken without a shot, and its driver brings it and its load to us.
#[test]
fn raiders_bring_a_truck_and_its_load_home() {
    let mut world = quiet();
    let driver = ambush(&mut world);
    world.people[driver.index()].uprooted = 0.0;
    let before = world.bases[0].stock[Resource::Scrap];
    let mut events = play(&mut world, 2.0);
    let truck = Target::Vehicle(THEIR_TRUCK);
    let caught = Event::Caught {
        target: truck,
        of: THEM,
        by: US,
    };
    assert!(events.contains(&caught));
    // Whether the driver runs on the way is up to chance, and another test.
    world.people[driver.index()].uprooted = 0.0;
    events.extend(play(&mut world, 60.0));
    assert!(!events.iter().any(|e| matches!(e, Event::Shot { .. })));
    assert_eq!(world.vehicles[THEIR_TRUCK.index()].tribe, US);
    assert_eq!(world.people[driver.index()].tribe, US);
    assert!(world.vehicles[THEIR_TRUCK.index()].cargo.total() < 0.1);
    let gained = world.bases[0].stock[Resource::Scrap] - before;
    assert!(gained > 40.0, "{gained}");
}

/// One soldier near it is enough: then it has to be fought for.
#[test]
fn an_escort_keeps_a_truck_from_being_taken() {
    let mut world = quiet();
    ambush(&mut world);
    posted(&mut world, THEM, Profession::Soldier, Vec2::X * 34.0);
    let events = play(&mut world, 2.0);
    assert_eq!(world.vehicles[THEIR_TRUCK.index()].tribe, THEM);
    assert!(events.iter().any(|e| matches!(e, Event::Shot { .. })));
}

/// Without quarter nobody is taken: it is shot at.
#[test]
fn who_gives_no_quarter_takes_nobody() {
    let mut world = quiet();
    ambush(&mut world);
    world.apply(US, &Command::Quarter { give: false }).unwrap();
    let events = play(&mut world, 2.0);
    assert_eq!(world.vehicles[THEIR_TRUCK.index()].tribe, THEM);
    assert!(events.iter().any(|e| matches!(e, Event::Shot { .. })));
}

/// Out on the land a soldier takes who gathers there; near their camp nobody can be taken like that.
#[test]
fn people_are_caught_far_from_their_camp_only() {
    let mut world = quiet();
    let camp = world.bases[1].at;
    for (at, taken) in [(Vec2::ZERO, true), (camp * 0.8, false)] {
        let ours = posted(&mut world, US, Profession::Soldier, at);
        let hand = posted(&mut world, THEM, Profession::Hand, at + Vec2::X * 5.0);
        play(&mut world, 1.0);
        assert_eq!(world.people[hand.index()].tribe == US, taken, "at {at}");
        world.people[ours.index()].order = None;
    }
}

/// Whoever runs in time gets away from people on foot, and nobody from a gun on wheels.
#[test]
fn nobody_outruns_a_gun_on_wheels() {
    let caught = |wheels: bool| {
        let mut world = quiet();
        let away = world.bases[1].at.normalize();
        let hand = posted(&mut world, THEM, Profession::Hand, Vec2::ZERO);
        world.people[hand.index()].order = None;
        world.people[hand.index()].task = Task::Idle;
        let from = away * -22.0;
        let gunner = posted(&mut world, US, Profession::Soldier, from);
        let mut units = vec![Unit::Person(gunner)];
        if wheels {
            let driver = posted(&mut world, US, Profession::Driver, from);
            let buggy = VehicleId(1);
            assert_eq!(world.vehicles[1].kind, VehicleKind::Buggy);
            world.place(Unit::Vehicle(buggy), from);
            let vehicle = &mut world.vehicles[1];
            vehicle.heading = dustline_sim::land::bearing(away);
            (vehicle.driver, vehicle.riders) = (Some(driver), vec![gunner]);
            for (id, order) in [
                (driver, None),
                (gunner, Some(Order::Man { vehicle: buggy })),
            ] {
                let person = &mut world.people[id.index()];
                person.order = order;
                person.task = Task::Ride;
                person.place = dustline_sim::people::Place::Aboard(buggy);
            }
            units = vec![Unit::Vehicle(buggy)];
        }
        let order = Order::Go {
            to: Vec2::ZERO,
            engage: true,
        };
        world.apply(US, &Command::Order { units, order }).unwrap();
        play(&mut world, 20.0);
        world.people[hand.index()].tribe == US
    };
    assert!(caught(true));
    assert!(!caught(false));
}

/// Eight with plates beat eight without.
#[test]
fn plates_win_an_even_fight() {
    let mut up = [0; 2];
    for seed in 0..4 {
        let mut world = quiet_in(seed);
        let mut all = Vec::new();
        for i in 0..8 {
            for (tribe, x) in [(US, -12.0), (THEM, 12.0)] {
                let at = Vec2::new(x, i as f32 * 2.5 - 9.0);
                let id = posted(&mut world, tribe, Profession::Soldier, at);
                world.people[id.index()].plated = tribe == US;
                all.push((tribe, id));
            }
        }
        play(&mut world, 45.0);
        for (tribe, id) in all {
            let person = &world.people[id.index()];
            up[tribe.index()] += usize::from(person.is_up() && person.tribe == tribe);
        }
    }
    assert!(up[0] > up[1] + 8, "{up:?}");
}

/// A mechanic with a workshop makes plates, a better one from less scrap.
#[test]
fn mechanics_make_plates_in_a_workshop() {
    let mut world = quiet();
    let camp = world.bases[0].at;
    let soldier = posted(&mut world, US, Profession::Soldier, camp + Vec2::X * 9.0);
    world.bases[0].stock[Resource::Scrap] = 20.0;
    let order = Command::Plate {
        people: vec![soldier],
    };
    let answer = world.apply(US, &order);
    assert_eq!(answer, Err(dustline_sim::Refusal::NoWorkshop));
    let post = world.buildings.iter_mut().find(|b| b.base == BaseId(0));
    post.unwrap().kind = dustline_sim::BuildingKind::Workshop;
    let answer = world.apply(US, &order);
    assert_eq!(answer, Err(dustline_sim::Refusal::NoWorkshop), "by nobody");
    let mechanic = posted(&mut world, US, Profession::Mechanic, camp - Vec2::X * 9.0);
    let usual = dustline_sim::Attributes::usual(dustline_sim::Sex::Man);
    world.people[mechanic.index()].attributes = usual;
    world.people[mechanic.index()].skill = 0.0;
    let poor = world.plates_cost(US).unwrap();
    world.people[mechanic.index()].skill = 1.0;
    let price = world.plates_cost(US).unwrap();
    assert!(price < 0.6 * poor, "{price} against {poor}");
    world.apply(US, &order).unwrap();
    assert!(world.people[soldier.index()].plated);
    assert_eq!(world.bases[0].stock[Resource::Scrap], 20.0 - price);
}

/// A truck that goes along with soldiers feeds them far from home, until it is empty.
#[test]
fn a_truck_feeds_who_it_goes_with() {
    let thirst = |wagon: bool| {
        let mut world = quiet();
        let guard = posted(&mut world, US, Profession::Soldier, Vec2::ZERO);
        world.people[guard.index()].thirst = 0.7;
        world.people[guard.index()].rations = 0.0;
        if wagon {
            world.place(Unit::Vehicle(VehicleId(0)), Vec2::X * 8.0);
            let truck = &mut world.vehicles[0];
            assert_eq!((truck.kind, truck.tribe), (VehicleKind::Truck, US));
            truck.cargo[Resource::Water] = 5.0;
        }
        play(&mut world, 1.0);
        world.people[guard.index()].thirst
    };
    assert!(thirst(true) < 0.1);
    assert!(thirst(false) > 0.7);
}

/// Where nobody of theirs can fight any more a medic wins the wounded over.
#[test]
fn a_medic_wins_the_wounded_over() {
    let saved = |defended: bool| {
        let mut world = quiet();
        let medic = posted(&mut world, US, Profession::Medic, Vec2::ZERO);
        let fallen = posted(&mut world, THEM, Profession::Soldier, Vec2::X * 6.0);
        let person = &mut world.people[fallen.index()];
        (person.health, person.order) = (1.0, None);
        person.down = Some(dustline_sim::combat::BLEEDING);
        if defended {
            posted(&mut world, THEM, Profession::Soldier, Vec2::X * 24.0);
            // Only the rule is looked at here, not who would shoot whom.
            world.people[medic.index()].health = 1000.0;
        }
        play(&mut world, 12.0);
        let person = &world.people[fallen.index()];
        (person.tribe, person.down.is_some())
    };
    assert_eq!(saved(false), (US, false));
    assert_eq!(saved(true).0, THEM);
}
