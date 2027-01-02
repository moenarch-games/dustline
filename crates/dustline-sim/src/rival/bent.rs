//! What a leader makes of its clan: every [`Doctrine`], whatever its level, leans to the strength of
//! the people it leads and covers their weakness.

use super::Doctrine;
use crate::building::BuildingKind;
use crate::clan::Clan;
use crate::vehicle::VehicleKind;

/// How a clan is best led. Factors and additions to what a [`Doctrine`] says.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bent {
    pub soldiers: f32,
    /// The least share of its women it arms, where they bear arms.
    pub armed_women: f32,
    pub mouths: usize,
    pub strike_size: f32,
    pub advantage: f32,
    pub posts: usize,
    /// How much later it raids, and how much more rarely.
    pub raids: f32,
    pub trucks: usize,
    /// Guns on wheels it has at least, and the kind it prefers.
    pub guns: usize,
    pub gun: VehicleKind,
    /// What it makes to haul with after the first truck.
    pub hauler: VehicleKind,
    /// Scouts it has at least.
    pub scouts: usize,
    /// Seconds after which it founds a second camp at the latest.
    pub expands: Option<f32>,
    /// The share of a party below which it breaks off: who cannot replace the fallen does so early.
    pub bears: f32,
    /// What only it has comes as soon as it has one of these.
    pub own_after: BuildingKind,
}

/// What a leader does who looks at nobody's ways.
const PLAIN: Bent = Bent {
    soldiers: 1.0,
    armed_women: 0.0,
    mouths: 6,
    strike_size: 1.0,
    advantage: 1.0,
    posts: 0,
    raids: 1.0,
    trucks: 0,
    guns: 0,
    gun: VehicleKind::Buggy,
    hauler: VehicleKind::Truck,
    scouts: 0,
    expands: None,
    bears: 0.4,
    own_after: BuildingKind::Workshop,
};

/// They are soon many, and arm some more of their women.
const LANTERNFOLK: Bent = Bent {
    armed_women: 0.3,
    bears: 0.55,
    own_after: BuildingKind::Barracks,
    ..PLAIN
};

/// Wheels first: rams, and trucks to feed them.
const RUSTMARCH: Bent = Bent {
    mouths: 5,
    advantage: 0.9,
    guns: 1,
    gun: VehicleKind::Ram,
    own_after: BuildingKind::Barracks,
    ..PLAIN
};

/// Another camp soon, and another after the land.
const SALTWALKERS: Bent = Bent {
    trucks: 1,
    hauler: VehicleKind::Wain,
    expands: Some(600.0),
    ..PLAIN
};

/// They sit tight, grow, and march when they are many.
const THORNWELL: Bent = Bent {
    soldiers: 1.2,
    strike_size: 1.1,
    advantage: 1.1,
    own_after: BuildingKind::Shelter,
    ..PLAIN
};

/// Everybody counts: a small, well taught troop with eyes ahead of it.
const KESTRELS: Bent = Bent {
    soldiers: 1.1,
    armed_women: 0.3,
    strike_size: 1.1,
    scouts: 2,
    bears: 0.65,
    own_after: BuildingKind::Barracks,
    ..PLAIN
};

impl Bent {
    pub(crate) fn turned(clan: Clan) -> Self {
        let mut b = *Self::of(clan);
        let name = clan.name().to_lowercase();
        let k = |f: &str, v: f32| crate::knob::knob(&format!("{name}.b.{f}"), v);
        b.soldiers = k("soldiers", b.soldiers);
        b.armed_women = k("armed_women", b.armed_women);
        b.mouths = k("mouths", b.mouths as f32) as usize;
        b.strike_size = k("strike_size", b.strike_size);
        b.advantage = k("advantage", b.advantage);
        b.posts = k("posts", b.posts as f32) as usize;
        b.raids = k("raids", b.raids);
        b.trucks = k("trucks", b.trucks as f32) as usize;
        b.guns = k("guns", b.guns as f32) as usize;
        b.scouts = k("scouts", b.scouts as f32) as usize;
        b.bears = k("bears", b.bears);
        if k("expands", -1.0) >= 0.0 {
            b.expands = Some(k("expands", 0.0)).filter(|s| *s > 0.0);
        }
        b
    }

    #[must_use]
    pub const fn of(clan: Clan) -> &'static Self {
        match clan {
            Clan::Lanternfolk => &LANTERNFOLK,
            Clan::Rustmarch => &RUSTMARCH,
            Clan::Saltwalkers => &SALTWALKERS,
            Clan::Thornwell => &THORNWELL,
            Clan::Kestrels => &KESTRELS,
        }
    }
}

impl Doctrine {
    /// What it makes of `clan`.
    #[must_use]
    pub fn bent(&self, clan: Clan) -> &'static Bent {
        if self.alike {
            &PLAIN
        } else {
            crate::knob::bent(clan)
        }
    }

    /// The same leader at the head of `clan`. One who never fights still does not, and one without
    /// vehicles makes none.
    #[must_use]
    pub fn suited(self, clan: Clan) -> Self {
        let bent = self.bent(clan);
        let strike_size = match self.strike_size {
            usize::MAX => usize::MAX,
            size => (size as f32 * bent.strike_size).round() as usize,
        };
        let fights = self.soldiers > 0.0;
        let settles = fights || self.expands.is_some();
        let expands = match (self.expands, bent.expands) {
            (Some(own), Some(bent)) => Some(own.min(bent)),
            (own, bent) => own.or(bent),
        };
        let raids = self.raids;
        let raids = raids.map(|(first, every)| (first * bent.raids, every * bent.raids));
        Self {
            raids,
            soldiers: self.soldiers * bent.soldiers,
            armed_women: self.armed_women.max(bent.armed_women),
            mouths: (self.mouths * bent.mouths).div_ceil(PLAIN.mouths),
            strike_size,
            advantage: self.advantage * bent.advantage,
            posts: self.posts + bent.posts,
            trucks: self.trucks
                + if self.trucks > 0 && fights {
                    bent.trucks
                } else {
                    0
                },
            buggies: self.buggies.max(if fights { bent.guns } else { 0 }),
            scouts: self.scouts.max(bent.scouts),
            expands: expands.filter(|_| settles && clan.ways().founding.is_some()),
            ..self
        }
    }
}
