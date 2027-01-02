//! Matches between several tribes, how well the levels of difficulty play, and saves.

use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

use dustline_sim::land::LandSize;
use dustline_sim::replay::{Match, VERSION};
use dustline_sim::rival::{Doctrine, Mind};
use dustline_sim::save::SaveError;
use dustline_sim::{Clan, Difficulty, Event, FogOfWar, Setup, TICKS_PER_SECOND, TribeId, World};

const US: TribeId = TribeId(0);
const THEM: TribeId = TribeId(1);

/// A match in which `doctrine` gives the first tribe's commands.
fn led(setup: &Setup, doctrine: Doctrine) -> World {
    let mut world = World::new(setup);
    world.tribes[0].mind = Some(Mind::new(doctrine));
    world
}

fn play(world: &mut World, seconds: f32) {
    while world.seconds() < seconds && !world.is_over() {
        world.tick();
    }
}

/// Three tribes fight until one is left, and the enemies of the player fight each other too.
#[test]
fn three_tribes_fight_until_one_is_left() {
    std::thread::scope(|scope| {
        for seed in [1, 2, 3] {
            scope.spawn(move || {
                let setup = Setup::against(seed, LandSize::Medium, 2, Difficulty::Normal);
                let mut world = led(&setup, Doctrine::STEADY);
                let mut between_enemies = 0;
                let mut defeated = Vec::new();
                while !world.is_over() && world.seconds() < 7200.0 {
                    world.tick();
                    for event in world.take_events() {
                        match event {
                            Event::Shot { by, against, .. } => {
                                assert_ne!(by, against, "seed {seed}: they shoot their own");
                                between_enemies += u32::from(by != US && against != US);
                            }
                            Event::Defeated { tribe, .. } => defeated.push(tribe),
                            _ => {}
                        }
                    }
                }
                let winner = world
                    .winner
                    .unwrap_or_else(|| panic!("seed {seed}: no winner"));
                assert_eq!(defeated.len(), 2, "seed {seed}");
                assert!(!defeated.contains(&winner), "seed {seed}");
                assert!(between_enemies > 50, "seed {seed}: {between_enemies} shots");
                let alive = world.standings(US);
                assert_eq!(alive.iter().filter(|s| s.defeat.is_none()).count(), 1);
            });
        }
    });
}

/// With the player's tribe out of it, the others go on until one of them has won.
#[test]
fn the_others_go_on_when_the_player_is_defeated() {
    let setup = Setup::against(2, LandSize::Medium, 2, Difficulty::Hard);
    let mut world = World::new(&setup);
    while world.tribes[0].defeat.is_none() && world.seconds() < 3600.0 {
        world.tick();
    }
    assert!(world.tribes[0].defeat.is_some());
    if !world.is_over() {
        let until = world.seconds() + 60.0;
        play(&mut world, until);
        assert_ne!(world.winner, Some(US));
        assert!(world.folk(US).count() == 0, "the defeated are still there");
    }
}

/// The levels differ in how well they play: the careful player, at the head of each people in turn,
/// beats easy tribes more often than hard ones. Fewer matches turn on chance: of 500 on 2026-12-27 it won 87 %
/// against easy, 48 against normal and 42 against hard.
#[test]
fn difficulty_decides_who_wins() {
    let won = |doctrine: Doctrine, skill| {
        let next = AtomicU64::new(1);
        let won = AtomicUsize::new(0);
        std::thread::scope(|scope| {
            for _ in 0..std::thread::available_parallelism().map_or(4, usize::from) {
                scope.spawn(|| {
                    loop {
                        let seed = next.fetch_add(1, Ordering::Relaxed);
                        if seed > 12 {
                            break;
                        }
                        let clan = Clan::ALL[seed as usize % Clan::ALL.len()];
                        let mut setup = Setup::against(seed, LandSize::Small, 1, skill);
                        setup.clan = clan;
                        let mut world = led(&setup.fitted(), doctrine);
                        play(&mut world, 7200.0);
                        assert!(world.is_over(), "nobody won with seed {seed}");
                        won.fetch_add(usize::from(world.winner == Some(US)), Ordering::Relaxed);
                    }
                });
            }
        });
        won.into_inner()
    };
    let steady = Doctrine::STEADY;
    let (easy, hard) = (won(steady, Difficulty::Easy), won(steady, Difficulty::Hard));
    assert!(
        easy >= 6 && easy > hard,
        "{easy} against easy, {hard} against hard"
    );
    // The leader of a hard tribe beats that of an ordinary one: nothing else sets them apart.
    let hard = won(Doctrine::WARLORDS, Difficulty::Normal);
    assert!(
        hard >= 7,
        "a hard leader won {hard} of 12 against ordinary ones"
    );
}

