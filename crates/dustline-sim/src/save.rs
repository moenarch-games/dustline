//! Leaving a match and going on with it later: the whole state as text, so that nothing has to be
//! played again. What was loaded goes on exactly as if it had never been left.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use serde::{Deserialize, Serialize};
use std::fmt;

use crate::building::{Base, Building};
use crate::command::Command;
use crate::hash::Chance;
use crate::ids::{TribeId, Unit};
use crate::land::Land;
use crate::nav::Nav;
use crate::people::Person;
use crate::physics::Physics;
use crate::replay::{Match, VERSION};
use crate::setup::Setup;
use crate::sight::{Knowledge, Vistas};
use crate::vehicle::Vehicle;
use crate::world::{Deposit, Site, TICKS_PER_SECOND, Tribe, World};

const GAME: &str = "dustline";

/// What can be said about a save without loading it. Every version of the game writes it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Header {
    game: String,
    pub version: u32,
}

/// Why a save cannot be loaded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SaveError {
    /// It is something else, or only a part of a save.
    Unreadable(String),
    /// Another version of the game wrote it, under whose rules it would go on differently.
    OtherVersion(u32),
    /// It does not fit together.
    Damaged(String),
}

impl fmt::Display for SaveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unreadable(why) => write!(f, "this is no saved match: {why}"),
            Self::OtherVersion(version) => write!(
                f,
                "the match was saved by another version of the game ({version}, this is {VERSION})"
            ),
            Self::Damaged(why) => write!(f, "the saved match is damaged: {why}"),
        }
    }
}

impl std::error::Error for SaveError {}

/// Everything about a match that its setup does not give.
#[derive(Serialize, Deserialize)]
struct State {
    tick: u64,
    tribes: Vec<Tribe>,
    people: Vec<Person>,
    vehicles: Vec<Vehicle>,
    buildings: Vec<Building>,
    bases: Vec<Base>,
    deposits: Vec<Deposit>,
    sites: Vec<Site>,
    moisture: f32,
    known: Vec<Knowledge>,
    winner: Option<TribeId>,
    chance: Chance,
    /// The bodies, as physics-engine writes them.
    bodies: String,
}

#[derive(Serialize, Deserialize)]
struct Save {
    #[serde(flatten)]
    header: Header,
    setup: Setup,
    /// The state's hash, checked after loading.
    hash: u64,
    commands: Vec<(u64, TribeId, Command)>,
    state: State,
}

/// What a save says about its match, to be shown before it is loaded.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Outline {
    pub setup: Setup,
    state: Progress,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
struct Progress {
    tick: u64,
}

impl Outline {
    /// Seconds played.
    #[must_use]
    pub fn seconds(&self) -> u64 {
        self.state.tick / u64::from(TICKS_PER_SECOND)
    }
}

/// Reads what `text` is a save of.
///
/// # Errors
///
/// If this game cannot go on with it.
pub fn outline(text: &str) -> Result<Outline, SaveError> {
    let unreadable = |error: serde_json::Error| SaveError::Unreadable(error.to_string());
    let header: Header = serde_json::from_str(text).map_err(unreadable)?;
    if header.game != GAME {
        return Err(SaveError::Unreadable("another game wrote it".into()));
    }
    if header.version != VERSION {
        return Err(SaveError::OtherVersion(header.version));
    }
    serde_json::from_str(text).map_err(unreadable)
}

impl Match {
    /// The match as it is now. Nothing about it changes.
    ///
    /// # Errors
    ///
    /// If the engine cannot write its bodies down.
    pub fn save(&self) -> Result<String, String> {
        let world = &self.world;
        let save = Save {
            header: Header {
                game: GAME.into(),
                version: VERSION,
            },
            setup: world.setup.clone(),
            hash: world.hash(),
            commands: self.commands.clone(),
            state: State {
                tick: world.tick,
                tribes: world.tribes.clone(),
                people: world.people.clone(),
                vehicles: world.vehicles.clone(),
                buildings: world.buildings.clone(),
                bases: world.bases.clone(),
                deposits: world.deposits.clone(),
                sites: world.sites.clone(),
                moisture: world.moisture,
                known: world.known.clone(),
                winner: world.winner,
                chance: world.chance.clone(),
                bodies: BASE64.encode(world.physics.save()?),
            },
        };
        serde_json::to_string(&save).map_err(|error| error.to_string())
    }

    /// The match [`Self::save`] wrote.
    ///
    /// # Errors
    ///
    /// Why it cannot go on; no match is half loaded.
    pub fn load(text: &str) -> Result<Self, SaveError> {
        outline(text)?;
        let damaged = |why: &dyn fmt::Display| SaveError::Damaged(why.to_string());
        let save: Save = serde_json::from_str(text).map_err(|error| damaged(&error))?;
        let (setup, state) = (save.setup, save.state);
        if setup != setup.clone().fitted()
            || state.tribes.len() != setup.tribes()
            || state.known.len() != setup.tribes()
        {
            return Err(damaged(&"its tribes do not fit its land"));
        }
        let clans = state.tribes.iter().map(|tribe| tribe.clan);
        if !clans.eq(setup.clans()) {
            return Err(damaged(&"its tribes are not those it began with"));
        }
        let land = Land::generate(setup.seed, setup.land, setup.tribes());
        let bodies = BASE64
            .decode(&state.bodies)
            .map_err(|error| damaged(&error))?;
        let mut nav = Nav::new(&land);
        for building in state.buildings.iter().filter(|b| !b.gone) {
            nav.block(&building.footprint());
        }
        let people = state
            .people
            .iter()
            .filter(|p| p.is_here() && p.is_outside());
        let vehicles = state.vehicles.iter().filter(|v| !v.gone);
        let physics = Physics::restore(
            &bodies,
            &land,
            people
                .map(|p| Unit::Person(p.id))
                .chain(vehicles.map(|v| Unit::Vehicle(v.id))),
            state.buildings.iter().filter(|b| !b.gone).map(|b| b.id.0),
        )
        .map_err(|error| damaged(&error))?;
        let world = World {
            setup,
            tick: state.tick,
            tribes: state.tribes,
            people: state.people,
            vehicles: state.vehicles,
            buildings: state.buildings,
            bases: state.bases,
            deposits: state.deposits,
            sites: state.sites,
            moisture: state.moisture,
            vistas: Vistas::new(&land),
            land,
            known: state.known,
            winner: state.winner,
            nav,
            searches: 0,
            physics,
            chance: state.chance,
            events: Vec::new(),
        };
        if world.hash() != save.hash {
            return Err(damaged(&"its state does not match its hash"));
        }
        Ok(Self {
            world,
            commands: save.commands,
        })
    }
}
