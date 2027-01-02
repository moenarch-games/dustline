//! The small camp every tribe has beside its first one when a match begins. It lies on the open side of it, a few
//! people live there and two of them have rifles, so it is the first that can be taken, and the first to lose.

use glam::Vec2;

use crate::building::{Base, BuildingKind};
use crate::combat::HOMELAND;
use crate::goods::{Resource, Stock};
use crate::ids::{PersonId, TribeId, Unit};
use crate::land::{heading, turned};
use crate::nav::Mover;
use crate::people::Profession;
use crate::world::{World, spiral};

/// Metres from the first camp, and the angle to the way that leads off the land.
const AWAY: f32 = 100.0;
const ASIDE: f32 = 2.1;
/// Metres it keeps at least from the camp it belongs to, and from others: as many as there is room for, but so
/// many that nobody there is counted to another camp.
const APART: f32 = 80.0;
const FROM_OTHERS: [f32; 2] = [100.0, HOMELAND + 1.0];
/// Metres to the edge of the land.
const MARGIN: f32 = 36.0;
/// How many of the founders live there, and how many of them have rifles.
const SETTLERS: usize = 8;
const GUARDS: usize = 2;
/// What a guard has learnt already.
const TRAINED: f32 = 0.25;
const STORE: Stock = Stock::new(40.0, 40.0, 10.0, 30.0);
/// What stands there: closed work, for whoever holds it.
const WORKS: [BuildingKind; 2] = [BuildingKind::Mine, BuildingKind::Greenhouse];

impl World {
    /// Gives every tribe its outpost. All of them come after the first camps, one of each tribe.
    pub(crate) fn raise_outposts(&mut self) {
        for tribe in 0..self.tribes.len() {
            self.raise_outpost(TribeId(tribe as u32));
        }
    }

    fn raise_outpost(&mut self, tribe: TribeId) {
        let Some(home) = self.bases_of(tribe).next().cloned() else {
            return;
        };
        let out = home.at.normalize_or(Vec2::X);
        if self.ways(tribe).founding.is_none() {
            // Who never founds a second camp has the same beside the first.
            let stock = &mut self.bases[home.id.index()].stock;
            for good in Resource::ALL {
                stock[good] += STORE[good];
            }
            for kind in WORKS {
                self.put_up(home.id, kind, home.at + out * 14.0);
            }
            return;
        }
        let Some(at) = self.find_outpost(&home, out) else {
            return;
        };
        let base = self.add_base(tribe, at, STORE);
        for kind in WORKS {
            self.put_up(base, kind, at + out * 14.0);
        }
        if crate::knob::on("eyrie") && self.clan(tribe) == crate::clan::Clan::Kestrels {
            self.put_up(base, BuildingKind::Eyrie, at - out * 14.0);
        }
        let free = self
            .folk(tribe)
            .filter(|p| p.profession == Profession::Hand && p.carrying.is_none());
        let mut settlers: Vec<PersonId> = free.map(|p| p.id).collect();
        settlers.reverse();
        let share = crate::knob::knob("settlers", 0.0);
        let own = format!("{}.settlers", self.clan(tribe).name().to_lowercase());
        settlers.truncate(crate::knob::knob(&own, 99.0) as usize);
        settlers.truncate(if share > 0.0 {
            (self.ways(tribe).founders as f32 * share).round() as usize
        } else {
            SETTLERS
        });
        let trained = if crate::knob::on("guards") {
            self.ways(tribe).trained
        } else {
            TRAINED
        };
        for (i, id) in settlers.into_iter().enumerate() {
            let person = &mut self.people[id.index()];
            person.base = base;
            if i < GUARDS {
                person.graduate(Profession::Soldier, trained);
            }
            let around = at + heading(i as f32 * 2.4) * (8.0 + i as f32 * 0.35);
            let spot = self.nav.open_near(around, Mover::Foot).unwrap_or(at);
            self.place(Unit::Person(id), spot);
        }
    }

    /// The place for an outpost of `home`, on the side its own site leaves free if there is room; `out` leads off
    /// the land.
    fn find_outpost(&self, home: &Base, out: Vec2) -> Option<Vec2> {
        let site = self.land.places.starts[home.tribe.index()].1;
        let side = -(site - home.at).perp_dot(out).signum();
        let edge = Vec2::splat(self.land.size() / 2.0 - MARGIN);
        let ways = FROM_OTHERS
            .into_iter()
            .flat_map(|far| [(side, far), (-side, far)]);
        ways.flat_map(|(side, far)| {
            let about = home.at + turned(out, side * -ASIDE) * AWAY;
            let spots = spiral(about.clamp(-edge, edge), 3.0, 600);
            spots.map(move |at| (at, far))
        })
        .find(|(at, far)| {
            let clear = self.bases.iter().all(|base| {
                let apart = if base.tribe == home.tribe {
                    APART
                } else {
                    *far
                };
                base.at.distance(*at) >= apart
            });
            let ground = || self.check_ground(home.tribe, BuildingKind::Camp, *at);
            clear && ground().is_ok()
        })
        .map(|(at, _)| at)
    }
}
