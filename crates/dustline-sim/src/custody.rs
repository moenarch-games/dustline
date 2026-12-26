//! The unwilling: whoever was taken from their own people may run away until they have settled.
//!
//! Only from *open* work, though: out on the land, where nobody sees them go. In the camp and in its
//! buildings they are under everybody's eyes, and nobody runs. Whoever is taken is kept at the
//! camp ([`Person::kept`]) until their leader lets them out.

use crate::combat::HOMELAND;
use crate::ids::Unit;
use crate::people::{DAY, Person, Place, Profession, Task};
use crate::world::{Event, World};

/// How likely somebody is to run within a day of open work whose tribe mourned nobody when it was
/// taken; what it mourned comes on top. It fades as they settle ([`crate::people::SETTLING`]).
pub const UPROOTED: f32 = 0.2;

impl Profession {
    /// Whether the work of it is done in the camp, where nobody can run away.
    #[must_use]
    pub const fn is_closed(self) -> bool {
        matches!(
            self,
            Self::Farmer | Self::Miner | Self::Mechanic | Self::Medic | Self::Nurse
        )
    }
}

impl World {
    /// Whether what `person` does just now takes them out of everybody's sight.
    #[must_use]
    pub fn is_in_the_open(&self, person: &Person) -> bool {
        if matches!(person.place, Place::Inside(_)) {
            return false;
        }
        match person.task {
            Task::Gather { .. } | Task::Deliver | Task::Ride | Task::Scout { .. } => true,
            _ => {
                let camp = self.bases_of(person.tribe);
                let far = |at: glam::Vec2| at.distance(person.spot()) > HOMELAND;
                camp.into_iter().all(|base| far(base.at))
            }
        }
    }

    /// Once a second: who of the unwilling runs from where they work.
    pub(crate) fn keep_custody(&mut self) {
        for i in 0..self.people.len() {
            let person = &self.people[i];
            if person.uprooted > 0.0
                && person.is_up()
                && person.is_grown()
                && self.is_in_the_open(person)
                && self.chance.unit() < person.uprooted / DAY
            {
                self.run_away(i);
            }
        }
    }

    /// `i` runs: back to their own people if they still have a camp, or else out into the land.
    fn run_away(&mut self, i: usize) {
        let person = &self.people[i];
        let (id, from, own, at) = (person.id, person.tribe, person.origin, person.spot());
        let home = self
            .bases_of(own)
            .min_by(|a, b| a.at.distance(at).total_cmp(&b.at.distance(at)))
            .map(|base| base.id);
        self.tribes[from.index()].ran += 1;
        self.release(Unit::Person(id));
        match home {
            Some(home) => self.join(i, home),
            None => self.leave(i),
        }
        self.events.push(Event::Ran { person: id, from });
    }
}
