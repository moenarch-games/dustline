//! Taking a tribe instead of wiping it out, keeping a place, and falling back.

use dustline_sim::conquest::YIELDING;
use dustline_sim::custody::UPROOTED;
use dustline_sim::people::{DAY, SETTLING};
use dustline_sim::world::Defeat;
use dustline_sim::{
    BaseId, BuildingKind, Clan, Command, Event, FogOfWar, LandSize, Order, Person, PersonId,
    Profession, Refusal, Resource, Setup, TICK, Target, TribeId, Unit, World,
};
use glam::Vec2;

const US: TribeId = TribeId(0);
const THEM: TribeId = TribeId(1);

/// A match in which nobody leads anybody and everybody is seen.
fn quiet(setup: Setup) -> World {
    let mut world = World::new(&setup.under(FogOfWar::Off).alone());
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

/// So many soldiers of `tribe` who live at `base`, at `at`.
fn soldiers(world: &mut World, tribe: TribeId, base: BaseId, at: Vec2, count: usize) -> Vec<Unit> {
    let one = |i: usize| {
        let around = dustline_sim::land::heading(i as f32 * 2.4) * (2.0 + i as f32 * 0.6);
        let id = world.recruit(tribe, base, at + around);
        let person = &mut world.people[id.index()];
        person.profession = Profession::Soldier;
        person.skill = 0.5;
        (person.hunger, person.thirst, person.fatigue) = (0.0, 0.0, 0.0);
        Unit::Person(id)
    };
    (0..count).map(one).collect()
}

fn order(world: &mut World, tribe: TribeId, units: &[Unit], order: Order) {
    let units = units.to_vec();
    world
        .apply(tribe, &Command::Order { units, order })
        .unwrap();
}

fn person(world: &World, unit: Unit) -> &dustline_sim::Person {
    let Unit::Person(id) = unit else {
        panic!("a vehicle")
    };
    &world.people[id.index()]
}

/// Sends `count` of ours into their camp from forty metres away.
fn storm(world: &mut World, count: usize) -> Vec<Unit> {
    let camp = world.bases[1].at;
    let ours = soldiers(world, US, BaseId(0), camp * 0.6, count);
    let go = Order::Go {
        to: camp,
        engage: true,
    };
    order(world, US, &ours, go);
    ours
}

/// Who stands in a camp that nobody defends takes it: the people, the buildings and the store,
/// without a shot. The taken miss their own at first.
#[test]
fn a_camp_that_nobody_defends_yields() {
    let mut world = quiet(Setup::duel(2));
    world.bases[1].stock[Resource::Scrap] = 77.0;
    let before: Vec<PersonId> = world.folk(THEM).map(|p| p.id).collect();
    storm(&mut world, 5);
    let events = play(&mut world, 90.0);
    assert_eq!(world.tribes[1].defeat, Some(Defeat::Conquered));
    assert_eq!(world.winner, Some(US));
    assert!(!events.iter().any(|e| matches!(e, Event::Shot { .. })));
    for id in &before {
        let person = &world.people[id.index()];
        assert!(person.is_here() && person.tribe == US && person.origin == THEM);
        assert!(person.uprooted > 0.9 * UPROOTED);
    }
    let taken = world.bases_of(US).nth(1).expect("no second base");
    assert!(world.bases[1].lost && taken.at == world.bases[1].at);
    assert_eq!(taken.stock[Resource::Scrap], 77.0);
    let camp = &world.buildings[taken.camp.index()];
    assert!(camp.tribe == US && !camp.gone && camp.base == taken.id);
    assert_eq!(world.vehicles_of(US).count(), world.vehicles.len());
    assert_eq!(world.tribes[0].taken_in as usize, before.len());
}

/// One who can still fight there, too few who hold it, or no quarter: then it does not yield.
#[test]
fn a_camp_does_not_yield_to_everybody() {
    // Too few.
    let mut world = quiet(Setup::duel(2));
    storm(&mut world, 2);
    play(&mut world, 90.0);
    assert!(world.tribes[1].defeat.is_none());
    // Marksmen hold nothing, however many.
    let mut world = quiet(Setup::duel(2));
    for one in storm(&mut world, 6) {
        let Unit::Person(id) = one else { continue };
        world.people[id.index()].profession = Profession::Marksman;
    }
    play(&mut world, 90.0);
    assert!(world.tribes[1].defeat.is_none());
    // Somebody of theirs who can fight comes back, just in time.
    let mut world = quiet(Setup::duel(2));
    storm(&mut world, 5);
    while world.bases[1].held.is_none_or(|(_, s)| s < YIELDING - 3.0) {
        world.tick();
    }
    let camp = world.bases[1].at;
    soldiers(&mut world, THEM, BaseId(1), camp * 1.15, 1);
    play(&mut world, 1.1);
    assert_eq!(world.bases[1].held, None);
    // Who gives no quarter shoots everybody and tears the camp down.
    let mut world = quiet(Setup::duel(2));
    world.apply(US, &Command::Quarter { give: false }).unwrap();
    storm(&mut world, 12);
    let events = play(&mut world, 200.0);
    let killed = events.iter().filter(|e| matches!(e, Event::Down(_)));
    assert!(killed.count() > 5, "they were spared");
    let camp = Target::Building(world.bases[1].camp);
    assert!(events.contains(&Event::Destroyed(camp)));
    assert_ne!(world.tribes[1].defeat, Some(Defeat::Conquered));
}

/// The unarmed do not shoot at who spares them, and nobody shoots at them. Who is sent to fight is a
/// fighter, with or without a rifle.
#[test]
fn quarter_is_mutual() {
    let mut world = quiet(Setup::duel(2));
    let camp = world.bases[1].at;
    let ours = soldiers(&mut world, US, BaseId(0), camp + Vec2::X * 9.0, 2);
    order(&mut world, US, &ours, Order::Guard { at: camp });
    let events = play(&mut world, 20.0);
    assert!(!events.iter().any(|e| matches!(e, Event::Shot { .. })));
    let units: Vec<Unit> = world
        .folk(THEM)
        .take(3)
        .map(|p| Unit::Person(p.id))
        .collect();
    let go = Order::Go {
        to: camp,
        engage: true,
    };
    order(&mut world, THEM, &units, go);
    let events = play(&mut world, 20.0);
    let by = |tribe| move |e: &Event| matches!(e, Event::Shot { by, .. } if *by == tribe);
    assert!(events.iter().any(by(US)) && events.iter().any(by(THEM)));
}

/// What stands beside a camp goes with it: the well of the Thornwell and the water under it. Who is won
/// back is among their own again.
#[test]
fn a_well_goes_with_its_camp_and_people_come_home() {
    let mut setup = Setup::against(3, LandSize::Small, 1, dustline_sim::Difficulty::Normal);
    setup.clan = Clan::Kestrels;
    setup.rivals[0].clan = Some(Clan::Thornwell);
    let mut world = quiet(setup);
    let home = BaseId(1);
    world.bases[1].stock[Resource::Scrap] = 200.0;
    let kind = BuildingKind::DeepWell;
    let at = world.find_place(home, kind, world.bases[1].at).unwrap();
    let build = Command::Build {
        base: home,
        kind,
        at,
        yaw: 0.0,
    };
    world.apply(THEM, &build).unwrap();
    world.buildings.last_mut().unwrap().built = 1.0;
    world.tribes[1].groundwater = 432.0;
    // Far away some of theirs still fight, or the match would be over.
    let far = -world.bases[1].at * 0.2;
    let left = soldiers(&mut world, THEM, home, far, 12);
    let ours = storm(&mut world, 4);
    while world.bases_of(US).count() < 2 && world.seconds() < 120.0 {
        world.tick();
    }
    assert!(world.tribes[1].defeat.is_none());
    let taken = world.bases_of(US).nth(1).expect("it did not yield").id;
    assert!(world.tribes[0].groundwater <= 432.0 && world.tribes[0].groundwater > 400.0);
    // What only the Thornwell can build, we can as long as one of them lives with us.
    assert!(world.has_craft(US, Clan::Thornwell) && !world.has_craft(THEM, Clan::Kestrels));
    assert_eq!(world.may_build(US, kind), Err(Refusal::OnlyOne));
    assert_eq!(
        world.may_build(US, BuildingKind::LanternHouse),
        Err(Refusal::NotOurs)
    );
    // They fall on the camp they lost, and win it back.
    let camp = world.bases[taken.index()].at;
    for unit in &ours {
        let Unit::Person(id) = unit else { continue };
        world.people[id.index()].health = 20.0;
    }
    let go = Order::Go {
        to: camp,
        engage: true,
    };
    order(&mut world, THEM, &left, go);
    play(&mut world, 200.0);
    assert!(world.bases[taken.index()].lost, "it is still ours");
    let own = || world.folk(THEM).filter(|p| p.origin == THEM);
    assert!(own().count() > 25);
    assert!(own().all(|p| p.uprooted == 0.0));
}

/// Guards of a far place go home by turns to eat and sleep: there is always somebody, and nobody
/// starves.
#[test]
fn guards_take_turns() {
    let mut world = quiet(Setup::duel(2));
    let home = world.bases[0].at;
    let far = world.sites.iter().find(|s| s.is_contested()).unwrap().at;
    assert!(far.distance(home) > 80.0, "it is not far");
    let guards = soldiers(&mut world, US, BaseId(0), home + Vec2::X * 12.0, 6);
    // They pack for the way first.
    world.bases[0].stock[Resource::Food] = 200.0;
    world.bases[0].stock[Resource::Water] = 200.0;
    for guard in &guards {
        let Unit::Person(id) = guard else { continue };
        // Six ordinary people.
        world.people[id.index()].attributes =
            dustline_sim::Attributes::usual(dustline_sim::Sex::Man);
        (
            world.people[id.index()].hunger,
            world.people[id.index()].thirst,
        ) = (0.6, 0.6);
    }
    play(&mut world, 40.0);
    order(&mut world, US, &guards, Order::Guard { at: far });
    play(&mut world, 120.0);
    let mut went = vec![false; guards.len()];
    let mut watched = 0;
    for _ in 0..1000 {
        for base in &mut world.bases {
            base.stock[Resource::Food] = 200.0;
            base.stock[Resource::Water] = 200.0;
        }
        // An illness is not what this is about.
        for person in &mut world.people {
            person.sick = false;
        }
        play(&mut world, 1.0);
        let mut there = 0;
        for (i, guard) in guards.iter().enumerate() {
            let person = person(&world, *guard);
            assert!(person.is_up(), "{} fell", person.name);
            assert!(person.health > 60.0, "{i} starves");
            there += usize::from(person.spot().distance(far) < 20.0);
            went[i] |= person.spot().distance(home) < 30.0;
        }
        watched += usize::from(there >= 2);
    }
    assert!(went.iter().all(|went| *went), "{went:?}");
    assert!(watched > 950, "two were there {watched} of 1000 s");
}

/// Who falls back runs home past the enemy, and is free there.
#[test]
fn falling_back_ends_at_home() {
    let mut world = quiet(Setup::duel(2));
    let home = world.bases[0].at;
    let ours = soldiers(&mut world, US, BaseId(0), Vec2::ZERO, 5);
    soldiers(&mut world, THEM, BaseId(1), Vec2::X * 20.0, 2);
    let start = person(&world, ours[0]).spot().distance(home);
    order(&mut world, US, &ours, Order::Home);
    play(&mut world, 12.0);
    let up: Vec<Unit> = ours
        .iter()
        .copied()
        .filter(|unit| person(&world, *unit).is_up())
        .collect();
    assert!(!up.is_empty());
    for unit in &up {
        assert!(person(&world, *unit).spot().distance(home) < start - 20.0);
    }
    play(&mut world, 60.0);
    for unit in &up {
        let person = person(&world, *unit);
        assert_eq!(person.order, None);
        assert!(!person.is_up() || person.spot().distance(home) < 60.0);
    }
}

/// The risk that somebody runs who was taken fades with time alone; they work as well as anybody meanwhile.
#[test]
fn the_conquered_settle() {
    let mut world = quiet(Setup::duel(3));
    let away = world.bases[0].at + Vec2::new(9.0, 0.0);
    let unit = soldiers(&mut world, US, BaseId(0), away, 1)[0];
    let mut person = person(&world, unit).clone();
    person.bedded = true;
    let (willing, content) = (person.vigour(), person.outlook(0.0));
    (person.uprooted, person.kept) = (0.3, true);
    assert_eq!((person.vigour(), person.outlook(0.0)), (willing, content));
    let days = |mut person: dustline_sim::Person| {
        let mut ticks = 0.0;
        while person.uprooted > 0.0 {
            let before = person.uprooted;
            person.settle();
            assert!(person.uprooted < before);
            ticks += 1.0;
        }
        assert!(!person.kept);
        ticks * TICK / DAY
    };
    let told = person.settles_in() / DAY;
    let long = 0.3 / SETTLING;
    assert!((days(person.clone()) - long).abs() < 0.1 && (told - long).abs() < 0.1);
    (person.bedded, person.hunger) = (false, 0.9);
    assert!((days(person) - long).abs() < 0.1);
}

/// Whoever was taken runs from work out on the land and never from the camp, back to their own people as
/// long as they have a camp. Whoever has settled stays.
#[test]
fn the_conquered_run_from_open_work_only() {
    let ran = |kept: bool, uprooted: f32| {
        let mut world = quiet(Setup::duel(3));
        let camp = world.bases[0].at;
        // The heaps are left to those who were taken.
        let grown = world.folk(US).filter(|p| p.is_grown());
        let ours: Vec<Unit> = grown.map(|p| Unit::Person(p.id)).collect();
        order(&mut world, US, &ours, Order::Guard { at: camp });
        let taken: Vec<PersonId> = (0..16)
            .map(|i| {
                let at = camp + dustline_sim::land::heading(i as f32 * 0.4) * 14.0;
                let id = world.recruit(US, BaseId(0), at);
                let person = &mut world.people[id.index()];
                (person.origin, person.uprooted, person.kept) = (THEM, uprooted, kept);
                (person.hunger, person.thirst, person.fatigue) = (0.0, 0.0, 0.0);
                id
            })
            .collect();
        // There is something to gather out there all day long.
        world.bases[0].stock = dustline_sim::Stock::new(60.0, 60.0, 0.0, 0.0);
        let events = play(&mut world, DAY);
        let ran = |id: &&PersonId| world.people[id.index()].tribe == THEM;
        let back = taken.iter().filter(ran).count();
        let told = events.iter().filter(|e| matches!(e, Event::Ran { .. }));
        assert_eq!(told.count(), back);
        assert_eq!(world.tribes[0].ran as usize, back);
        back
    };
    assert_eq!(ran(true, 0.9), 0);
    assert_eq!(ran(false, 0.0), 0);
    let gone = ran(false, 0.9);
    assert!((3..=14).contains(&gone), "{gone} of 16");
}

/// A match of three in which we hold the camp of the second tribe with `count` people taken there.
fn taken(count: usize) -> (World, BaseId, Vec<PersonId>) {
    let setup = Setup::against(4, LandSize::Small, 2, dustline_sim::Difficulty::Normal);
    let mut world = quiet(setup);
    // Somebody of theirs is left who fights, far away: their people are not beaten yet.
    let away = world.bases[1].at * -0.4;
    soldiers(&mut world, THEM, BaseId(1), away, 1);
    storm(&mut world, 5);
    play(&mut world, 90.0);
    let camp = world
        .bases_of(US)
        .nth(1)
        .expect("their camp did not yield")
        .id;
    let taken = world.residents(camp).filter(|p| p.uprooted > 0.0);
    let taken: Vec<PersonId> = taken.filter(|p| p.is_grown()).map(|p| p.id).collect();
    assert!(taken.len() >= count);
    (world, camp, taken)
}

/// Whoever cannot hold a camp burns it: everybody who lived there goes to the next one and carries home what
/// it lacks. What nobody carries lies there for whoever comes, and nobody burns their last camp.
#[test]
fn a_camp_can_be_burnt_and_its_goods_carried_home() {
    let (mut world, camp, taken) = taken(10);
    let at = world.bases[camp.index()].at;
    world.bases[camp.index()].stock = dustline_sim::Stock::new(40.0, 40.0, 40.0, 90.0);
    let spoils = world.spoils(camp);
    let all: f32 = Resource::ALL.iter().map(|good| spoils[*good]).sum();
    let heaps = world.deposits.len();
    let loads = |world: &World| {
        world
            .folk(US)
            .filter_map(|p| p.load)
            .map(|l| l.1)
            .sum::<f32>()
    };
    let before = loads(&world);
    world.apply(US, &Command::Burn { base: camp }).unwrap();
    assert!(world.bases[camp.index()].lost);
    assert!(world.buildings_of(camp).next().is_none());
    assert!(world.residents(camp).next().is_none());
    let carried = loads(&world) - before;
    let left = world.deposits[heaps..].iter();
    let left: f32 = left
        .inspect(|d| assert!(d.at.distance(at) < 9.0))
        .map(|d| d.amount)
        .sum();
    assert!(carried > 30.0, "{carried}");
    assert!(
        (carried + left - all).abs() < 17.0,
        "{carried} + {left} of {all}"
    );
    for id in &taken {
        let person = &world.people[id.index()];
        assert!(person.base == BaseId(0) && person.uprooted > 0.0 && person.kept);
    }
    assert_eq!(
        world.apply(US, &Command::Burn { base: BaseId(0) }),
        Err(Refusal::LastCamp)
    );
    // They arrive, but for those who run on the way.
    for id in &taken {
        world.people[id.index()].uprooted = 0.2;
    }
    play(&mut world, 170.0);
    let home = world.bases[0].at;
    let here = |id: &&PersonId| world.people[id.index()].spot().distance(home) < 75.0;
    assert!(taken.iter().filter(here).count() * 2 > taken.len());
}

/// Whoever was taken can be let go: to their own as long as those have a camp, and else away, unless they
/// would rather stay.
#[test]
fn captives_can_be_let_go() {
    let (mut world, _, taken) = taken(2);
    let people = taken.clone();
    world.apply(US, &Command::LetGo { people }).unwrap();
    for id in &taken {
        let person = &world.people[id.index()];
        let stays = person.tribe == US && person.uprooted == 0.0 && !person.kept;
        let gone = !person.is_here() || person.down.is_some();
        assert!(gone || stays, "{person:?}");
    }
    let people = world.folk(US).map(|p| p.id).collect();
    let refused = world.apply(US, &Command::LetGo { people });
    assert_eq!(refused, Err(Refusal::NobodyFree));
    // Their own still have a camp.
    let mut world = quiet(Setup::duel(3));
    let at = world.bases[0].at;
    let id = world.recruit(US, BaseId(0), at + Vec2::X * 8.0);
    let person = &mut world.people[id.index()];
    (person.origin, person.uprooted, person.kept) = (THEM, 0.3, true);
    let people = vec![id];
    world.apply(US, &Command::LetGo { people }).unwrap();
    let person = &world.people[id.index()];
    assert!(person.tribe == THEM && person.uprooted == 0.0 && person.is_here());
}

/// Whoever runs and has no people any more goes to the next others and tells them what they saw.
#[test]
fn whoever_runs_tells_the_others() {
    const THIRD: TribeId = TribeId(2);
    let (mut world, camp, _) = taken(2);
    world.setup.fog = FogOfWar::Unknown;
    for person in &mut world.people {
        if person.uprooted > 0.0 {
            (person.uprooted, person.kept) = (30.0, false);
        }
    }
    world.bases[camp.index()].stock = dustline_sim::Stock::new(30.0, 30.0, 0.0, 0.0);
    // They count us for them; what somebody sees of us later may be less exact.
    let (mut ran, mut told) = (0, false);
    for _ in 0..60 {
        let events = play(&mut world, 2.0);
        let runs = |e: &&Event| matches!(e, Event::Ran { from, .. } if *from == US);
        ran += events.iter().filter(runs).count();
        let report = world.knowledge(THIRD).report(camp);
        told |= report.is_some_and(|r| r.exact && r.tribe == US);
    }
    assert!(ran > 0 && told, "{ran} ran");
    let there: Vec<&Person> = world.folk(THIRD).filter(|p| p.origin == THEM).collect();
    assert!(there.iter().any(|p| !p.kept && p.uprooted == 0.0));
    let ways = world.ways(THIRD);
    // Whom they took with the camp does not count.
    let may = |p: &&&Person| p.uprooted <= 0.0 && p.is_grown() && ways.bear_arms.contains(&p.sex);
    let unarmed: Vec<&&Person> = there
        .iter()
        .filter(may)
        .filter(|p| !p.profession.is_armed())
        .collect();
    assert!(unarmed.is_empty(), "{unarmed:?}");
}

/// Whoever fought us and was taken has no rifle any more, and nobody who might still run gets one.
#[test]
fn captives_bear_no_arms() {
    let (mut world, camp, taken) = taken(4);
    let known: Vec<Profession> = (taken.iter())
        .map(|id| world.people[id.index()].profession)
        .collect();
    assert!(known.iter().all(|trade| !trade.is_armed()), "{known:?}");
    world.bases[camp.index()].stock[Resource::Scrap] = 200.0;
    let man = |id: &&PersonId| {
        let person = &world.people[id.index()];
        person.sex == dustline_sim::Sex::Man && person.is_up()
    };
    let man = *taken.iter().find(man).expect("no man was taken");
    let rifle = Command::Train {
        people: vec![man],
        to: Profession::Soldier,
    };
    assert_eq!(world.apply(US, &rifle), Err(Refusal::Untrusted));
    world.people[man.index()].uprooted = 0.0;
    world.apply(US, &rifle).unwrap();
}

/// What a scout counted says what taking a camp would bring.
#[test]
fn a_camp_is_known_for_what_it_would_bring() {
    let world = quiet(Setup::duel(2));
    let mut world = world;
    play(&mut world, 1.0);
    let prize = world.view(US).prize(BaseId(1));
    let theirs = world.census(THEM);
    let fighters = world.folk(THEM).filter(|p| p.is_soldier()).count();
    assert!(prize.counted);
    assert_eq!(prize.grown, theirs.grown() - fighters);
    assert_eq!(
        (prize.women, prize.children),
        (theirs.women, theirs.children())
    );
}
