//! What a tribe sees, what it remembers, and what it was told by its scouts.
//!
//! Sight is a grid over the land. Everybody who looks lights the cells their eyes reach: farther
//! from high ground and from a guard post, not through hills, ruins and rocks. Buildings do not
//! hide what is behind them. A cell keeps how near it is to whoever sees it best, as a share of how
//! far they see: whoever hides well is seen only where that is near enough.
//!
//! Nothing outside this file decides what a tribe knows. A [`crate::rival::Mind`] and the player's
//! panels read the enemy through [`World::sees`], [`World::view`] and [`Knowledge`] alone.

use glam::Vec2;
use serde::{Deserialize, Serialize};

use crate::body::{Attribute, Sex};
use crate::building::{Building, BuildingKind};
use crate::clan::Clan;
use crate::ids::{BaseId, BuildingId, DepositId, PersonId, Target, TribeId, Unit};
use crate::land::Land;
use crate::nav::Mover;
use crate::people::{Person, Place, Task};
use crate::physics::Physics;
use crate::vehicle::VehicleKind;
use crate::world::{Count, World};

/// The side of a cell in metres.
pub const CELL: f32 = 8.0;
/// Nobody sees farther than this.
pub const FARTHEST: f32 = 96.0;
/// How many ticks lie between two looks around.
pub const LOOKS_EVERY: u64 = 10;
/// How far people see from level ground, in metres.
pub const PEOPLE: f32 = 42.0;
pub const SCOUTS: f32 = 68.0;
pub const CHILDREN: f32 = 26.0;
pub const VEHICLES: f32 = 46.0;
pub const CAMPS: f32 = 55.0;
pub const POSTS: f32 = 72.0;
pub const EYRIES: f32 = 92.0;
pub const LAMPS: f32 = 62.0;
const BUILDINGS: f32 = 24.0;
/// A scout is seen only from within this share of how far somebody sees, a child or anybody else
/// from the whole of it.
pub const HIDING: f32 = 0.45;
/// Rested people beside their beds and walls count for so much more than those who come from afar.
const AT_HOME: f32 = 1.25;
/// How far from a camp a scout looks at it.
const STAND_OFF: f32 = 46.0;
/// How far around a muzzle flash is seen, and for how many seconds.
const FLASH: f32 = 7.0;
const FLASHES: f32 = 3.0;
/// Whoever was seen is remembered for so many seconds.
pub const MEMORY: f32 = 90.0;
/// Seconds for which what a scout counted is worth more than a glimpse.
const COUNTED: f32 = 480.0;
/// The heights of eyes: on foot, on a guard post's platform, and on an eyrie's.
const EYES: [f32; 3] = [1.6, 5.4, 9.0];
/// Cells from the middle of a view to its edge.
const REACH: i32 = (FARTHEST / CELL) as i32;
const SPAN: usize = (2 * REACH + 1) as usize;

/// How the land is known at the start of a match.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FogOfWar {
    /// Everybody sees everything.
    Off,
    /// The land and its sites are known, not who is there.
    Mapped,
    /// Nothing but the land around the own camp is known.
    #[default]
    Unknown,
}

impl FogOfWar {
    pub const ALL: [Self; 3] = [Self::Unknown, Self::Mapped, Self::Off];

    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Off => "No fog",
            Self::Mapped => "Known land",
            Self::Unknown => "Unknown land",
        }
    }
}

/// How well a place is known now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Known {
    /// Nobody was ever there.
    No,
    Before,
    Now,
}

/// A building of another tribe as it was last seen.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Memory {
    pub id: BuildingId,
    pub kind: BuildingKind,
    pub tribe: TribeId,
    pub base: BaseId,
    pub at: Vec2,
    pub yaw: f32,
    pub built: f32,
    /// The second it was last seen.
    pub when: f32,
}

impl Memory {
    fn of(building: &Building, when: f32) -> Self {
        Self {
            id: building.id,
            kind: building.kind,
            tribe: building.tribe,
            base: building.base,
            at: building.at,
            yaw: building.yaw,
            built: building.built,
            when,
        }
    }
}

/// Somebody of another tribe as they were last seen.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sighting {
    pub unit: Unit,
    pub tribe: TribeId,
    pub at: Vec2,
    pub when: f32,
    /// What they are worth in a fight.
    pub power: f32,
}

/// What is left of a deposit, as far as a tribe knows.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Stake {
    pub id: DepositId,
    pub amount: f32,
    /// A scout measured it; others only see whether it is much or little.
    pub exact: bool,
    /// The second it was last seen.
    pub when: f32,
}

/// How strong a base of another tribe is.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Report {
    pub base: BaseId,
    pub tribe: TribeId,
    pub when: f32,
    pub people: usize,
    pub soldiers: usize,
    pub women: usize,
    pub children: usize,
    pub posts: usize,
    pub vehicles: usize,
    /// What is left to dig for under it.
    pub seam: f32,
    /// What its soldiers are worth in a fight.
    pub power: f32,
    /// A scout counted them; others see only who stands outside.
    pub exact: bool,
}

/// What a camp of another tribe would bring to whoever takes it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Prize {
    /// The grown who do not fight; the women among all who are grown; the children.
    pub grown: usize,
    pub women: usize,
    pub children: usize,
    /// The places of closed work in its buildings.
    pub places: usize,
    /// What its buildings cost in scrap.
    pub scrap: f32,
    /// What miners can still dig out under it.
    pub seam: f32,
    /// Whether a scout counted the people; there may be more otherwise.
    pub counted: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
