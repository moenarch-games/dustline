//! A firing unit can discharge once per tick. The clock comes from the same
//! simulation snapshots as the unit, including during pause and catch-up.
use dustline_sim::{TICK, Unit};
use render_engine::glam::Vec3;
use std::collections::HashMap;

#[derive(Default)]
pub struct Recoil {
    tick: u64,
    active: HashMap<Unit, Impulse>,
    share: f32,
    amount: f32,
}
struct Impulse {
    tick: u64,
    at: Vec3,
    local: bool,
}

impl Recoil {
    pub fn advance(&mut self, tick: u64) {
        self.tick = tick;
        self.active
            .retain(|_, p| tick >= p.tick && (tick - p.tick) as f32 * TICK < 0.3);
    }
    pub fn accept(&mut self, source: Unit, at: Vec3, local: bool) -> bool {
        if self
            .active
            .get(&source)
            .is_some_and(|p| p.tick == self.tick)
        {
            return false;
        }
        self.active.insert(
            source,
            Impulse {
                tick: self.tick,
                at,
                local,
            },
        );
        true
    }
    pub fn sample(&mut self, share: f32, amount: f32) {
        self.share = share.clamp(0., 1.);
        self.amount = amount.clamp(0., 1.);
    }
    /// How much of it the player wants to see.
    pub fn amount(&self) -> f32 {
        self.amount
    }
    fn envelope(&self, impulse: &Impulse, duration: f32) -> f32 {
        let age = ((self.tick - impulse.tick) as f32 + self.share) * TICK;
        self.amount * (1. - age / duration).max(0.).powi(2)
    }
    pub fn displacement(&self, source: Unit) -> f32 {
        let Some(p) = self.active.get(&source) else {
            return 0.;
        };
        match source {
            Unit::Vehicle(_) => 0.14 * self.envelope(p, 0.27),
            Unit::Person(_) => 0.035 * self.envelope(p, 0.19),
        }
    }
    pub fn camera(&self, eye: Vec3) -> f32 {
        if self.amount < 1. {
            return 0.;
        }
        // No camera impulse from unseen combat. Simultaneous discharges have
        // a single bounded peak even if a whole line fires at once.
        self.active
            .values()
            .filter(|p| p.local)
            .map(|p| {
                let proximity = (1. - p.at.distance(eye) / 60.).max(0.);
                0.022 * proximity * self.envelope(p, 0.12)
            })
            .fold(0., f32::max)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dustline_sim::{PersonId, VehicleId};

    #[test]
    fn only_a_new_shot_kicks_and_neither_replay_nor_drawing_restarts_it() {
        let mut recoil = Recoil::default();
        let gun = Unit::Vehicle(VehicleId(4));
        let person = Unit::Person(PersonId(4));
        recoil.advance(50);
        recoil.sample(0., 1.);
        assert_eq!(recoil.displacement(gun), 0.);
        assert!(recoil.accept(gun, Vec3::ZERO, false));
        assert_eq!(recoil.camera(Vec3::ZERO), 0.);
        assert!(recoil.accept(person, Vec3::ZERO, true));
        assert!(!recoil.accept(person, Vec3::ZERO, true));
        assert_eq!(recoil.displacement(person), 0.035);
        assert_eq!(recoil.displacement(gun), 0.14);
        assert_eq!(recoil.camera(Vec3::ZERO), 0.022);
        assert_eq!(recoil.camera(Vec3::Y * 70.), 0.);
        recoil.sample(0.5, 1.);
        let mid = recoil.displacement(gun);
        recoil.sample(0.5, 1.);
        assert_eq!(mid, recoil.displacement(gun));
        assert!(mid < 0.14);
        recoil.sample(0.5, 0.5);
        assert_eq!(recoil.displacement(gun), mid * 0.5);
        assert_eq!(recoil.camera(Vec3::ZERO), 0.);
        recoil.sample(0., 0.);
        assert_eq!(recoil.displacement(person), 0.);
        for t in 51..60 {
            recoil.advance(t);
            recoil.sample(0., 1.);
            assert!(recoil.accept(gun, Vec3::ZERO, true));
            assert!(recoil.camera(Vec3::ZERO) <= 0.022);
        }
        recoil.advance(70);
        assert!(recoil.active.is_empty());
    }
}
