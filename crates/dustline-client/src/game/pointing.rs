//! The pointer on the land: what is under it, selecting, and what a right click orders.

use super::{Game, Mode, US};
use crate::gpu::Gpu;
use crate::hud::{Bar, Button, Selection, Thing, sex_mark};
use crate::stage::Mark;
use dustline_sim::{
    Building, BuildingId, BuildingKind, Command, DepositId, Order, Refusal, Source, Target,
    TribeId, Unit,
};
use render_engine::glam::{Vec2, Vec3, Vec4};

/// What is under the pointer.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Under {
    Unit(Unit),
    Building(BuildingId),
    Deposit(DepositId),
    Ground(Vec2),
}

/// A pointer that moved less than this (layout pixels) clicked instead of dragging.
const STILL: f32 = 6.0;
/// Who expects a child is marked while the camera is nearer than this.
const MARKED_FROM: f32 = 75.0;
const OURS: Vec3 = Vec3::new(0.25, 1.6, 1.8);
const FOE: Vec3 = Vec3::new(2.2, 0.18, 0.08);
const GREEN: Vec3 = Vec3::new(0.3, 1.8, 0.4);

impl Game {
    /// The land under `pixel`.
    pub(super) fn ground(&self, pixel: Vec2) -> Option<Vec2> {
        let (eye, way) = self.camera.ray(pixel, self.size);
        self.play.world.land.cast(eye, way)
    }

    /// Whether the player's tribe sees `unit` now.
    pub(super) fn sees(&self, unit: Unit) -> bool {
        self.play.world.sees(US, target(unit))
    }

    /// Whether `building` stands as far as the player's tribe knows.
    pub(super) fn knows(&self, building: &Building) -> bool {
        let world = &self.play.world;
        if world.sees(US, Target::Building(building.id)) {
            !building.gone
        } else {
            world.knowledge(US).remembers(building.id)
        }
    }

    fn under(&self, pixel: Vec2) -> Option<Under> {
        let world = &self.play.world;
        // Units are small: whoever is nearest on the screen counts.
        let mut best: Option<(f32, Unit)> = None;
        let mut consider = |unit: Unit, feet: Vec3, tall: f32, wide: f32| {
            let Some(at) = self.camera.project(feet + Vec3::Y * tall, self.size) else {
                return;
            };
            let edge = self
                .camera
                .project(feet + self.camera.right() * wide, self.size);
            let foot = self.camera.project(feet, self.size);
            let reach = edge.zip(foot).map_or(0.0, |(a, b)| a.distance(b));
            let reach = reach.max(11.0 * self.density);
            let off = at.distance(pixel) / reach;
            if off < 1.0 && best.is_none_or(|(least, _)| off < least) {
                best = Some((off, unit));
            }
        };
        for person in &world.people {
            let unit = Unit::Person(person.id);
            if person.is_here() && person.is_outside() && self.sees(unit) {
                consider(Unit::Person(person.id), person.at, 1.1, 0.9);
            }
        }
        for vehicle in world.vehicles.iter().filter(|v| !v.gone) {
            if self.sees(Unit::Vehicle(vehicle.id)) {
                consider(Unit::Vehicle(vehicle.id), vehicle.at, 1.1, 2.6);
            }
        }
        if let Some((_, unit)) = best {
            return Some(Under::Unit(unit));
        }
        // Down the ray until it meets a building or the ground.
        let (eye, way) = self.camera.ray(pixel, self.size);
        let at = world.land.cast(eye, way)?;
        let end = world.land.above(at, 0.0);
        let steps = 48;
        let buildings = world.buildings.iter().filter(|b| self.knows(b));
        let buildings: Vec<_> = buildings.collect();
        let view = world.view(US);
        for step in 0..=steps {
            let back = 14.0 * (1.0 - step as f32 / steps as f32);
            let point = end - way * back;
            let spot = Vec2::new(point.x, point.z);
            for building in &buildings {
                let top = world.land.height(building.at) + 2.0 * building.kind.spec().half.y;
                if point.y < top && building.footprint().gap(spot) < 0.2 {
                    return Some(Under::Building(building.id));
                }
            }
        }
        let deposit = world
            .deposits
            .iter()
            .filter(|d| d.at.distance(at) < 3.0 && view.left_of(d.id) > 0.0)
            .min_by(|a, b| a.at.distance(at).total_cmp(&b.at.distance(at)));
        Some(deposit.map_or(Under::Ground(at), |d| Under::Deposit(d.id)))
    }