struct Flash {
    at: Vec2,
    until: f32,
}

/// Everything a tribe knows about the land and the others.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Knowledge {
    /// For every cell 0 where nobody looks, else how near it is to who sees it best.
    #[serde(with = "packed")]
    seen: Vec<u8>,
    /// 0 for unknown land, 1 for explored, 2 where a scout looks now.
    #[serde(with = "packed")]
    land: Vec<u8>,
    pub buildings: Vec<Memory>,
    pub units: Vec<Sighting>,
    pub deposits: Vec<Stake>,
    pub reports: Vec<Report>,
    /// The tribes it has seen something of: which people they are is known from then on.
    met: Vec<TribeId>,
    flashes: Vec<Flash>,
}

/// Bytes as text, so that a save stays small.
mod packed {
    use base64::Engine as _;
    use base64::engine::general_purpose::STANDARD as BASE64;
    use serde::{Deserialize, Deserializer, Serializer, de::Error};

    pub fn serialize<S: Serializer>(bytes: &[u8], to: S) -> Result<S::Ok, S::Error> {
        to.serialize_str(&BASE64.encode(bytes))
    }

    pub fn deserialize<'a, D: Deserializer<'a>>(from: D) -> Result<Vec<u8>, D::Error> {
        let text = String::deserialize(from)?;
        BASE64.decode(text).map_err(D::Error::custom)
    }
}

impl Knowledge {
    /// What a tribe knows before anybody has looked around.
    pub(crate) fn at_first(world: &World) -> Self {
        let cells = world.vistas.side * world.vistas.side;
        Self {
            seen: vec![0; cells],
            land: vec![u8::from(world.setup.fog != FogOfWar::Unknown); cells],
            ..Self::default()
        }
    }

    /// Whether it has seen a building of another tribe that still stands as far as it knows.
    #[must_use]
    pub fn remembers(&self, building: BuildingId) -> bool {
        self.buildings.iter().any(|m| m.id == building)
    }

    /// What was last known of `unit`.
    #[must_use]
    pub fn sighting(&self, unit: Unit) -> Option<&Sighting> {
        self.units.iter().find(|s| s.unit == unit)
    }

    #[must_use]
    pub fn stake(&self, deposit: DepositId) -> Option<&Stake> {
        self.deposits.iter().find(|s| s.id == deposit)
    }

    #[must_use]
    pub fn report(&self, base: BaseId) -> Option<&Report> {
        self.reports.iter().find(|r| r.base == base)
    }

    /// The word goes round that `moved` changed hands, `of` one tribe and to another. `tribe`, whose
    /// knowledge this is, keeps no memory of what is its own; the old owner remembers where it lived.
    pub(crate) fn hand_over(
        &mut self,
        moved: &[BuildingId],
        all: &[Building],
        tribe: TribeId,
        (of, to): (TribeId, TribeId),
        now: f32,
    ) {
        if tribe == to {
            self.buildings.retain(|m| !moved.contains(&m.id));
            self.units.retain(|s| s.tribe != of);
            return;
        }
        if tribe == of {
            for building in moved.iter().map(|id| &all[id.index()]) {
                self.buildings.push(Memory::of(building, now));
            }
            self.buildings.sort_by_key(|memory| memory.id);
            return;
        }
        for memory in &mut self.buildings {
            if moved.contains(&memory.id) {
                memory.tribe = to;
                memory.base = all[memory.id.index()].base;
            }
        }
    }

    /// Folds it into the state's hash.
    pub(crate) fn hash(&self, h: &mut crate::hash::Hasher) {
        for bytes in [&self.seen, &self.land] {
            for chunk in bytes.chunks(8) {
                let mut word = [0; 8];
                word[..chunk.len()].copy_from_slice(chunk);
                h.word(u64::from_le_bytes(word));
            }
        }
        for memory in &self.buildings {
            h.word(u64::from(memory.id.0));
            h.real(memory.when);
        }
        for sighting in &self.units {
            h.point(sighting.at);
        }
        for stake in &self.deposits {
            h.real(stake.amount);
        }
        for report in &self.reports {
            h.real(report.power);
        }
        for tribe in &self.met {
            h.word(u64::from(tribe.0));
        }
    }
}

/// The cells seen from one cell, as bits around it, and how much farther the ground lets one see.
struct Vista {
    bits: [u64; SPAN * SPAN / 64 + 1],
    vantage: f32,
}

/// Where one can look from where: found out once for a cell and kept. It never decides anything a
/// fresh one would not.
pub(crate) struct Vistas {
    side: usize,
    known: Vec<Option<Box<Vista>>>,
}

impl Vistas {
    pub fn new(land: &Land) -> Self {
        let side = (land.size() / CELL).ceil() as usize;
        Self {
            side,
            known: std::iter::repeat_with(|| None)
                .take(side * side * EYES.len())
                .collect(),
        }
    }

    /// The middle of cell (`x`, `y`).
    fn middle(&self, x: i32, y: i32) -> Vec2 {
        let half = self.side as f32 / 2.0;
        (Vec2::new(x as f32, y as f32) + 0.5 - half) * CELL
    }

