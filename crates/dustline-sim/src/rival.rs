//! Tribes led by the simulation. A [`Mind`] knows of the others what its tribe has seen, reads it
//! through [`World::view`] alone and answers with the same [`Command`]s as a player; it gets
//! nothing for free. Its [`Doctrine`] says what kind of leader it is
//! and how good a one: the levels of difficulty are doctrines. Its [`Bent`] is what it makes of the
//! clan it leads, on every level alike.

mod bent;
mod economy;
mod war;

use serde::{Deserialize, Serialize};

use crate::command::Command;
use crate::ids::TribeId;
use crate::people::Person;
use crate::setup::Difficulty;
use crate::world::World;
pub use bent::Bent;
use war::{Party, Rumour};

/// Ticks between two thoughts of the quickest.
pub const THINKS_EVERY: u64 = 30;

/// What kind of leader somebody is.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Doctrine {
    /// It decides something on each so many-th thought: how quick it is.
    pub tempo: u32,
    /// The share of the tribe that is to be soldiers.
    pub soldiers: f32,
    /// The share of its women it arms at most: whoever sends them all to die has no children.
    pub armed_women: f32,
    /// Soldiers it teaches before anything but two farmers.
    pub arms_first: usize,
    pub medics: usize,
    pub nurses: usize,
    pub scavengers: usize,
    /// The share of those it arms who shoot from afar.
    pub marksmen: f32,
    /// Miners it has whoever they are. Whoever might run and has no other work in the camp digs too.
    pub miners: usize,
    /// How many people it thinks one farmer feeds.
    pub mouths: usize,
    /// Seconds until the first raid and between raids; `None` never raids.
    pub raids: Option<(f32, f32)>,
    pub raid_size: usize,
    /// Raids it has out at once.
    pub parties: usize,
    /// Rested soldiers it wants before it goes for an enemy's camp, and how much stronger than
    /// that enemy they are to be.
    pub strike_size: usize,
    pub advantage: f32,
    /// The share of them that stays at home then, while there is a third tribe.
    pub guard: f32,
    pub posts: usize,
    pub trucks: usize,
    pub buggies: usize,
    /// Whether it buys plates for those who fight.
    pub plates: bool,
    /// Whom it sends to look around, when it does not see everything.
    pub scouts: usize,
    /// Seconds after which it starts a second base at a contested site.
    pub expands: Option<f32>,
    /// Whether it looks before it leaps: it goes for the enemy it can beat instead of the nearest,
    /// raids where few defend, breaks a losing fight off and keeps trucks out of one.
    pub weighs: bool,
    /// Whether it meets an attack with everybody together, calls its raiders back for that, and keeps
    /// raiders from places that are guarded.
    pub covers: bool,
    /// Whether it posts guards where it hauls as soon as others were seen there, and leaves the guns
    /// that go with its trucks there when it raids.
    pub escorts: bool,
    /// How likely to run within a day whoever it took may be to work outside the camp.
    pub trusts: f32,
    /// Whether it introduces those to each other whose children would be good at something.
    pub matches: bool,
}

impl Doctrine {
    /// An ordinary enemy: raids early and often, and attacks late.
    pub const RAIDERS: Self = Self {
        tempo: 2,
        soldiers: 0.24,
        armed_women: 0.3,
        arms_first: 0,
        medics: 1,
        nurses: 1,
        scavengers: 1,
        marksmen: 0.25,
        miners: 0,
        mouths: 6,
        raids: Some((280.0, 150.0)),
        raid_size: 5,
        parties: 1,
        strike_size: 20,
        advantage: 1.7,
        guard: 0.2,
        posts: 2,
        trucks: 2,
        buggies: 1,
        plates: true,
        scouts: 1,
        expands: None,
        weighs: true,
        covers: false,
        escorts: false,
        trusts: 0.15,
        matches: false,
    };

    /// Slow to decide, few soldiers, raids at random and waits long before it dares. It makes little of the
    /// finer trades.
    pub const DRIFTERS: Self = Self {
        tempo: 4,
        nurses: 0,
        scavengers: 0,
        marksmen: 0.0,
        soldiers: 0.14,
        armed_women: 0.5,
        raids: Some((480.0, 280.0)),
        raid_size: 3,
        strike_size: 24,
        advantage: 2.6,
        guard: 0.4,
        trucks: 1,
        buggies: 0,
        plates: false,
        weighs: false,
        trusts: 1.0,
        ..Self::RAIDERS
    };