    fn tribe_of(&self, under: Under) -> Option<TribeId> {
        match under {
            Under::Unit(unit) => self.play.world.unit_tribe(unit),
            Under::Building(id) => Some(self.play.world.buildings[id.index()].tribe),
            _ => None,
        }
    }

    /// The pointer is at `at`, or has left the frame.
    pub fn point(&mut self, at: Option<Vec2>) {
        self.pointer = at;
        self.look_on_map();
    }

    /// The pointer went down on a panel at `at`; whether there was one.
    pub fn press_panel(&mut self, gpu: &mut Gpu, at: Vec2) -> bool {
        self.pointer = Some(at);
        let Some(button) = self.hud.button(at) else {
            return false;
        };
        self.push(gpu, button);
        true
    }

    /// The pointer went down on the land.
    pub fn press_land(&mut self, at: Vec2) {
        if self.mode.is_none() {
            self.frame = Some(at);
        }
    }

    /// The pointer went up again; `shift` adds to what is selected.
    pub fn release(&mut self, at: Vec2, shift: bool) {
        if self.on_map.take().is_some() {
            return;
        }
        if let Some(from) = self.frame.take() {
            if from.distance(at) > STILL * self.density {
                self.select_in(from, at, shift);
            } else {
                self.click(at, shift);
            }
        }
    }

    /// Whether the next click means something else than selecting.
    pub fn is_asking(&self) -> bool {
        self.mode.is_some()
    }

    /// Answers what the mode asks for with a click at `at`; `shift` asks again.
    pub fn answer(&mut self, at: Vec2, shift: bool) {
        let Some(mode) = self.mode else { return };
        let done = match mode {
            Mode::Place(kind) => self.ground(at).is_some_and(|at| {
                let command = Command::Build {
                    base: self.base,
                    kind,
                    at,
                    yaw: self.yaw_at(at),
                };
                self.command(command)
            }),
            Mode::Found(vehicle) => self
                .ground(at)
                .is_some_and(|at| self.command(Command::Found { vehicle, at })),
            Mode::Escort => match self.under(at) {
                Some(Under::Unit(unit)) if self.tribe_of(Under::Unit(unit)) == Some(US) => {
                    self.order(Order::Escort { unit });
                    true
                }
                _ => {
                    self.refusal = Some((Refusal::NotYours, super::REFUSED));
                    false
                }
            },
        };
        if done && !(shift && matches!(mode, Mode::Place(_))) {
            self.mode = None;
        }
    }

    /// Drops the mode, if there is one.
    pub fn dismiss(&mut self) -> bool {
        self.mode.take().is_some()
    }

    fn click(&mut self, at: Vec2, shift: bool) {
        let Some(under) = self.under(at) else { return };
        let ours = self.tribe_of(under) == Some(US);
        let (before, last) = self.last_click;
        self.last_click = (self.seconds, None);
        match under {
            Under::Unit(unit) if ours => {
                self.last_click.1 = Some(unit);
                let twice = last == Some(unit) && self.seconds - before < 0.4;
                if twice {
                    self.select_alike(unit);
                } else if shift {
                    self.selection.thing = None;
                    let units = &mut self.selection.units;
                    match units.iter().position(|known| *known == unit) {
                        Some(known) => drop(units.remove(known)),
                        None => units.push(unit),
                    }
                } else {
                    self.selection = Selection {
                        units: vec![unit],
                        thing: None,
                    };
                }
            }
            Under::Unit(unit) => self.look_into(Some(Thing::Enemy(unit))),
            Under::Building(id) => self.look_into(Some(Thing::Building(id))),
            Under::Deposit(id) => self.look_into(Some(Thing::Deposit(id))),
            Under::Ground(_) if !shift => self.look_into(None),
            Under::Ground(_) => {}
        }
    }