    fn cell(&self, at: Vec2) -> (i32, i32) {
        let half = self.side as f32 / 2.0;
        let most = self.side as i32 - 1;
        let cell = (at / CELL + half).floor();
        (
            (cell.x as i32).clamp(0, most),
            (cell.y as i32).clamp(0, most),
        )
    }

    fn index(&self, at: Vec2) -> usize {
        let (x, y) = self.cell(at);
        y as usize * self.side + x as usize
    }

    fn vista(&mut self, land: &Land, physics: &Physics, x: i32, y: i32, eyes: usize) -> &Vista {
        let index = (y as usize * self.side + x as usize) * EYES.len() + eyes;
        if self.known[index].is_none() {
            let from = self.middle(x, y);
            let eye = land.above(from, EYES[eyes]);
            let mut bits = [0; SPAN * SPAN / 64 + 1];
            let mut around = 0.0;
            for i in 0..8 {
                let way = crate::land::heading(i as f32 * std::f32::consts::FRAC_PI_4);
                around += land.height(from + way * 36.0) / 8.0;
            }
            for dy in -REACH..=REACH {
                for dx in -REACH..=REACH {
                    let (cx, cy) = (x + dx, y + dy);
                    let far = dx * dx + dy * dy;
                    let side = self.side as i32;
                    if far > REACH * REACH || cx < 0 || cy < 0 || cx >= side || cy >= side {
                        continue;
                    }
                    // What stands in the next cell is always seen.
                    let to = land.above(self.middle(cx, cy), 1.5);
                    if far <= 2 || !physics.is_hidden(eye, to) {
                        let bit = (dy + REACH) as usize * SPAN + (dx + REACH) as usize;
                        bits[bit / 64] |= 1 << (bit % 64);
                    }
                }
            }
            let high = land.height(from) - around;
            let vantage = (1.0 + 0.035 * high).clamp(0.85, 1.35);
            self.known[index] = Some(Box::new(Vista { bits, vantage }));
        }
        self.known[index].as_ref().expect("it was just made")
    }
}

/// Somebody who looks.
#[derive(Clone, Copy)]
struct Eye {
    cell: (i32, i32),
    height: usize,
    range: f32,
    scout: bool,
}

/// What somebody is worth in a fight; 1 is a healthy one of some practice.
#[must_use]
pub fn power(person: &Person) -> f32 {
    if person.is_soldier() && person.is_up() {
        let plates = if person.plated { 1.25 } else { 1.0 };
        let body = person.attributes.gift(person.profession);
        plates * body * (0.7 + 0.8 * person.skill) * (person.health / 100.0).max(0.3)
    } else {
        0.0
    }
}

/// How far around a camp its defenders are counted.
pub const HOME: f32 = 95.0;

/// What a manned gun is worth.
#[must_use]
pub const fn gun(kind: VehicleKind) -> f32 {
    match kind {
        VehicleKind::Buggy => 2.5,
        VehicleKind::Ram => 5.0,
        VehicleKind::Truck | VehicleKind::Wain => 0.0,
    }
}

impl Person {
    /// How far they see on level ground.
    #[must_use]
    pub fn sight(&self) -> f32 {
        let range = match () {
            () if !self.is_grown() => CHILDREN,
            () if self.is_scout() => SCOUTS * (0.9 + 0.2 * self.skill),
            () => PEOPLE,
        };
        range * self.attributes[Attribute::Wits]
    }

    /// The share of others' sight from which they are seen.
    #[must_use]
    pub fn hiding(&self) -> f32 {
        if self.is_scout() { HIDING } else { 1.0 }
    }
}

impl World {
    /// Whether nothing is hidden from anybody.
    #[must_use]
    pub fn is_clear_day(&self) -> bool {
        self.setup.fog == FogOfWar::Off
    }

    /// Whether nothing is hidden from `tribe`: without fog, and when it is out of the match.
    #[must_use]
    pub fn sees_all(&self, tribe: TribeId) -> bool {
        self.is_clear_day() || self.is_over() || self.tribes[tribe.index()].defeat.is_some()
    }

    /// What a manned gun of `vehicle` is worth now.
    fn fire(&self, vehicle: &crate::Vehicle) -> f32 {
        if vehicle.is_manned() {
            gun(vehicle.kind)
        } else {
            0.0
        }
    }

    /// What `person` is worth in a fight, a scout with a rifle as well.
    #[must_use]
    pub fn worth(&self, person: &Person) -> f32 {
        if person.is_scout() && person.is_up() && self.bears_rifle(person) {
            0.5 * (0.7 + 0.8 * person.skill) * (person.health / 100.0).max(0.3)
        } else {
            power(person)
        }
    }

    /// Which people `other` is, if `tribe` knows: from seeing anything of theirs, and of the beaten
    /// the word goes round.
    #[must_use]
    pub fn clan_known(&self, tribe: TribeId, other: TribeId) -> Option<Clan> {
        let known = tribe == other
            || self.sees_all(tribe)
            || self.tribes[other.index()].defeat.is_some()
            || self.known[tribe.index()].met.contains(&other);
        known.then(|| self.clan(other))
    }

