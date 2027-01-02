//! What a tribe sees and knows, that its leader acts on nothing else, and that the land runs dry.

use dustline_sim::land::Land;
use dustline_sim::replay::Match;
use dustline_sim::rival::{Doctrine, Mind};
use dustline_sim::world::MOISTURE;
use dustline_sim::{
    Attribute, Attributes, BaseId, Clan, Command, Difficulty, FogOfWar, Known, LandSize, Order,
    PersonId, Profession, Refusal, Route, Setup, Sex, Source, Target, TribeId, Unit, VehicleId,
    World,
};
use glam::{Vec2, Vec3};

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

/// The same on level ground without scenery, everybody but the first at home.
fn level() -> World {
    let setup = Setup::duel(1).alone();
    let land = Land::generate(1, LandSize::Small, 2).flattened();
    let mut world = World::on(setup, land);
    world.tribes[1].mind = None;
    world
}

fn play(world: &mut World, seconds: f32) {
    let until = world.seconds() + seconds;
    while world.seconds() < until && !world.is_over() {
        world.tick();
    }
}

fn send(world: &mut World, who: PersonId, to: Vec2) {
    // Whoever is hungry or tired there would soon go home, and the slow would not be there in time.
    let person = &mut world.people[who.index()];
    (person.hunger, person.thirst, person.fatigue) = (0.0, 0.0, 0.0);
    person.attributes = person.attributes.with(Attribute::Swiftness, 1.0);
    person.carrying = None;
    let go = Command::Order {
        units: vec![Unit::Person(who)],
        order: Order::Go { to, engage: false },
    };
    world.apply(US, &go).unwrap();
}

/// How many cells `who` alone adds to what the tribe sees, standing far from home.
fn cells_seen_by(change: impl Fn(&mut dustline_sim::Person)) -> usize {
    let mut world = level();
    let who = &mut world.people[1];
    who.sex = Sex::Man;
    who.attributes = Attributes::usual(Sex::Man);
    change(who);
    let id = who.id;
    let home = world.bases[0].at;
    send(&mut world, id, home * -0.2);
    play(&mut world, 45.0);
    let near = |at: Vec2| at.distance(world.people[id.index()].spot()) < 100.0;
    let (side, chart) = world.chart(US);
    let half = side as f32 / 2.0;
    let middle = |i: usize| (Vec2::new((i % side) as f32, (i / side) as f32) + 0.5 - half) * 8.0;
    let seen = chart
        .iter()
        .enumerate()
        .filter(|(i, known)| **known == Known::Now && near(middle(*i)))
        .filter(|(i, _)| middle(*i).distance(home) > 60.0);
    seen.count()
}

#[test]
fn a_scout_and_good_eyes_see_farther() {
    let hand = cells_seen_by(|_| {});
    let eyes = cells_seen_by(|p| p.attributes = p.attributes.with(Attribute::Wits, 1.3));
    let scout = cells_seen_by(|p| p.profession = Profession::Scout);
    assert!(hand > 40, "{hand}");
    assert!(eyes as f32 > 1.3 * hand as f32, "{eyes} against {hand}");
    assert!(scout as f32 > 1.9 * hand as f32, "{scout} against {hand}");
}

/// A scout comes closer unseen than anybody else, and sees whom he comes to.
#[test]
fn a_scout_sees_without_being_seen() {
    let seen_at = |trade: Profession| {
        let mut world = level();
        world.people[1].profession = trade;
        let who = world.people[1].id;
        let camp = world.bases[1].at;
        let from = world.bases[0].at;
        // To fifty metres before the enemy's camp, and stay there.
        send(&mut world, who, camp + (from - camp).normalize() * 52.0);
        play(&mut world, 110.0);
        let there = world.people[who.index()].spot().distance(camp);
        assert!(there < 56.0, "{there}");
        let report = world.knowledge(US).report(BaseId(1)).copied();
        let live_there = world.folk(THEM).count();
        (world.sees(THEM, Target::Person(who)), report, live_there)
    };
    let (seen, report, live_there) = seen_at(Profession::Scout);
    assert!(!seen, "the scout is seen");
    let report = report.expect("the scout sees the camp");
    assert!(report.exact);
    assert_eq!(report.people, live_there);
    let (_, report, _) = seen_at(Profession::Hand);
    assert!(report.is_none_or(|r| !r.exact), "only scouts count");
}