    fn look_into(&mut self, thing: Option<Thing>) {
        self.selection = Selection {
            units: Vec::new(),
            thing,
        };
        if let Some(Thing::Building(id)) = thing {
            let building = &self.play.world.buildings[id.index()];
            if building.tribe == US {
                self.base = building.base;
            }
        }
    }

    /// Everybody in sight who is like `unit`.
    fn select_alike(&mut self, unit: Unit) {
        let (from, to) = (Vec2::ZERO, self.size);
        let world = &self.play.world;
        let units = self
            .within(from, to)
            .into_iter()
            .filter(|other| match (unit, *other) {
                (Unit::Person(a), Unit::Person(b)) => {
                    world.people[a.index()].profession == world.people[b.index()].profession
                }
                (Unit::Vehicle(a), Unit::Vehicle(b)) => {
                    world.vehicles[a.index()].kind == world.vehicles[b.index()].kind
                }
                _ => false,
            });
        self.selection = Selection {
            units: units.collect(),
            thing: None,
        };
    }

    /// The player's units in a rectangle of the frame.
    fn within(&self, from: Vec2, to: Vec2) -> Vec<Unit> {
        let world = &self.play.world;
        let inside = |at: Vec3| {
            let at = self.camera.project(at + Vec3::Y, self.size);
            at.is_some_and(|at| at.cmpge(from).all() && at.cmple(to).all())
        };
        let people = world
            .folk(US)
            .filter(|p| p.is_up() && p.is_grown() && p.is_outside() && inside(p.at))
            .map(|p| Unit::Person(p.id));
        let vehicles = world
            .vehicles_of(US)
            .filter(|v| inside(v.at))
            .map(|v| Unit::Vehicle(v.id));
        people.chain(vehicles).collect()
    }

    fn select_in(&mut self, a: Vec2, b: Vec2, shift: bool) {
        let mut units = self.within(a.min(b), a.max(b));
        // Fighters first: a rectangle over a mixed crowd means them.
        let fights = |unit: &Unit| match unit {
            Unit::Person(id) => self.play.world.people[id.index()].is_soldier(),
            Unit::Vehicle(id) => self.play.world.vehicles[id.index()]
                .kind
                .build()
                .gun
                .is_some(),
        };
        if units.iter().any(&fights) && !shift {
            units.retain(fights);
        }
        if shift {
            for unit in units {
                if !self.selection.units.contains(&unit) {
                    self.selection.units.push(unit);
                }
            }
            self.selection.thing = None;
        } else {
            self.selection = Selection { units, thing: None };
        }
    }

    /// A finger's tap: it selects, and orders where a mouse would click right.
    pub fn tap(&mut self, at: Vec2) {
        if self.is_asking() {
            self.answer(at, false);
            return;
        }
        let ours = self.under(at).and_then(|under| self.tribe_of(under)) == Some(US);
        if self.selection.units.is_empty() || ours {
            self.click(at, false);
        } else {
            self.order_at(at, false);
        }
    }