    /// How well `tribe` knows the place `at`.
    #[must_use]
    pub fn known(&self, tribe: TribeId, at: Vec2) -> Known {
        if self.sees_all(tribe) {
            return Known::Now;
        }
        let known = &self.known[tribe.index()];
        let index = self.vistas.index(at);
        match (known.seen[index], known.land[index]) {
            (1.., _) => Known::Now,
            (0, 1..) => Known::Before,
            (0, 0) => Known::No,
        }
    }

    /// The land's cells in a row, row after row from the north-west, and how many are in a row.
    #[must_use]
    pub fn chart(&self, tribe: TribeId) -> (usize, Vec<Known>) {
        let side = self.vistas.side;
        let cells = (0..side * side).map(|i| {
            let at = self.vistas.middle((i % side) as i32, (i / side) as i32);
            self.known(tribe, at)
        });
        (side, cells.collect())
    }

    /// Whether `tribe` sees somebody at `at` who is seen from `hiding` of the usual distance.
    fn spots(&self, tribe: TribeId, at: Vec2, hiding: f32) -> bool {
        if self.sees_all(tribe) {
            return true;
        }
        let near = self.known[tribe.index()].seen[self.vistas.index(at)];
        near > 0 && f32::from(near) >= 255.0 * (1.0 - hiding)
    }

    /// Whether `tribe` sees `target` now. Its own it always sees.
    #[must_use]
    pub fn sees(&self, tribe: TribeId, target: Target) -> bool {
        match target {
            Target::Person(id) => {
                let person = &self.people[id.index()];
                person.tribe == tribe || self.spots(tribe, person.spot(), person.hiding())
            }
            Target::Vehicle(id) => {
                let vehicle = &self.vehicles[id.index()];
                vehicle.tribe == tribe || self.spots(tribe, vehicle.spot(), 1.0)
            }
            Target::Building(id) => {
                let building = &self.buildings[id.index()];
                building.tribe == tribe || self.sees_building(tribe, building)
            }
        }
    }

    /// A building is seen when one of its sides is.
    fn sees_building(&self, tribe: TribeId, building: &Building) -> bool {
        (0..4).any(|i| {
            let half = building.kind.spec().half;
            let side = crate::land::heading(building.yaw + i as f32 * std::f32::consts::FRAC_PI_2);
            let out = if i % 2 == 0 { half.x } else { half.z };
            self.spots(tribe, building.at + side * out, 1.0)
        })
    }

    /// Where `tribe` believes `target` to be: where it is while it is seen, else where it was.
    #[must_use]
    pub fn believed(&self, tribe: TribeId, target: Target) -> Option<Vec2> {
        if self.sees(tribe, target) {
            return self.target_spot(target);
        }
        let known = &self.known[tribe.index()];
        match target {
            Target::Person(id) => known.sighting(Unit::Person(id)).map(|s| s.at),
            Target::Vehicle(id) => known.sighting(Unit::Vehicle(id)).map(|s| s.at),
            Target::Building(id) => {
                let memory = known.buildings.iter().find(|m| m.id == id);
                memory.map(|m| m.at)
            }
        }
    }

    /// `tribe` sees where a shot came from.
    pub(crate) fn flash(&mut self, tribe: TribeId, at: Vec2) {
        let until = self.seconds() + FLASHES;
        let flashes = &mut self.known[tribe.index()].flashes;
        match flashes.iter_mut().find(|f| f.at.distance(at) < 3.0) {
            Some(flash) => flash.until = until,
            None => flashes.push(Flash { at, until }),
        }
    }

    /// Lets the tribes whose turn it is look around.
    pub(crate) fn look(&mut self) {
        for t in 0..self.tribes.len() {
            if (self.tick + 2 * t as u64).is_multiple_of(LOOKS_EVERY) {
                self.look_around(TribeId(t as u32));
            }
        }
    }

    pub(crate) fn look_around(&mut self, tribe: TribeId) {
        let mut known = std::mem::take(&mut self.known[tribe.index()]);
        if self.is_clear_day() {
            known.seen.fill(255);
            known.land.fill(2);
        } else {
            self.light(tribe, &mut known);
        }
        self.known[tribe.index()] = known;
        // From here on the grid answers what is seen; what was known before is still there.
        self.remember(tribe);
    }

    /// Everybody of `tribe` who looks, the best of each cell.
    fn eyes(&self, tribe: TribeId) -> Vec<Eye> {
        let mut eyes: Vec<Eye> = Vec::new();
        let mut add = |at: Vec2, height: usize, range: f32, scout: bool| {
            let cell = self.vistas.cell(at);
            let same = |e: &&mut Eye| e.cell == cell && e.height == height && e.scout == scout;
            match eyes.iter_mut().find(same) {
                Some(eye) => eye.range = eye.range.max(range),
                None => eyes.push(Eye {
                    cell,
                    height,
                    range,
                    scout,
                }),
            }
        };
        let keen = self.ways(tribe).sight;
        for person in self.folk(tribe) {
            // Whoever is indoors or asleep looks at nothing.
            let inside = matches!(person.place, Place::Inside(_));
            if !person.is_up() || inside || person.is_resting() {
                continue;
            }
            let scout = person.is_scout();
            let (height, range) = match self.post_of(person) {
                Some(kind) => {
                    let (height, range) = match kind {
                        BuildingKind::Eyrie => (2, EYRIES),
                        _ => (1, POSTS),
                    };
                    (height, range * person.attributes[Attribute::Wits])
                }
                None => (0, person.sight()),
            };
            add(person.spot(), height, keen * range, scout);
        }
        for vehicle in self.vehicles_of(tribe) {
            let Some(driver) = vehicle.driver else {
                continue;
            };
            let wits = self.people[driver.index()].attributes[Attribute::Wits];
            add(vehicle.spot(), 0, VEHICLES * wits, false);
        }
        for building in self
            .buildings
            .iter()
            .filter(|b| b.tribe == tribe && !b.gone)
        {
            let range = match building.kind {
                BuildingKind::Camp => CAMPS,
                BuildingKind::LanternHouse if building.is_ready() => LAMPS,
                _ => BUILDINGS,
            };
            add(building.at, 0, range, false);
        }
        eyes
    }