/// What was seen stays known as it was; what happens there since is not.
#[test]
fn what_is_out_of_sight_is_remembered_as_it_was() {
    let mut world = level();
    let camp = world.bases[1].at;
    assert_eq!(world.known(US, camp), Known::No);
    assert!(!world.sees(US, Target::Building(world.bases[1].camp)));
    assert_eq!(world.standings(US)[1].count, None);
    let attack = |world: &World| Command::Order {
        units: vec![Unit::Person(PersonId(1))],
        order: Order::Attack {
            target: Target::Building(world.bases[1].camp),
        },
    };
    let order = attack(&world);
    assert_eq!(world.apply(US, &order), Err(Refusal::Unexplored));

    world.people[1].profession = Profession::Scout;
    send(&mut world, PersonId(1), camp * 0.6);
    play(&mut world, 100.0);
    assert_eq!(world.known(US, camp), Known::Now);
    let count = world.standings(US)[1].count.unwrap();
    assert!(count.exact && count.people > 0);

    let home = world.bases[0].at;
    send(&mut world, PersonId(1), home);
    play(&mut world, 100.0);
    assert_eq!(world.known(US, camp), Known::Before);
    let old = world.knowledge(US).report(BaseId(1)).copied().unwrap();
    // More people come, and nobody of ours can tell.
    for _ in 0..20 {
        world.recruit(THEM, BaseId(1), camp);
    }
    play(&mut world, 10.0);
    assert_eq!(world.knowledge(US).report(BaseId(1)), Some(&old));
    assert!(world.view(US).nearest_camp(home).is_some());
    let order = attack(&world);
    assert_eq!(world.apply(US, &order), Ok(()));
}

/// Hills and ruins hide what is behind them, and high ground shows more.
#[test]
fn the_land_hides_and_shows() {
    let world = quiet(&Setup::against(3, LandSize::Medium, 2, Difficulty::Normal));
    let flat = {
        let land = Land::generate(3, LandSize::Medium, 3).flattened();
        World::on(world.setup.clone(), land)
    };
    let seen = |world: &World| {
        let (_, chart) = world.chart(US);
        chart.iter().filter(|known| **known == Known::Now).count()
    };
    assert!(seen(&world) < seen(&flat), "nothing hides anything");
}

/// Nothing a leader does depends on what its tribe has not seen: with everything out of sight
/// changed, it gives the same commands.
#[test]
fn a_mind_acts_on_nothing_its_tribe_has_not_seen() {
    let mut game = Match::new(&Setup::duel(5));
    game.world.tribes[0].mind = Some(Mind::new(Doctrine::WARLORDS));
    let world_known = |world: &World, tribe, foe| world.view(tribe).clan(foe);
    let (mut compared, mut unmet) = (0, 0);
    for _ in 0..16 {
        play(&mut game.world, 60.0);
        if game.world.is_over() {
            break;
        }
        for tribe in [US, THEM] {
            let mut other = Match::load(&game.save().unwrap()).unwrap().world;
            let hidden = |world: &World, target| !world.sees(tribe, target);
            // A place nobody of the tribe looks at.
            let side = other.land.size() / 2.0;
            let corner = [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)]
                .map(|(x, y)| Vec2::new(x, y) * (side - 30.0))
                .into_iter()
                .find(|at| other.known(tribe, *at) != Known::Now);
            let Some(corner) = corner else { continue };
            // Which people the others are, for as long as nobody saw anything of theirs.
            let foe = TribeId(1 - tribe.0);
            if world_known(&other, tribe, foe).is_none() {
                other.tribes[foe.index()].clan = Clan::Thornwell;
                unmet += 1;
            }
            for i in 0..other.people.len() {
                let id = other.people[i].id;
                if other.people[i].tribe != tribe && hidden(&other, Target::Person(id)) {
                    let person = &mut other.people[i];
                    person.at = Vec3::new(corner.x, 0.0, corner.y);
                    person.profession = Profession::Soldier;
                    person.skill = 1.0;
                    compared += 1;
                }
            }
            for i in 0..other.vehicles.len() {
                let id = other.vehicles[i].id;
                if other.vehicles[i].tribe != tribe && hidden(&other, Target::Vehicle(id)) {
                    other.vehicles[i].route = None;
                    other.vehicles[i].at = Vec3::new(corner.x, 0.0, corner.y);
                }
            }
            for i in 0..other.buildings.len() {
                let id = other.buildings[i].id;
                if other.buildings[i].tribe != tribe && hidden(&other, Target::Building(id)) {
                    other.buildings[i].gone = true;
                }
            }
            for i in 0..other.deposits.len() {
                if other.known(tribe, other.deposits[i].at) != Known::Now {
                    other.deposits[i].amount = 1.0;
                }
            }
            let world = &game.world;
            let mut mind = world.tribes[tribe.index()].mind.clone().unwrap();
            let mut twin = mind.clone();
            for _ in 0..4 {
                assert_eq!(
                    mind.think(world, tribe),
                    twin.think(&other, tribe),
                    "{} at {} s",
                    world.clan(tribe).name(),
                    world.seconds()
                );
            }
        }
    }
    assert!(compared > 200, "only {compared} were hidden");
    assert!(unmet > 3, "they knew each other after {unmet} minutes");
}

