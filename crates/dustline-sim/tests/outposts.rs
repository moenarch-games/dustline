//! The small camp every tribe begins with beside its first one, and what becomes of those who are taken in it.

use dustline_sim::custody::{LED, UPROOTED, WATCHED};
use dustline_sim::family::GROWN;
use dustline_sim::people::DAY;
use dustline_sim::{
    BaseId, BuildingKind, Clan, Command, Event, FogOfWar, LandSize, PersonId, Profession, Setup,
    TribeId, Unit, World,
};
use glam::Vec2;

const US: TribeId = TribeId(0);
const THEM: TribeId = TribeId(1);

/// A match in which nobody leads anybody.
fn quiet(setup: &Setup) -> World {
    let mut world = World::new(setup);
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

/// The outpost of `tribe`.
fn outpost(world: &World, tribe: TribeId) -> BaseId {
    world.bases_of(tribe).nth(1).expect("no outpost").id
}

/// Everybody begins with one on every land, out of reach of the others; who never has a second camp has the same
/// works at home.
#[test]
fn every_tribe_begins_with_an_outpost() {
    for land in LandSize::ALL {
        for seed in 1..6 {
            let rivals = land.tribes() - 1;
            let setup = Setup::against(seed, land, rivals, dustline_sim::Difficulty::Normal);
            let world = World::new(&setup);
            for tribe in 0..world.tribes.len() {
                let id = TribeId(tribe as u32);
                let works = |base: BaseId| {
                    let there = world.buildings_of(base).filter(|b| b.is_ready());
                    there.filter(|b| b.kind == BuildingKind::Mine).count()
                };
                let camps: Vec<_> = world.bases_of(id).collect();
                assert_eq!(camps[0].id, BaseId(tribe as u32));
                if world.clan(id) == Clan::Thornwell {
                    assert_eq!((camps.len(), works(camps[0].id)), (1, 1), "seed {seed}");
                    continue;
                }
                assert_eq!((camps.len(), works(camps[1].id)), (2, 1), "seed {seed}");
                let there: Vec<_> = world.residents(camps[1].id).collect();
                let armed = there.iter().filter(|p| p.is_soldier()).count();
                assert_eq!((there.len(), armed), (8, 2), "seed {seed}");
                for other in world.bases.iter().filter(|b| b.tribe != id) {
                    assert!(other.at.distance(camps[1].at) > 90.0, "seed {seed}");
                }
            }
        }
    }
}

/// Our camps, and everybody of their outpost who was taken with it.
fn taken() -> (World, BaseId, Vec<PersonId>) {
    let setup = Setup::between(4, Clan::Lanternfolk, Clan::Rustmarch).under(FogOfWar::Off);
    let mut world = quiet(&setup);
    let camp = outpost(&world, THEM);
    let camp = world.hand_camp(camp, US);
    let taken = world.residents(camp).filter(|p| p.uprooted > 0.0);
    let taken: Vec<PersonId> = taken.map(|p| p.id).collect();
    assert!(taken.len() >= 8);
    (world, camp, taken)
}

/// Children who were taken are kept in like the others when they come of age.
#[test]
fn who_comes_of_age_among_others_is_kept_in() {
    let setup = Setup::between(4, Clan::Lanternfolk, Clan::Rustmarch).under(FogOfWar::Off);
    let mut world = quiet(&setup);
    let camp = outpost(&world, THEM);
    let child = world.residents(camp).next().unwrap().id.index();
    world.people[child].years = GROWN - 0.05;
    let camp = world.hand_camp(camp, US);
    assert!(!world.people[child].is_grown());
    for i in 0..3 {
        let guard = world.recruit(
            US,
            camp,
            world.bases[camp.index()].at + Vec2::X * (8.0 + i as f32),
        );
        world.people[guard.index()].profession = Profession::Soldier;
    }
    play(&mut world, 60.0);
    let person = &world.people[child];
    assert!(person.is_grown() && person.uprooted > 0.0);
    assert!(person.tribe == US && person.kept);
}

/// On the way home from a burnt camp nobody runs who walks beside a soldier.
#[test]
fn nobody_runs_beside_a_soldier() {
    let (mut world, camp, taken) = taken();
    let far = world.bases[camp.index()].at * 0.1;
    let who = &mut world.people[taken[0].index()];
    (who.base, who.uprooted, who.kept) = (BaseId(0), UPROOTED, true);
    world.place(Unit::Person(taken[0]), far);
    assert!(world.is_in_the_open(&world.people[taken[0].index()]));
    let guard = world.recruit(US, BaseId(0), far + Vec2::X * (LED - 4.0));
    world.people[guard.index()].profession = Profession::Soldier;
    assert!(!world.is_in_the_open(&world.people[taken[0].index()]));
}

/// Those with closed work they are good at, among many who belong there, settle sooner than those who stand about
/// among their own.
#[test]
fn good_work_among_many_settles_people() {
    let (mut world, _, taken) = taken();
    let who = taken[0].index();
    world.people[who].profession = Profession::Hand;
    let idle = world.ease(&world.people[who]);
    world.people[who].profession = Profession::Miner;
    let digs = world.ease(&world.people[who]);
    assert!(idle < 0.6 && digs > 1.5 * idle, "{digs} against {idle}");
    let gift = |p: &dustline_sim::Person| p.attributes.gift(Profession::Miner);
    let best = taken.iter().map(|id| &world.people[id.index()]);
    let best = best.max_by(|a, b| gift(a).total_cmp(&gift(b))).unwrap().id;
    world.people[best.index()].profession = Profession::Miner;
    assert!(world.ease(&world.people[best.index()]) >= digs);
    // At home there are more of ours.
    world.people[who].profession = Profession::Hand;
    world.people[who].base = BaseId(0);
    assert!(world.ease(&world.people[who]) > 1.5 * idle);
}

/// Captives with closed work sleep there and take nobody's bed.
#[test]
fn captives_sleep_where_they_work() {
    let (mut world, camp, taken) = taken();
    let all = world.sleepers(camp);
    let who = &mut world.people[taken[0].index()];
    assert_eq!(who.profession, Profession::Hand);
    who.profession = Profession::Miner;
    assert_eq!(world.sleepers(camp), all - 1);
    world.people[taken[0].index()].kept = false;
    assert_eq!(world.sleepers(camp), all);
}

/// Some of those who are let go stay of their own accord, but only when their people are no more.
#[test]
fn some_stay_when_their_people_are_no_more() {
    let (mut world, _, people) = taken();
    world.apply(US, &Command::LetGo { people }).unwrap();
    assert!(world.folk(US).all(|p| p.origin == US));

    let setup = Setup::against(4, LandSize::Small, 2, dustline_sim::Difficulty::Normal);
    let mut world = quiet(&setup.under(FogOfWar::Off));
    let camps: Vec<BaseId> = world.bases_of(THEM).map(|b| b.id).collect();
    for camp in camps {
        world.hand_camp(camp, US);
    }
    let strangers = |world: &World| world.folk(US).filter(|p| p.origin == THEM).count();
    let before = strangers(&world);
    let people = world.folk(US).filter(|p| p.origin == THEM && p.is_grown());
    let people: Vec<PersonId> = people.map(|p| p.id).collect();
    world.apply(US, &Command::LetGo { people }).unwrap();
    play(&mut world, DAY * 0.1);
    let stayed = strangers(&world);
    assert!(
        stayed > before / 5 && stayed < before,
        "{stayed} of {before}"
    );
    assert!(
        world
            .folk(US)
            .filter(|p| p.origin == THEM && p.is_grown())
            .all(|p| p.uprooted == 0.0)
    );
}

/// Of those who have nothing to do in a camp some get away, unless enough of ours live there to watch them.
#[test]
fn the_idle_have_to_be_watched() {
    let ran = |guards: usize| {
        let (mut world, camp, taken) = taken();
        for id in &taken {
            let person = &mut world.people[id.index()];
            (person.profession, person.uprooted) = (Profession::Hand, 20.0);
        }
        let at = world.bases[camp.index()].at;
        for _ in 0..guards {
            let guard = world.recruit(US, camp, at + Vec2::X * 10.0);
            world.people[guard.index()].profession = Profession::Soldier;
        }
        let watch = world.watch_over(camp);
        assert_eq!(watch.idle, taken.len());
        assert_eq!(
            watch.loose,
            taken.len().saturating_sub(WATCHED * guards),
            "{guards}"
        );
        let events = play(&mut world, 20.0);
        let ran = events.iter().filter(|e| matches!(e, Event::Ran { .. }));
        ran.count()
    };
    assert_eq!(ran(3), 0);
    assert!(ran(1) > 0);
}