    /// Works out what `tribe` sees now.
    fn light(&mut self, tribe: TribeId, known: &mut Knowledge) {
        let eyes = self.eyes(tribe);
        let side = self.vistas.side;
        known.seen.fill(0);
        for cell in &mut known.land {
            *cell = (*cell).min(1);
        }
        for eye in eyes {
            let (x, y) = eye.cell;
            let vista = self
                .vistas
                .vista(&self.land, &self.physics, x, y, eye.height);
            let range = (eye.range * vista.vantage).min(FARTHEST) / CELL;
            let reach = range.floor() as i32;
            for dy in -reach..=reach {
                for dx in -reach..=reach {
                    let bit = (dy + REACH) as usize * SPAN + (dx + REACH) as usize;
                    if vista.bits[bit / 64] >> (bit % 64) & 1 == 0 {
                        continue;
                    }
                    let far = ((dx * dx + dy * dy) as f32).sqrt() / range;
                    if far > 1.0 {
                        continue;
                    }
                    let index = (y + dy) as usize * side + (x + dx) as usize;
                    let near = 1 + (254.0 * (1.0 - far)) as u8;
                    known.seen[index] = known.seen[index].max(near);
                    known.land[index] = known.land[index].max(1 + u8::from(eye.scout));
                }
            }
        }
        let now = self.seconds();
        known.flashes.retain(|flash| flash.until > now);
        for flash in &known.flashes {
            let (x, y) = self.vistas.cell(flash.at);
            let reach = (FLASH / CELL).ceil() as i32;
            for cy in (y - reach).max(0)..=(y + reach).min(side as i32 - 1) {
                for cx in (x - reach).max(0)..=(x + reach).min(side as i32 - 1) {
                    if self.vistas.middle(cx, cy).distance(flash.at) < FLASH {
                        known.seen[cy as usize * side + cx as usize] = 255;
                    }
                }
            }
        }
    }

    /// Whether a scout of `tribe` looks at `at` now.
    #[must_use]
    pub fn is_scouted(&self, tribe: TribeId, at: Vec2) -> bool {
        self.known[tribe.index()].land[self.vistas.index(at)] == 2
    }

    /// Brings what `tribe` remembers up to what it sees.
    fn remember(&mut self, tribe: TribeId) {
        let now = self.seconds();
        let known = &self.known[tribe.index()];
        // Buildings: the seen as they are, the unseen as they were.
        let mut buildings: Vec<Memory> = known
            .buildings
            .iter()
            .copied()
            .filter(|memory| {
                let building = &self.buildings[memory.id.index()];
                !self.sees_building(tribe, building)
            })
            .collect();
        for building in self
            .buildings
            .iter()
            .filter(|b| !b.gone && b.tribe != tribe)
        {
            if self.sees_building(tribe, building) {
                buildings.push(Memory::of(building, now));
            }
        }
        buildings.sort_by_key(|memory| memory.id);
        // Units: whoever is not where they were is lost, and so is whoever was not seen for long.
        let mut units: Vec<Sighting> = known
            .units
            .iter()
            .copied()
            .filter(|s| now - s.when < MEMORY && !self.spots(tribe, s.at, 1.0))
            .filter(|s| self.tribes[s.tribe.index()].defeat.is_none())
            .filter(|s| !self.sees_unit(tribe, s.unit))
            .collect();
        for person in self.people.iter().filter(|p| p.tribe != tribe) {
            let id = Target::Person(person.id);
            if person.is_up() && person.is_outside() && self.sees(tribe, id) {
                units.push(Sighting {
                    unit: Unit::Person(person.id),
                    tribe: person.tribe,
                    at: person.spot(),
                    when: now,
                    power: self.worth(person),
                });
            }
        }
        for vehicle in self.vehicles.iter().filter(|v| !v.gone && v.tribe != tribe) {
            if self.sees(tribe, Target::Vehicle(vehicle.id)) {
                units.push(Sighting {
                    unit: Unit::Vehicle(vehicle.id),
                    tribe: vehicle.tribe,
                    at: vehicle.spot(),
                    when: now,
                    power: self.fire(vehicle),
                });
            }
        }
        units.sort_by_key(|s| s.unit);
        // Deposits.
        let mut deposits = known.deposits.clone();
        for deposit in &self.deposits {
            if !self.spots(tribe, deposit.at, 1.0) {
                continue;
            }
            let exact = self.is_scouted(tribe, deposit.at)
                || self
                    .bases_of(tribe)
                    .any(|b| b.at.distance(deposit.at) < crate::world::CARRY_REACH);
            let share = deposit.amount / deposit.full.max(1.0);
            let amount = if exact || share <= 0.0 {
                deposit.amount
            } else {
                // Much, half or little.
                deposit.full * ((share * 3.0).ceil() / 3.0 - 1.0 / 6.0)
            };
            let new = Stake {
                id: deposit.id,
                amount,
                exact,
                when: now,
            };
            match deposits.iter_mut().find(|s| s.id == deposit.id) {
                // What a scout measured is good while it can still be true.
                Some(old)
                    if !exact && old.exact && (old.amount - amount).abs() < deposit.full / 6.0 =>
                {
                    old.when = now;
                }
                Some(old) => *old = new,
                None => deposits.push(new),
            }
        }
        // The strength of the camps in sight.
        let mut reports = known.reports.clone();
        reports.retain(|r| buildings.iter().any(|m| m.base == r.base));
        for memory in &buildings {
            if memory.kind != BuildingKind::Camp || memory.when < now {
                continue;
            }
            let new = self.report(tribe, memory, now);
            match reports.iter_mut().find(|r| r.base == new.base) {
                // A glimpse does not undo what was counted, unless it shows more or that was long ago.
                Some(old) => {
                    let good = if old.exact { COUNTED } else { MEMORY };
                    if new.exact || now - old.when > good || new.power > old.power {
                        *old = new;
                    }
                }
                None => reports.push(new),
            }
        }
        let known = &mut self.known[tribe.index()];
        let seen = buildings.iter().map(|m| m.tribe);
        for other in seen.chain(units.iter().map(|s| s.tribe)) {
            if !known.met.contains(&other) {
                known.met.push(other);
            }
        }
        known.buildings = buildings;
        known.units = units;
        known.deposits = deposits;
        known.reports = reports;
    }