/// Left alone, a tribe of any level feeds itself for as long as a long match lasts.
#[test]
fn no_level_starves_by_itself() {
    std::thread::scope(|scope| {
        for skill in Difficulty::ALL {
            scope.spawn(move || {
                let setup = Setup::against(4, LandSize::Small, 1, skill);
                let mut world = led(&setup, Doctrine::PEACEFUL);
                world.tribes[1].mind.as_mut().unwrap().doctrine = Doctrine {
                    raids: None,
                    strike_size: usize::MAX,
                    ..Doctrine::of(skill)
                };
                play(&mut world, 2400.0);
                let people = world.folk(THEM).count();
                assert!(people > 28, "{skill:?}: {people} are left");
            });
        }
    });
}

/// A match that is saved and loaded goes on exactly as if it had not been left.
#[test]
fn a_saved_match_goes_on_the_same() {
    let setup = Setup {
        seed: 5,
        land: LandSize::Medium,
        clan: Clan::Thornwell,
        rivals: vec![Difficulty::Hard.into(), Difficulty::Normal.into()],
        fog: FogOfWar::Unknown,
        outposts: true,
    };
    let mut kept = Match::new(&setup);
    kept.world.tribes[0].mind = Some(Mind::new(Doctrine::STEADY));
    // Into the raids, with people hurt, vehicles on the road and buildings half finished.
    play(&mut kept.world, 330.0);
    let saved = kept.save().unwrap();
    let outline = dustline_sim::save::outline(&saved).unwrap();
    assert_eq!(outline.setup, setup);
    let mut loaded = Match::load(&saved).unwrap();
    assert_eq!(loaded.world.hash(), kept.world.hash());
    kept.world.take_events();
    for tick in 0..TICKS_PER_SECOND * 240 {
        kept.world.tick();
        loaded.world.tick();
        assert_eq!(loaded.world.hash(), kept.world.hash(), "after {tick} ticks");
        assert_eq!(loaded.world.take_events(), kept.world.take_events());
    }
    // And a save of the loaded match is as good as one of the match itself.
    assert_eq!(loaded.save().unwrap(), kept.save().unwrap());
}

#[test]
fn a_save_that_does_not_belong_here_is_refused() {
    let game = Match::new(&Setup::duel(1));
    let saved = game.save().unwrap();
    let refusal = |text: &str| Match::load(text).err().expect("it was loaded");

    let version = format!("\"version\":{VERSION}");
    assert!(saved.contains(&version));
    let old = saved.replacen(&version, "\"version\":1", 1);
    assert_eq!(refusal(&old), SaveError::OtherVersion(1));
    // One of a version whose state looks nothing like today's.
    let older = "{\"game\":\"dustline\",\"version\":1,\"seed\":4}";
    assert_eq!(refusal(older), SaveError::OtherVersion(1));

    for text in ["", "not a save", "{\"game\":\"chess\",\"version\":2}"] {
        assert!(matches!(refusal(text), SaveError::Unreadable(_)), "{text}");
    }
    let cut = &saved[..saved.len() / 2];
    assert!(matches!(refusal(cut), SaveError::Unreadable(_)));
    let meddled = saved.replacen("\"morale\":0.", "\"morale\":0.9", 1);
    assert_ne!(meddled, saved);
    assert!(matches!(refusal(&meddled), SaveError::Damaged(_)));
}

/// The same commands give the match they always gave under this version of the rules. When this
/// fails, a rule has changed: raise `replay::VERSION`, then put the new pair here.
#[test]
fn the_version_goes_up_with_the_rules() {
    let setup = Setup {
        seed: 7,
        land: LandSize::Medium,
        clan: Clan::Saltwalkers,
        rivals: vec![Difficulty::Hard.into(), Difficulty::Easy.into()],
        fog: FogOfWar::Unknown,
        outposts: true,
    };
    let mut world = led(&setup, Doctrine::STEADY);
    play(&mut world, 420.0);
    let known = (14, 0xdefc_7b4d_b942_d713);
    assert_eq!((VERSION, world.hash()), known, "{:#018x}", world.hash());
}