    /// What a right click at `at` means for whoever is selected; `quiet` lets them go past the
    /// enemy.
    pub fn order_at(&mut self, at: Vec2, quiet: bool) {
        if self.selection.units.is_empty() {
            return;
        }
        let Some(under) = self.under(at) else { return };
        let ours = self.tribe_of(under) == Some(US);
        let people: Vec<_> = self.selection.people().collect();
        let vehicles: Vec<_> = self.selection.vehicles().collect();
        let world = &self.play.world;
        let place = match under {
            Under::Unit(unit) => world.unit_spot(unit),
            Under::Building(id) => Some(world.buildings[id.index()].at),
            Under::Deposit(id) => Some(world.deposits[id.index()].at),
            Under::Ground(at) => Some(at),
        };
        let Some(place) = place else { return };
        match under {
            Under::Unit(unit) if !ours => {
                let target = target(unit);
                self.order(Order::Attack { target });
                self.mark(place, FOE);
            }
            // Whoever gives quarter takes camps instead of tearing them down.
            Under::Building(id)
                if !ours
                    && world.tribes[super::US.index()].quarter
                    && !world.buildings[id.index()].kind.is_post() =>
            {
                self.go(place, quiet);
                self.mark(place, FOE);
            }
            Under::Building(id) if !ours => {
                let target = Target::Building(id);
                self.order(Order::Attack { target });
                self.mark(place, FOE);
            }
            Under::Unit(Unit::Vehicle(vehicle)) if !people.is_empty() => {
                self.command(Command::Board { people, vehicle });
                self.mark(place, OURS);
            }
            Under::Unit(unit @ Unit::Vehicle(_)) if !vehicles.contains(&vehicle_of(unit)) => {
                self.order(Order::Escort { unit });
                self.mark(place, OURS);
            }
            Under::Building(id) if world.buildings[id.index()].kind == BuildingKind::Camp => {
                let base = world.buildings[id.index()].base;
                let movers: Vec<_> = people
                    .into_iter()
                    .filter(|p| world.people[p.index()].base != base)
                    .collect();
                if !movers.is_empty() {
                    self.command(Command::Settle {
                        people: movers,
                        base,
                    });
                } else if !vehicles.is_empty() && base != self.base {
                    self.haul(Source::Base(base));
                } else {
                    self.go(place, quiet);
                }
                self.mark(place, OURS);
            }
            Under::Deposit(id) if !vehicles.is_empty() => {
                match world.deposits[id.index()].site {
                    Some(site) => self.haul(Source::Site(site)),
                    None => self.go(place, quiet),
                }
                self.mark(place, OURS);
            }
            _ => {
                self.go(place, quiet);
                self.mark(place, GREEN);
            }
        }
    }

    /// Has the selected guard the place they are at.
    pub(super) fn guard(&mut self) {
        let world = &self.play.world;
        let units = self.selection.units.iter();
        let spots: Vec<Vec2> = units.filter_map(|unit| world.unit_spot(*unit)).collect();
        if spots.is_empty() {
            return;
        }
        let at = spots.iter().sum::<Vec2>() / spots.len() as f32;
        self.order(Order::Guard { at });
        self.mark(at, OURS);
    }

    fn go(&mut self, to: Vec2, quiet: bool) {
        self.order(Order::Go { to, engage: !quiet });
    }

    /// The rings under whoever is selected, and where orders went.
    pub(super) fn marks(&self, share: f32) -> Vec<Mark> {
        let mut marks: Vec<Mark> = self.orders.iter().map(|(mark, _)| *mark).collect();
        let world = &self.play.world;
        for unit in &self.selection.units {
            let hidden = match unit {
                Unit::Person(id) => !world.people[id.index()].is_outside(),
                Unit::Vehicle(_) => false,
            };
            if let Some(at) = self.motion.place(*unit, share)
                && !hidden
            {
                marks.push(Mark {
                    at,
                    radius: wide(*unit),
                    color: OURS,
                });
            }
        }
        match self.selection.thing {
            Some(Thing::Enemy(unit)) => {
                if let Some(at) = self.motion.place(unit, share) {
                    marks.push(Mark {
                        at,
                        radius: wide(unit),
                        color: FOE,
                    });
                }
            }
            Some(Thing::Building(id)) => {
                let building = &world.buildings[id.index()];
                let ours = building.tribe == US;
                let half = building.kind.spec().half;
                marks.push(Mark {
                    at: world.land.above(building.at, 0.1),
                    radius: Vec2::new(half.x, half.z).length() + 0.7,
                    color: if ours { OURS } else { FOE },
                });
            }
            Some(Thing::Deposit(id)) => marks.push(Mark {
                at: world.land.above(world.deposits[id.index()].at, 0.0),
                radius: 3.2,
                color: Vec3::new(1.6, 1.1, 0.3),
            }),
            None => {}
        }
        marks
    }