    fn sees_unit(&self, tribe: TribeId, unit: Unit) -> bool {
        match unit {
            Unit::Person(id) => {
                let person = &self.people[id.index()];
                person.is_up() && person.is_outside() && self.sees(tribe, Target::Person(id))
            }
            Unit::Vehicle(id) => {
                !self.vehicles[id.index()].gone && self.sees(tribe, Target::Vehicle(id))
            }
        }
    }

    /// What `tribe` makes of the camp it sees: a scout counts everybody who lives there, others
    /// those who stand outside.
    fn report(&self, tribe: TribeId, camp: &Memory, when: f32) -> Report {
        let exact = self.is_scouted(tribe, camp.at) || self.is_clear_day();
        self.count_up(tribe, camp, when, exact)
    }

    fn count_up(&self, tribe: TribeId, camp: &Memory, when: f32, exact: bool) -> Report {
        let near = |at: Vec2| at.distance(camp.at) < 70.0;
        let mut report = Report {
            base: camp.base,
            tribe: camp.tribe,
            when,
            people: 0,
            soldiers: 0,
            women: 0,
            children: 0,
            posts: 0,
            vehicles: 0,
            seam: self.bases[camp.base.index()].seam,
            power: 0.0,
            exact,
        };
        for person in self.folk(camp.tribe).filter(|p| near(p.spot())) {
            let seen = person.is_outside() && self.sees(tribe, Target::Person(person.id));
            if exact || seen {
                report.people += 1;
                report.children += usize::from(!person.is_grown());
                let woman = person.sex == Sex::Woman && person.is_grown();
                report.women += usize::from(woman);
                report.soldiers += usize::from(person.is_soldier());
                report.power += self.worth(person);
            }
        }
        for building in self.buildings_of(camp.base) {
            let post = building.kind.is_post() && building.is_ready();
            report.posts += usize::from(post && self.sees_building(tribe, building));
        }
        for vehicle in self.vehicles_of(camp.tribe).filter(|v| near(v.spot())) {
            if self.sees(tribe, Target::Vehicle(vehicle.id)) {
                report.vehicles += 1;
                report.power += self.fire(vehicle);
            }
        }
        report
    }

    /// Somebody who ran from the camp `base` tells `tribe` where it is and who lives there.
    pub(crate) fn tell_about(&mut self, tribe: TribeId, base: BaseId) {
        let camp = &self.bases[base.index()];
        if camp.lost || camp.tribe == tribe {
            return;
        }
        let now = self.seconds();
        let memory = Memory::of(&self.buildings[camp.camp.index()], now);
        let report = Report {
            exact: true,
            ..self.count_up(tribe, &memory, now, true)
        };
        let known = &mut self.known[tribe.index()];
        if !known.remembers(memory.id) {
            known.buildings.push(memory);
            known.buildings.sort_by_key(|memory| memory.id);
        }
        known.reports.retain(|r| r.base != base);
        known.reports.push(report);
    }