/// Which people a neighbour is, is learned by seeing something of theirs, and never forgotten.
#[test]
fn a_neighbour_is_known_once_seen() {
    let mut world = level();
    assert_eq!(world.view(US).clan(US), Some(Clan::Lanternfolk));
    assert_eq!(world.view(US).clan(THEM), None);
    assert_eq!(world.standings(US)[1].clan, None);
    let (home, camp) = (world.bases[0].at, world.bases[1].at);
    send(&mut world, PersonId(1), camp * 0.6);
    play(&mut world, 100.0);
    assert_eq!(world.view(US).clan(THEM), Some(Clan::Rustmarch));
    send(&mut world, PersonId(1), home);
    play(&mut world, 100.0);
    assert_eq!(world.standings(US)[1].clan, Some(Clan::Rustmarch));
    // Without fog nobody hides who they are.
    let clear = quiet(&Setup::duel(3).under(FogOfWar::Off));
    assert_eq!(clear.view(US).clan(THEM), Some(Clan::Rustmarch));
}

/// Enemies know nothing of the player at first, look for them and find them.
#[test]
fn a_mind_finds_the_player_by_scouting() {
    for seed in [2, 4] {
        let mut world = World::new(&Setup::duel(seed));
        assert!(world.view(THEM).nearest_camp(Vec2::ZERO).is_none());
        play(&mut world, 60.0);
        assert!(world.view(THEM).nearest_camp(Vec2::ZERO).is_none());
        let until = 700.0;
        while world.view(THEM).nearest_camp(Vec2::ZERO).is_none() && world.seconds() < until {
            world.tick();
        }
        assert!(world.seconds() < until, "seed {seed}: nobody was found");
        let found = world
            .view(THEM)
            .nearest_camp(Vec2::ZERO)
            .expect("just found");
        assert!(world.knowledge(THEM).report(found.base).is_some());
    }
}

/// Without fog everything is in sight, and the sites are known from a map before anybody went.
#[test]
fn less_fog_shows_more() {
    let clear = quiet(&Setup::duel(3).under(FogOfWar::Off));
    assert!(clear.chart(US).1.iter().all(|known| *known == Known::Now));
    assert!(clear.sees(US, Target::Building(clear.bases[1].camp)));
    assert_eq!(clear.standings(US)[1].count.unwrap().people, 30);

    let haul = Command::Haul {
        vehicle: VehicleId(0),
        route: Route {
            from: Source::Site(2),
            to: BaseId(0),
            good: None,
        },
    };
    let mut mapped = quiet(&Setup::duel(3).under(FogOfWar::Mapped));
    assert!(!mapped.sees(US, Target::Building(mapped.bases[1].camp)));
    assert_eq!(mapped.apply(US, &haul), Ok(()));
    let mut unknown = quiet(&Setup::duel(3));
    assert_eq!(unknown.apply(US, &haul), Err(Refusal::Unexplored));
}

/// What is taken from the land never comes back, and the air dries out too.
#[test]
fn the_land_runs_dry_for_good() {
    let mut world = World::new(&Setup::duel(4));
    world.tribes[0].mind = Some(Mind::new(Doctrine::STEADY));
    let mut dry = vec![false; world.deposits.len()];
    let mut before = f32::INFINITY;
    let sites = dry.len();
    assert_eq!(world.humidity(), 1.0);
    while world.seconds() < 1500.0 && !world.is_over() {
        for _ in 0..200 {
            world.tick();
        }
        let left: f32 = world.deposits[..sites].iter().map(|d| d.amount).sum();
        let all = left + world.moisture;
        assert!(all <= before, "{all} after {before}");
        before = all;
        for (deposit, dry) in world.deposits[..sites].iter().zip(&mut dry) {
            assert!(!*dry || deposit.amount == 0.0, "it filled up again");
            *dry |= deposit.amount == 0.0;
        }
    }
    assert!(dry.iter().any(|dry| *dry), "nothing was used up");
    assert!(world.moisture < 2.0 * MOISTURE);
    // When the air is dry, condensers give nothing.
    world.moisture = 0.0;
    assert_eq!(world.humidity(), 0.0);
}

/// A scout's count is not undone by somebody who saw a few of them, and a camp is worth more than
/// those who stand in it.
#[test]
fn a_glimpse_does_not_undo_a_count() {
    let mut world = level();
    for person in world.people.iter_mut().filter(|p| p.tribe == THEM).take(12) {
        person.profession = Profession::Soldier;
    }
    let camp = world.bases[1].at;
    let near = camp + (world.bases[0].at - camp).normalize();
    world.people[1].profession = Profession::Scout;
    send(&mut world, PersonId(1), near * 0.6);
    play(&mut world, 100.0);
    let counted = *world.knowledge(US).report(BaseId(1)).unwrap();
    assert!(counted.exact && counted.soldiers > 7, "{counted:?}");
    let memory = world.view(US).camps().next().unwrap();
    assert!(world.view(US).defence(memory) > 1.2 * counted.power);
    // The scout goes home, and another looks from afar.
    let home = world.bases[0].at;
    send(&mut world, PersonId(1), home);
    let awake = |p: &&dustline_sim::Person| p.is_up() && p.is_grown() && p.id != PersonId(1);
    let other = world.folk(US).find(awake).unwrap().id;
    send(&mut world, other, camp + (home - camp).normalize() * 38.0);
    play(&mut world, 110.0);
    let since = *world.knowledge(US).report(BaseId(1)).unwrap();
    assert!(since.soldiers >= counted.soldiers, "{since:?}");
}