    /// Arms early and spends nothing on guns on wheels but what its people are made for. It meets an
    /// attack with everybody together, holds the sites it hauls from, raids late, and waits
    /// until it is twice as strong as a camp, for people at home beat as many who come. Then it sees
    /// that through: who turns back is shot on the way.
    pub const WARLORDS: Self = Self {
        tempo: 1,
        soldiers: 0.5,
        armed_women: 0.3,
        raids: Some((700.0, 400.0)),
        raid_size: 4,
        strike_size: 26,
        advantage: 2.0,
        guard: 0.25,
        posts: 2,
        trucks: 2,
        buggies: 0,
        scouts: 1,
        expands: Some(1500.0),
        weighs: false,
        covers: false,
        escorts: true,
        matches: true,
        ..Self::RAIDERS
    };

    /// Feeds and houses its people and hauls with one truck, and never fights.
    pub const PEACEFUL: Self = Self {
        soldiers: 0.0,
        raids: None,
        strike_size: usize::MAX,
        trucks: 1,
        buggies: 0,
        ..Self::RAIDERS
    };

    /// A careful player: feeds everybody, arms steadily and strikes with all it has.
    pub const STEADY: Self = Self {
        tempo: 1,
        soldiers: 0.46,
        armed_women: 0.25,
        raids: None,
        strike_size: 15,
        advantage: 1.25,
        buggies: 2,
        scouts: 2,
        matches: true,
        ..Self::RAIDERS
    };

    /// A player who is still learning: slow, with some soldiers, who attacks the nearest camp.
    pub const LEARNING: Self = Self {
        tempo: 4,
        soldiers: 0.26,
        armed_women: 0.6,
        raids: None,
        strike_size: 14,
        advantage: 1.5,
        trucks: 1,
        buggies: 0,
        weighs: false,
        ..Self::RAIDERS
    };

    #[must_use]
    pub const fn of(skill: Difficulty) -> Self {
        match skill {
            Difficulty::Easy => Self::DRIFTERS,
            Difficulty::Normal => Self::RAIDERS,
            Difficulty::Hard => Self::WARLORDS,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Mind {
    pub doctrine: Doctrine,
    thoughts: u32,
    parties: Vec<Party>,
    rumours: Vec<Rumour>,
    /// The second of the match before which nobody is sent out.
    rests_until: f32,
}

/// After so many seconds a tribe stops sparing those its future hangs on.
const DESPERATE: f32 = 2400.0;

/// Fewer grown women or men than this, and a tribe keeps them at home until the children are grown.
const FRAIL: usize = 5;

/// Whether `tribe` has so few women or men left that its future hangs on them.
fn is_frail(world: &World, tribe: TribeId) -> bool {
    let census = world.census(tribe);
    census.women.min(census.men) < FRAIL && census.has_future()
}

fn is_fresh(person: &Person) -> bool {
    person.is_soldier()
        && person.is_up()
        && person.order.is_none()
        && !person.kept
        && person.carrying.is_none()
        && person.health > 65.0
        && person.hunger < 0.6
        && person.thirst < 0.6
        && person.fatigue < 0.7
}

impl Mind {
    #[must_use]
    pub fn new(doctrine: Doctrine) -> Self {
        Self {
            doctrine,
            thoughts: 0,
            parties: Vec::new(),
            rumours: Vec::new(),
            rests_until: doctrine.raids.map_or(0.0, |(first, _)| first),
        }
    }

    /// The leader of an enemy tribe.
    #[must_use]
    pub fn rival(skill: Difficulty) -> Self {
        Self::new(Doctrine::of(skill))
    }

    /// The commands `tribe` gives now. To be asked every [`THINKS_EVERY`] ticks.
    pub fn think(&mut self, world: &World, tribe: TribeId) -> Vec<Command> {
        let doctrine = self.doctrine;
        self.doctrine = doctrine.suited(world.clan(tribe));
        let orders = self.decide(world, tribe);
        self.doctrine = doctrine;
        orders
    }

    fn decide(&mut self, world: &World, tribe: TribeId) -> Vec<Command> {
        let mut orders = Vec::new();
        self.thoughts += 1;
        if !self.thoughts.is_multiple_of(self.doctrine.tempo.max(1)) {
            return orders;
        }
        let home = world
            .bases_of(tribe)
            .max_by_key(|base| (world.residents(base.id).count(), std::cmp::Reverse(base.id)))
            .map(|base| base.id);
        if let Some(home) = home {
            self.train(world, tribe, home, &mut orders);
            self.teach_the_young(world, home, &mut orders);
            self.let_out(world, tribe, &mut orders);
            for base in world.bases_of(tribe) {
                self.build(world, base.id, base.id == home, &mut orders);
            }
            self.introduce(world, tribe, home, &mut orders);
            self.motor_pool(world, tribe, home, &mut orders);
            self.outfit(world, tribe, &mut orders);
            self.expand(world, tribe, home, &mut orders);
        }
        self.war(world, tribe, home, &mut orders);
        orders
    }
}