    /// Where a scout of `tribe` at `at` looks next, and whether nobody saw that land yet: the
    /// nearest unknown land, or a camp or a site that nobody looked at for long. Each scout goes
    /// somewhere else, and none where armed enemies were seen.
    pub(crate) fn next_look(&self, scout: PersonId) -> Option<(Vec2, bool)> {
        let person = &self.people[scout.index()];
        let (tribe, at) = (person.tribe, person.spot());
        let home = self.bases[person.base.index()].at;
        let view = self.view(tribe);
        let now = self.seconds();
        let taken: Vec<Vec2> = self
            .folk(tribe)
            .filter(|p| p.id != scout)
            .filter_map(|p| match p.task {
                Task::Scout { to, .. } => Some(to),
                _ => None,
            })
            .collect();
        let free = |to: Vec2| {
            taken.iter().all(|other| other.distance(to) > 45.0) && view.threat(to, 40.0) < 0.5
        };
        let far = |to: Vec2| to.distance(at);
        let mut best: Option<(f32, Vec2, bool)> = None;
        let mut offer = |worth: f32, to: Vec2, unknown: bool| {
            let score = worth / (far(to) + 60.0);
            if best.is_none_or(|(most, ..)| score > most) {
                best = Some((score, to, unknown));
            }
        };
        for camp in view.camps() {
            let age = view
                .known()
                .report(camp.base)
                .map_or(900.0, |r| now - r.when);
            // From as far as a scout still sees and is not seen.
            let to = camp.at + (at - camp.at).normalize_or(Vec2::X) * STAND_OFF;
            if age > 120.0 && free(to) {
                offer(2.0 * age.min(900.0), to, false);
            }
        }
        for (i, site) in self.sites.iter().enumerate() {
            let there = self.deposits.iter().filter(|d| d.site == Some(i as u32));
            let seen = there.filter_map(|d| view.known().stake(d.id));
            let seen = seen.map(|s| s.when).fold(f32::NEG_INFINITY, f32::max);
            let age = (now - seen).min(700.0);
            if site.is_contested() && view.has_found(i as u32) && age > 200.0 && free(site.at) {
                offer(age, site.at, false);
            }
        }
        let side = self.vistas.side as i32;
        for y in 0..side {
            for x in 0..side {
                let to = self.vistas.middle(x, y);
                if self.known(tribe, to) == Known::No
                    && self.land.contains(to, 16.0)
                    && self.nav.is_open(to, Mover::Foot)
                    && free(to)
                {
                    // The others live across the land, not behind the own camp.
                    let across = 1.0 - to.dot(home) / home.length_squared().max(1.0);
                    offer(500.0 + 250.0 * across.clamp(-1.0, 2.0), to, true);
                }
            }
        }
        best.map(|(_, to, unknown)| (to, unknown))
    }

    /// `tribe` stops looking for a way to `at`.
    pub(crate) fn give_up(&mut self, tribe: TribeId, at: Vec2) {
        let index = self.vistas.index(at);
        let land = &mut self.known[tribe.index()].land[index];
        *land = (*land).max(1);
    }

    /// What `tribe` knows.
    #[must_use]
    pub fn knowledge(&self, tribe: TribeId) -> &Knowledge {
        &self.known[tribe.index()]
    }

    /// The others through the eyes of `tribe`.
    #[must_use]
    pub fn view(&self, tribe: TribeId) -> View<'_> {
        View { world: self, tribe }
    }
}

/// The match as one tribe knows it: its own in full, the others as it sees or remembers them.
#[derive(Clone, Copy)]
pub struct View<'a> {
    world: &'a World,
    pub tribe: TribeId,
}