    /// The bars over whoever is hurt or selected, and over what is being built.
    pub(super) fn bars(&self, share: f32) -> Vec<Bar> {
        let world = &self.play.world;
        let mut bars = Vec::new();
        let mut put = |at: Vec3, share: f32, wide: f32, color: Vec4| {
            if let Some(at) = self.camera.project(at, self.size) {
                bars.push(Bar {
                    at,
                    share: share.clamp(0.0, 1.0),
                    wide,
                    color,
                });
            }
        };
        let color = |ours: bool, share: f32| match (ours, share > 0.45) {
            (true, true) => Vec4::new(0.20, 0.75, 0.30, 1.0),
            (true, false) => Vec4::new(0.95, 0.55, 0.08, 1.0),
            (false, _) => Vec4::new(0.90, 0.10, 0.05, 1.0),
        };
        for person in &world.people {
            let unit = Unit::Person(person.id);
            if !person.is_here() || !person.is_outside() || !self.sees(unit) {
                continue;
            }
            if person.tribe == US
                && self.camera.distance() < MARKED_FROM
                && let Some(at) = self.motion.place(unit, share)
            {
                let top = 0.3 + 2.05 * person.growth();
                // The kit's figures show who is a woman and who a man, the plain ones do not.
                if !self.stage.has_kit() {
                    put(at + Vec3::Y * top, 1.0, 5.0, sex_mark(person).1);
                }
                if person.carrying.is_some() {
                    let gold = Vec4::new(0.95, 0.62, 0.14, 1.0);
                    put(at + Vec3::Y * (top + 0.25), 1.0, 5.0, gold);
                }
            }
            let health = match person.down {
                Some(left) => left / dustline_sim::combat::BLEEDING * 0.3,
                None => person.health / 100.0,
            };
            if (health < 0.9 || self.selection.units.contains(&unit))
                && let Some(at) = self.motion.place(unit, share)
            {
                let ours = person.tribe == US;
                put(at + Vec3::Y * 2.7, health, 24.0, color(ours, health));
            }
        }
        for vehicle in world.vehicles.iter().filter(|v| !v.gone) {
            let unit = Unit::Vehicle(vehicle.id);
            if !self.sees(unit) {
                continue;
            }
            let health = vehicle.health / vehicle.kind.build().toughness;
            if (health < 0.98 || self.selection.units.contains(&unit))
                && let Some(at) = self.motion.place(unit, share)
            {
                let ours = vehicle.tribe == US;
                put(at + Vec3::Y * 3.3, health, 46.0, color(ours, health));
            }
        }
        for building in world.buildings.iter().filter(|b| !b.gone) {
            if !world.sees(US, Target::Building(building.id)) {
                continue;
            }
            let spec = building.kind.spec();
            let top = world.land.above(building.at, 2.0 * spec.half.y + 1.2);
            let health = building.health / spec.toughness;
            if building.built < 1.0 {
                put(top, building.built, 56.0, Vec4::new(0.95, 0.62, 0.14, 1.0));
            } else if health < 0.98 {
                put(top, health, 56.0, color(building.tribe == US, health));
            }
        }
        bars
    }

    /// Whether the pointer is over a panel.
    pub fn is_on_panel(&self, at: Vec2) -> bool {
        self.hud
            .button(at)
            .is_some_and(|button| !matches!(button, Button::Map(..)))
    }
}

fn target(unit: Unit) -> Target {
    match unit {
        Unit::Person(id) => Target::Person(id),
        Unit::Vehicle(id) => Target::Vehicle(id),
    }
}

fn vehicle_of(unit: Unit) -> dustline_sim::VehicleId {
    match unit {
        Unit::Vehicle(id) => id,
        Unit::Person(_) => dustline_sim::VehicleId(u32::MAX),
    }
}

fn wide(unit: Unit) -> f32 {
    match unit {
        Unit::Person(_) => 0.85,
        Unit::Vehicle(_) => 3.1,
    }
}
