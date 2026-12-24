//! A match as its seed and the player's commands, which is what a save or a shared match is.

use serde::{Deserialize, Serialize};

use crate::command::{Command, Refusal};
use crate::ids::TribeId;
use crate::world::World;

/// Raised whenever the same commands no longer give the same match.
pub const VERSION: u32 = 1;

/// Everything needed to play a match again.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Record {
    pub version: u32,
    pub seed: u64,
    pub ticks: u64,
    /// Every accepted command from outside, whose it was and the tick it was given at.
    pub commands: Vec<(u64, TribeId, Command)>,
}

/// A world and the record of how it came about. Tribes led by a mind give their commands inside
/// [`World::tick`] and need no record.
pub struct Match {
    pub world: World,
    commands: Vec<(u64, TribeId, Command)>,
}

impl Match {
    #[must_use]
    pub fn new(seed: u64) -> Self {
        Self {
            world: World::new(seed),
            commands: Vec::new(),
        }
    }

    /// Applies `command` for `tribe` and records it.
    ///
    /// # Errors
    ///
    /// Why it is refused.
    pub fn apply(&mut self, tribe: TribeId, command: Command) -> Result<(), Refusal> {
        self.world.apply(tribe, &command)?;
        self.commands.push((self.world.tick, tribe, command));
        Ok(())
    }

    #[must_use]
    pub fn record(&self) -> Record {
        Record {
            version: VERSION,
            seed: self.world.seed,
            ticks: self.world.tick,
            commands: self.commands.clone(),
        }
    }

    /// Plays `record` again up to where it was taken.
    ///
    /// # Errors
    ///
    /// Why the record does not belong to this version of the game.
    pub fn resume(record: Record) -> Result<Self, String> {
        if record.version != VERSION {
            return Err("the match is from another version of the game".into());
        }
        let mut this = Self::new(record.seed);
        let mut commands = record.commands.into_iter().peekable();
        loop {
            while let Some((_, tribe, command)) =
                commands.next_if(|(tick, ..)| *tick == this.world.tick)
            {
                this.apply(tribe, command)
                    .map_err(|refusal| format!("the record is damaged: {refusal}"))?;
            }
            if this.world.tick >= record.ticks || this.world.is_over() {
                break;
            }
            this.world.tick();
        }
        this.world.take_events();
        Ok(this)
    }
}