impl<'a> View<'a> {
    fn known(&self) -> &'a Knowledge {
        &self.world.known[self.tribe.index()]
    }

    /// The camps of its enemies it knows of.
    pub fn camps(&self) -> impl Iterator<Item = &'a Memory> + use<'a> {
        let (world, tribe) = (self.world, self.tribe);
        self.known()
            .buildings
            .iter()
            .filter(move |m| m.kind == BuildingKind::Camp && world.is_hostile(tribe, m.tribe))
    }

    /// Which people `of` is, once somebody saw anything of theirs.
    #[must_use]
    pub fn clan(&self, of: TribeId) -> Option<Clan> {
        self.world.clan_known(self.tribe, of)
    }

    /// Whether `of` spares who does not fight, once somebody met them.
    #[must_use]
    pub fn quarter(&self, of: TribeId) -> Option<bool> {
        self.clan(of).map(|_| self.world.tribes[of.index()].quarter)
    }

    /// The known camp of an enemy nearest to `at`.
    #[must_use]
    pub fn nearest_camp(&self, at: Vec2) -> Option<&'a Memory> {
        self.camps()
            .min_by(|a, b| a.at.distance(at).total_cmp(&b.at.distance(at)))
    }

    /// Whom of its enemies it sees or saw a short while ago.
    pub fn foes(&self) -> impl Iterator<Item = &'a Sighting> + use<'a> {
        let (world, tribe) = (self.world, self.tribe);
        self.known()
            .units
            .iter()
            .filter(move |s| world.is_hostile(tribe, s.tribe))
    }

    /// The enemies' strength it knows of within `reach` of `at`.
    #[must_use]
    pub fn threat(&self, at: Vec2, reach: f32) -> f32 {
        self.foes()
            .filter(|s| s.at.distance_squared(at) < reach * reach)
            .map(|s| s.power)
            .sum()
    }

    /// Its own soldiers and manned guns within `reach` of `at`.
    #[must_use]
    pub fn strength(&self, at: Vec2, reach: f32) -> f32 {
        let near = |spot: Vec2| spot.distance_squared(at) < reach * reach;
        let people = self.world.folk(self.tribe).filter(|p| near(p.spot()));
        let guns = self
            .world
            .vehicles_of(self.tribe)
            .filter(|v| v.is_manned() && near(v.spot()));
        let world = self.world;
        people.map(|p| world.worth(p)).sum::<f32>() + guns.map(|v| world.fire(v)).sum::<f32>()
    }

    /// Whether it has found `site`.
    #[must_use]
    pub fn has_found(&self, site: u32) -> bool {
        let at = self.world.sites[site as usize].at;
        self.world.known(self.tribe, at) != Known::No
    }

    /// What it believes to be left of a deposit; nothing of one it never saw.
    #[must_use]
    pub fn left_of(&self, deposit: DepositId) -> f32 {
        if self.world.sees_all(self.tribe) {
            return self.world.deposits[deposit.index()].amount;
        }
        self.known().stake(deposit).map_or(0.0, |s| s.amount)
    }

    /// What it believes to be left at `site`. Of a site it knows only from a map it expects
    /// everything.
    #[must_use]
    pub fn left_at(&self, site: u32) -> crate::goods::Stock {
        let mut left = crate::goods::Stock::default();
        for deposit in self.world.deposits.iter().filter(|d| d.site == Some(site)) {
            left[deposit.good] += match self.known().stake(deposit.id) {
                Some(stake) => stake.amount,
                None if self.has_found(site) => deposit.full,
                None => 0.0,
            };
        }
        left
    }

    /// The vehicles of enemies it saw, whose they are and where they were.
    pub fn vehicles(&self) -> impl Iterator<Item = (TribeId, Vec2)> + use<'a> {
        self.foes()
            .filter(|s| matches!(s.unit, Unit::Vehicle(_)))
            .map(|s| (s.tribe, s.at))
    }

    /// The unarmed people of enemies it saw.
    pub fn unarmed(&self) -> impl Iterator<Item = Vec2> + use<'a> {
        self.foes()
            .filter(|s| matches!(s.unit, Unit::Person(_)) && s.power == 0.0)
            .map(|s| s.at)
    }

    /// How many `of` has, from what was seen at its camps, or `None` if nobody saw one.
    #[must_use]
    pub fn count(&self, of: TribeId) -> Option<Count> {
        let world = self.world;
        if of == self.tribe || world.sees_all(self.tribe) {
            return Some(Count {
                people: world.folk(of).count(),
                soldiers: world.folk(of).filter(|p| p.is_soldier()).count(),
                vehicles: world.vehicles_of(of).count(),
                exact: true,
                age: 0.0,
            });
        }
        let mut reports = self
            .known()
            .reports
            .iter()
            .filter(|r| r.tribe == of)
            .peekable();
        reports.peek()?;
        let nothing = Count {
            exact: true,
            ..Count::default()
        };
        Some(reports.fold(nothing, |sum, report| Count {
            people: sum.people + report.people,
            soldiers: sum.soldiers + report.soldiers,
            vehicles: sum.vehicles + report.vehicles,
            exact: sum.exact && report.exact,
            age: sum.age.max(world.seconds() - report.when),
        }))
    }

    /// What it expects between an attacker and `camp`. What nobody counted is taken for more than
    /// was seen, and what was counted long ago for more than it was.
    #[must_use]
    pub fn defence(&self, camp: &Memory) -> f32 {
        let world = self.world;
        let posts = |id: &Memory| id.base == camp.base && id.kind.is_post() && id.built >= 1.0;
        let posts = 0.5 * self.known().buildings.iter().filter(|m| posts(m)).count() as f32;
        let there = self.threat(camp.at, HOME);
        // Whoever knows the people knows how they stand by their walls.
        let firm = self
            .clan(camp.tribe)
            .map_or(1.0, |clan| clan.ways().stands_firm);
        if world.is_clear_day() {
            let all: f32 = world.folk(camp.tribe).map(power).sum();
            return firm * AT_HOME * there.max(0.6 * all) + posts;
        }
        let Some(report) = self.known().report(camp.base) else {
            return there + posts + 6.0;
        };
        let age = world.seconds() - report.when;
        let counted = if report.exact {
            report.power
        } else {
            // Those one glimpses are not all: they may well be as many as we are.
            let ours: f32 = world.folk(self.tribe).map(power).sum();
            (1.4 * report.power + 3.0).max(0.9 * ours)
        };
        firm * AT_HOME * there.max(counted * (1.0 + (age / 600.0).min(0.6))) + posts
    }

    /// What taking `camp` would bring, as far as it is known.
    #[must_use]
    pub fn prize(&self, camp: BaseId) -> Prize {
        let known = self.known().buildings.iter();
        let known = known.filter(|m| m.base == camp && m.built >= 1.0);
        let mut prize = Prize::default();
        for building in known {
            let spec = building.kind.spec();
            prize.scrap += spec.scrap;
            if spec.trade.is_some_and(crate::Profession::is_closed) {
                prize.places += spec.places;
            }
        }
        if let Some(report) = self.known().report(camp) {
            prize.grown = (report.people - report.children).saturating_sub(report.soldiers);
            prize.children = report.children;
            prize.women = report.women;
            prize.seam = report.seam;
            prize.counted = report.exact;
        }
        prize
    }

    /// Whether it knows that `of` has next to nobody left who fights.
    #[must_use]
    pub fn is_helpless(&self, of: TribeId, below: usize) -> bool {
        let count = self.count(of);
        count.is_some_and(|c| c.exact && c.age < 200.0 && c.soldiers < below)
    }
}
