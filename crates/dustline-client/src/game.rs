//! A match being played: the simulation at its fixed rate, the player's input as its commands,
//! and the frame that shows it. It knows no window; [`crate::app`] and the offscreen run feed it.

mod pointing;
mod reports;

use crate::Start;
use crate::audio::Sounds;
use crate::camera::{Camera, FOV_Y};
use crate::controls::{self, Controls};
use crate::effects::Effects;
use crate::gpu::Gpu;
use crate::hud::{Button, Hud, News, Selection, Shown, Sort, Thing, is_idle};
use crate::settings::{Setting, Settings};
use crate::stage::{Ghost, Mark, Motion, Stage};
use dustline_sim::land::{MAP_SIZE, bearing};
use dustline_sim::replay::Match;
use dustline_sim::rival::{Doctrine, Mind, THINKS_EVERY};
use dustline_sim::{
    BaseId, BuildingKind, Command, Event, Order, Profession, Refusal, Route, Source, TICK, TribeId,
    Unit, VehicleId, VehicleKind,
};
use render_engine::glam::{Vec2, Vec3};
use render_engine::grading::{ColorGrading, ColorGradingGlobal, ColorGradingSection};
use render_engine::scene::{
    Ambient, Camera as Lens, Fog, FogFalloff, Scene, ShadowFilter, ShadowMapSizes, Sky, Sun,
    SunShadows, Tonemapping,
};
use reports::Reports;

/// The player's tribe.
pub const US: TribeId = TribeId(0);
/// A slow frame plays at most so many ticks: the match slows down instead of falling behind.
const MOST_TICKS: u32 = 8;
/// Particles catch up by at most so many ticks a frame.
const MOST_PARTICLE_STEPS: u32 = 60;
/// Keys move the camera by this share of its distance, and turn it by so many radians, a second.
const PAN: f32 = 0.95;
const TURN: f32 = 1.7;
const ZOOM: f32 = 1.5;
/// Dragging turns the camera by this many radians per layout pixel.
const ORBIT: f32 = 0.006;
/// Seconds a refusal and an order's mark stay.
const REFUSED: f32 = 2.6;
const MARKED: f32 = 0.7;

/// What a held pointer does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drag {
    Orbit,
    Pan,
}

/// What the next click on the land means.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Mode {
    Place(BuildingKind),
    Found(VehicleId),
    Escort,
}

pub struct Game {
    play: Match,
    /// Who leads the player's tribe when nobody does.
    mind: Option<Mind>,
    autoplay: bool,
    base: BaseId,
    paused: bool,
    speed: u8,
    /// Time not yet played (seconds), and the time shown.
    owed: f32,
    seconds: f32,
    motion: Motion,
    stage: Stage,
    effects: Effects,
    sounds: Option<Sounds>,
    camera: Camera,
    controls: Controls,
    settings: Settings,
    hud: Hud,
    selection: Selection,
    /// Vehicles belong to squads too; people's squads are in the match.
    wheels: Vec<(u8, VehicleId)>,
    mode: Option<Mode>,
    /// How the next building is turned against the camp, in eighths of a turn.
    turned: u8,
    people_open: bool,
    help_open: bool,
    sort: Sort,
    scroll: usize,
    reports: Reports,
    refusal: Option<(Refusal, f32)>,
    /// Where orders sent somebody, and for how much longer it is marked.
    orders: Vec<(Mark, f32)>,
    pointer: Option<Vec2>,
    /// Where the selecting rectangle began.
    frame: Option<Vec2>,
    /// The map on the panel while the pointer is held on it.
    on_map: Option<(Vec2, f32)>,
    last_click: (f32, Option<Unit>),
    /// The frame's size, and physical pixels per layout pixel.
    size: Vec2,
    density: f32,
    /// Ticks the particles have not seen yet.
    particle_steps: u32,
    shots: u32,
}

fn camera_at(play: &Match) -> Camera {
    let world = &play.world;
    let home = world.bases[0].at;
    let ahead = home - home.normalize_or(Vec2::X) * 30.0;
    Camera::new(home + (ahead - home) * 0.15, ahead)
}

impl Game {
    /// Sets the first match up in `gpu`'s world. Without `sounds` it is a run nobody sees, which
    /// keeps no options and explains nothing.
    pub fn new(gpu: &mut Gpu, mut sounds: Option<Sounds>, start: Start) -> Self {
        let play = Match::new(start.seed.unwrap_or_else(crate::new_seed));
        let stage = Stage::new(&mut gpu.world, &play.world);
        let effects = Effects::new(gpu);
        gpu.set_grading(grading());
        let settings = Settings::open(sounds.is_some());
        if let Some(sounds) = &mut sounds {
            sounds.set_volume(settings.share(Setting::Volume));
        }
        let mut motion = Motion::default();
        motion.read(&play.world);
        Self {
            camera: camera_at(&play),
            play,
            mind: start.autoplay.then(|| Mind::new(Doctrine::STEADY)),
            autoplay: start.autoplay,
            base: BaseId(0),
            paused: false,
            speed: 1,
            owed: 0.0,
            seconds: 0.0,
            motion,
            stage,
            effects,
            help_open: !start.autoplay && sounds.is_some(),
            sounds,
            controls: Controls::new(),
            settings,
            hud: Hud::default(),
            selection: Selection::default(),
            wheels: Vec::new(),
            mode: None,
            turned: 0,
            people_open: false,
            sort: Sort::Trouble,
            scroll: 0,
            reports: Reports::default(),
            refusal: None,
            orders: Vec::new(),
            pointer: None,
            frame: None,
            on_map: None,
            last_click: (0.0, None),
            size: Vec2::new(gpu.size().0 as f32, gpu.size().1 as f32),
            density: 1.0,
            particle_steps: 0,
            shots: 0,
        }
    }

    pub fn controls(&mut self) -> &mut Controls {
        &mut self.controls
    }

    pub fn set_frame(&mut self, size: Vec2, density: f32) {
        self.size = size;
        self.density = density;
    }

    /// A user gesture happened: the browser lets sound start.
    pub fn unlock_sound(&mut self) {
        if let Some(sounds) = &mut self.sounds {
            sounds.unlock();
        }
    }

    fn restart(&mut self, gpu: &mut Gpu, seed: u64) {
        self.play = Match::new(seed);
        self.mind = self.autoplay.then(|| Mind::new(Doctrine::STEADY));
        self.motion = Motion::default();
        self.motion.read(&self.play.world);
        self.stage.restart(&mut gpu.world, &self.play.world);
        self.camera = camera_at(&self.play);
        self.base = BaseId(0);
        self.selection = Selection::default();
        self.wheels.clear();
        self.mode = None;
        self.reports = Reports::default();
        self.refusal = None;
        self.orders.clear();
        self.people_open = false;
        self.help_open = false;
        self.paused = false;
        self.owed = 0.0;
    }

    fn cue(&mut self, kind: &str) {
        let now = self.now_ms();
        if let Some(sounds) = &mut self.sounds {
            sounds.cue(kind, None, now);
        }
    }

    /// Gives a command of the player's and says so.
    fn command(&mut self, command: Command) -> bool {
        match self.play.apply(US, command) {
            Ok(()) => {
                self.refusal = None;
                self.cue("ui.order");
                true
            }
            Err(refusal) => {
                self.refusal = Some((refusal, REFUSED));
                self.cue("ui.refused");
                false
            }
        }
    }

    fn mark(&mut self, at: Vec2, color: Vec3) {
        let mark = Mark {
            at: self.play.world.land.above(at, 0.0),
            radius: 1.6,
            color,
        };
        self.orders.push((mark, MARKED));
    }

    pub fn drag(&mut self, how: Drag, by: Vec2) {
        match how {
            Drag::Orbit => {
                let by = by * (ORBIT / self.density);
                self.camera.orbit(by.x, by.y);
            }
            // The ground stays under the pointer.
            Drag::Pan => {
                let metres = self.camera.metres_per_pixel(self.size.y);
                self.camera.pan(-by.x * metres, by.y * metres * 1.25);
            }
        }
    }

    /// Zooms by wheel notches or a pinch (positive comes closer), or scrolls the list.
    pub fn wheel(&mut self, notches: f32) {
        let over = self.pointer.and_then(|at| self.hud.button(at));
        if self.people_open && matches!(over, Some(Button::Pick(_) | Button::Panel)) {
            let most = self.play.world.folk(US).count().saturating_sub(17) as f32;
            self.scroll = (self.scroll as f32 - notches * 3.0).clamp(0.0, most) as usize;
        } else {
            self.camera.zoom(0.87f32.powf(notches));
        }
    }

    fn push(&mut self, gpu: &mut Gpu, button: Button) {
        if !matches!(button, Button::Panel | Button::Map(..)) {
            self.cue("ui.click");
        }
        let base = self.base;
        match button {
            Button::Panel => {}
            Button::Base(id) => {
                self.base = id;
                self.camera.look_at(self.play.world.bases[id.index()].at);
            }
            Button::TrainOne(to) => {
                let world = &self.play.world;
                let hand = world
                    .residents(base)
                    .filter(|p| p.profession == Profession::Hand && p.training.is_none())
                    .filter(|p| p.is_up() && p.order.is_none())
                    .min_by_key(|p| p.is_wounded());
                if let Some(id) = hand.map(|p| p.id) {
                    self.command(Command::Train {
                        people: vec![id],
                        to,
                    });
                } else {
                    self.refusal = Some((Refusal::NobodyFree, REFUSED));
                }
            }
            Button::Train(to) => {
                let people = self.selection.people().collect();
                self.command(Command::Train { people, to });
            }
            Button::SelectTrade(trade) => {
                let world = &self.play.world;
                let people = world
                    .residents(base)
                    .filter(|p| p.profession == trade && p.is_up() && p.training.is_none());
                self.selection = Selection {
                    units: people.map(|p| Unit::Person(p.id)).collect(),
                    thing: None,
                };
            }
            Button::NextIdle => self.next_idle(),
            Button::Pick(id) => {
                self.selection = Selection {
                    units: vec![Unit::Person(id)],
                    thing: None,
                };
                self.camera
                    .look_at(self.play.world.people[id.index()].spot());
            }
            Button::Build(kind) => {
                let stock = self.play.world.bases[base.index()].stock;
                if stock[dustline_sim::Resource::Scrap] < kind.spec().scrap {
                    self.refusal = Some((Refusal::TooExpensive, REFUSED));
                } else {
                    self.mode = Some(Mode::Place(kind));
                }
            }
            Button::Make(workshop, kind) => {
                self.command(Command::Make { workshop, kind });
            }
            Button::Demolish(building) => {
                self.command(Command::Demolish { building });
            }
            Button::Focus(base, good) => {
                self.command(Command::Focus { base, good });
            }
            Button::Hold => self.order(Order::Hold),
            Button::Release => {
                let units = self.selection.units.clone();
                self.command(Command::Release { units });
            }
            Button::Escort => self.mode = Some(Mode::Escort),
            Button::Haul => self.haul_from_far(),
            Button::Found => {
                let world = &self.play.world;
                let truck = self
                    .selection
                    .vehicles()
                    .find(|id| world.vehicles[id.index()].kind == VehicleKind::Truck);
                self.mode = truck.map(Mode::Found);
            }
            Button::Unload(vehicle) => {
                self.command(Command::Unload { vehicle });
            }
            Button::Pause => self.paused = !self.paused,
            Button::Speed(speed) => {
                self.speed = speed;
                self.paused = false;
            }
            Button::People => self.people_open = !self.people_open,
            Button::Sort(sort) => {
                self.sort = sort;
                self.scroll = 0;
            }
            Button::Help => self.help_open = !self.help_open,
            Button::Step(setting, steps) => {
                self.settings.step(setting, i64::from(steps));
                let volume = self.settings.share(Setting::Volume);
                if let Some(sounds) = &mut self.sounds {
                    sounds.set_volume(volume);
                }
            }
            Button::Restart => {
                let seed = self.play.world.seed;
                self.restart(gpu, seed);
            }
            Button::NewLand => self.restart(gpu, crate::new_seed()),
            Button::Visit(at) => self.camera.look_at(at),
            Button::Map(at, side) => {
                self.on_map = Some((at, side));
                self.look_on_map();
            }
        }
    }

    fn look_on_map(&mut self) {
        if let (Some((at, side)), Some(pointer)) = (self.on_map, self.pointer) {
            let share = ((pointer - at) / side).clamp(Vec2::ZERO, Vec2::ONE);
            self.camera.look_at((share - 0.5) * MAP_SIZE);
        }
    }

    fn next_idle(&mut self) {
        let world = &self.play.world;
        let idle: Vec<_> = world
            .folk(US)
            .filter(|p| is_idle(p))
            .map(|p| p.id)
            .collect();
        let after = self.selection.people().next();
        let next = idle
            .iter()
            .find(|id| after.is_none_or(|after| **id > after))
            .or(idle.first());
        if let Some(id) = next {
            self.selection = Selection {
                units: vec![Unit::Person(*id)],
                thing: None,
            };
            self.camera.look_at(world.people[id.index()].spot());
        }
    }

    fn order(&mut self, order: Order) {
        let units = self.selection.units.clone();
        if !units.is_empty() {
            self.command(Command::Order { units, order });
        }
    }

    fn haul_from_far(&mut self) {
        let site = self.play.world.sites.iter().position(|site| site.far);
        if let Some(site) = site {
            self.haul(Source::Site(site as u32));
        }
    }

    /// Lets every selected truck haul from `from` to the shown base.
    fn haul(&mut self, from: Source) {
        let trucks: Vec<_> = self.selection.vehicles().collect();
        for vehicle in trucks {
            if self.play.world.vehicles[vehicle.index()].kind == VehicleKind::Truck {
                let route = Route {
                    from,
                    to: self.base,
                    good: None,
                };
                self.command(Command::Haul { vehicle, route });
            }
        }
    }

    fn form_squad(&mut self, squad: u8) {
        let people: Vec<_> = self.selection.people().collect();
        self.wheels.retain(|(known, _)| *known != squad);
        self.wheels
            .extend(self.selection.vehicles().map(|id| (squad, id)));
        let before: Vec<_> = self
            .play
            .world
            .folk(US)
            .filter(|p| p.squad == Some(squad))
            .map(|p| p.id)
            .collect();
        if !before.is_empty() {
            let _ = self.play.apply(
                US,
                Command::Squad {
                    people: before,
                    squad: None,
                },
            );
        }
        if !people.is_empty() {
            self.command(Command::Squad {
                people,
                squad: Some(squad),
            });
        }
    }

    fn select_squad(&mut self, squad: u8) {
        let world = &self.play.world;
        let people = world
            .folk(US)
            .filter(|p| p.squad == Some(squad) && p.is_up());
        let mut units: Vec<Unit> = people.map(|p| Unit::Person(p.id)).collect();
        let wheels = self.wheels.iter().filter(|(known, _)| *known == squad);
        units.extend(
            wheels
                .filter(|(_, id)| !world.vehicles[id.index()].gone)
                .map(|(_, id)| Unit::Vehicle(*id)),
        );
        if units.is_empty() {
            return;
        }
        // Asked for twice, the camera goes there.
        if self.selection.units == units {
            let spots: Vec<Vec2> = units.iter().filter_map(|u| world.unit_spot(*u)).collect();
            let middle = spots.iter().sum::<Vec2>() / spots.len().max(1) as f32;
            self.camera.look_at(middle);
        }
        self.selection = Selection { units, thing: None };
    }

    fn cancel(&mut self) {
        if self.help_open {
            self.help_open = false;
        } else if self.mode.take().is_some() || self.frame.take().is_some() {
        } else if self.people_open {
            self.people_open = false;
        } else {
            self.selection = Selection::default();
        }
    }

    fn take_input(&mut self, gpu: &mut Gpu, seconds: f32) {
        for action in self.controls.take_pressed() {
            match action.as_str() {
                controls::HOME => {
                    let home = self.play.world.bases[self.base.index()].at;
                    self.camera.look_at(home);
                }
                controls::PAUSE => self.push(gpu, Button::Pause),
                controls::FASTER => self.push(gpu, Button::Speed((self.speed * 2).min(4))),
                controls::SLOWER => self.push(gpu, Button::Speed((self.speed / 2).max(1))),
                controls::PEOPLE => self.push(gpu, Button::People),
                controls::HELP => self.push(gpu, Button::Help),
                controls::CANCEL => self.cancel(),
                controls::SOLDIERS => {
                    let soldiers = self.play.world.folk(US);
                    let soldiers = soldiers.filter(|p| p.is_soldier() && p.is_up());
                    self.selection = Selection {
                        units: soldiers.map(|p| Unit::Person(p.id)).collect(),
                        thing: None,
                    };
                }
                controls::NEXT_IDLE => self.next_idle(),
                controls::HOLD => self.order(Order::Hold),
                controls::RELEASE if !self.selection.units.is_empty() => {
                    self.push(gpu, Button::Release);
                }
                controls::ESCORT if !self.selection.units.is_empty() => {
                    self.mode = Some(Mode::Escort);
                }
                controls::TURN_BUILDING => self.turned = (self.turned + 1) % 8,
                other => {
                    if let Some(squad) = controls::squad_of(controls::SQUAD, other) {
                        self.select_squad(squad);
                    } else if let Some(squad) = controls::squad_of(controls::FORM_SQUAD, other) {
                        self.form_squad(squad);
                    }
                }
            }
        }
        let axis = |less, more| self.controls.axis(less, more);
        let mut way = Vec2::new(
            axis(controls::PAN_LEFT, controls::PAN_RIGHT),
            axis(controls::PAN_BACK, controls::PAN_AHEAD),
        );
        if let Some(at) = self.pointer
            && !self.help_open
            && self.on_map.is_none()
        {
            let edge = 5.0 * self.density;
            let push = |at: f32, size: f32| {
                f32::from(u8::from(at > size - edge)) - f32::from(u8::from(at < edge))
            };
            way += Vec2::new(push(at.x, self.size.x), -push(at.y, self.size.y));
        }
        let quick = self.settings.share(Setting::CameraSpeed);
        let by = way.clamp_length_max(1.0) * self.camera.distance() * PAN * quick * seconds;
        if by != Vec2::ZERO {
            self.camera.pan(by.x, by.y);
        }
        let turn = axis(controls::TURN_LEFT, controls::TURN_RIGHT) * TURN * seconds;
        let zoom = axis(controls::ZOOM_OUT, controls::ZOOM_IN) * ZOOM * seconds;
        if turn != 0.0 {
            self.camera.orbit(turn, 0.0);
        }
        if zoom != 0.0 {
            self.camera.zoom((-zoom).exp());
        }
    }

    fn now_ms(&self) -> f64 {
        f64::from(self.seconds) * 1000.0
    }

    fn tick(&mut self, gpu: &mut Gpu) {
        if let Some(mind) = &mut self.mind
            && self.play.world.tick.is_multiple_of(THINKS_EVERY)
        {
            for command in mind.think(&self.play.world, US) {
                let _ = self.play.apply(US, command);
            }
        }
        self.play.world.tick();
        let events = self.play.world.take_events();
        self.motion.read(&self.play.world);
        self.shots = self.shots * 9 / 10;
        for event in &events {
            match *event {
                Event::Shot {
                    from, to, heavy, ..
                } => {
                    self.shots += 10;
                    self.stage.shot(from, to, heavy);
                }
                Event::Founded(id) if self.play.world.bases[id.index()].tribe == US => {
                    self.base = id;
                }
                _ => {}
            }
        }
        self.effects.tick(gpu, &self.play.world, &events);
        let now = self.now_ms();
        if let Some(sounds) = &mut self.sounds {
            sounds.tick(&self.play.world, &events, US, now);
        }
        if self.reports.tick(&self.play.world, &events, self.base) {
            self.cue("news.alarm");
        }
        self.tidy();
    }

    /// Lets go of what is no longer there.
    fn tidy(&mut self) {
        let world = &self.play.world;
        self.selection.units.retain(|unit| match unit {
            Unit::Person(id) => world.people[id.index()].is_here(),
            Unit::Vehicle(id) => !world.vehicles[id.index()].gone,
        });
        let stays = match self.selection.thing {
            Some(Thing::Building(id)) => !world.buildings[id.index()].gone,
            Some(Thing::Deposit(id)) => world.deposits[id.index()].amount > 0.0,
            Some(Thing::Enemy(unit)) => world.unit_spot(unit).is_some(),
            None => true,
        };
        if !stays {
            self.selection.thing = None;
        }
        if let Some(Mode::Found(id)) = self.mode
            && world.vehicles[id.index()].gone
        {
            self.mode = None;
        }
        if world.bases[self.base.index()].lost
            && let Some(other) = world.bases_of(US).next()
        {
            self.base = other.id;
        }
    }

    /// Plays `seconds`: the ticks that fit into them.
    pub fn play(&mut self, gpu: &mut Gpu, seconds: f32) {
        self.take_input(gpu, seconds);
        self.seconds += seconds;
        let mut ticks = 0;
        if !self.paused && !self.help_open {
            self.owed += seconds * f32::from(self.speed);
            while self.owed >= TICK {
                if ticks == MOST_TICKS {
                    self.owed = 0.0;
                    break;
                }
                self.owed -= TICK;
                self.tick(gpu);
                ticks += 1;
            }
        }
        self.particle_steps = (self.particle_steps + ticks).min(MOST_PARTICLE_STEPS);
        self.stage.pass(seconds);
        self.reports.pass(seconds);
        self.refusal = self
            .refusal
            .map(|(why, left)| (why, left - seconds))
            .filter(|(_, left)| *left > 0.0);
        self.orders.retain_mut(|(mark, left)| {
            *left -= seconds;
            mark.radius = 0.5 + 1.5 * (*left / MARKED).max(0.0);
            *left > 0.0
        });
        self.camera.tick(seconds, &self.play.world.land);
    }

    /// How the building being placed would stand.
    fn ghost(&self) -> Option<Ghost> {
        let kind = match self.mode? {
            Mode::Place(kind) => kind,
            Mode::Found(_) => BuildingKind::Camp,
            Mode::Escort => return None,
        };
        let at = self.ground(self.pointer?)?;
        let world = &self.play.world;
        let fits = match self.mode? {
            Mode::Place(kind) => world.check_place(self.base, kind, at).is_ok(),
            _ => world.check_founding(at).is_ok(),
        };
        Some(Ghost {
            kind,
            at,
            yaw: self.yaw_at(at),
            fits,
        })
    }

    /// Buildings stand around their camp unless the player turns them.
    fn yaw_at(&self, at: Vec2) -> f32 {
        let away = bearing(at - self.play.world.bases[self.base.index()].at);
        away + std::f32::consts::FRAC_PI_2 + f32::from(self.turned) * std::f32::consts::FRAC_PI_4
    }

    /// Draws the match as it is.
    ///
    /// # Errors
    ///
    /// If the GPU fails.
    pub fn draw(&mut self, gpu: &mut Gpu) -> Result<(), String> {
        let share = (self.owed / TICK).clamp(0.0, 1.0);
        let marks = self.marks(share);
        let ghost = self.ghost();
        self.stage.show(
            &mut gpu.world,
            &self.play.world,
            &self.motion,
            share,
            &marks,
            ghost,
        );
        let bars = self.bars(share);
        let corner = |x: f32, y: f32| self.ground(self.size * Vec2::new(x, y));
        let sight = [
            corner(0.0, 0.0),
            corner(1.0, 0.0),
            corner(1.0, 1.0),
            corner(0.0, 1.0),
        ];
        let mode = self.mode.map(|mode| match mode {
            Mode::Place(kind) => format!(
                "Click where the {} goes; R turns it, Esc cancels",
                kind.spec().name.to_lowercase()
            ),
            Mode::Found(_) => "Click where the new camp goes, far from any other".to_owned(),
            Mode::Escort => "Click whom to stay with".to_owned(),
        });
        let news: Vec<News> = self.reports.news().to_vec();
        self.hud.lay_out(
            &Shown {
                world: &self.play.world,
                us: US,
                base: self.base,
                selection: &self.selection,
                pointer: self.pointer.unwrap_or(Vec2::splat(-1.0)),
                paused: self.paused,
                speed: self.speed,
                trend: self.reports.trend(),
                news: &news,
                people_open: self.people_open,
                help_open: self.help_open,
                sort: self.sort,
                scroll: self.scroll,
                mode: mode.as_deref(),
                settings: &self.settings,
                bars: &bars,
                sight,
                frame: self.frame.zip(self.pointer),
                refusal: self.refusal.map(|(why, _)| why),
            },
            self.size,
            self.density,
        );
        let (eye, forward) = self.camera.eye();
        if let Some(sounds) = &mut self.sounds {
            sounds.pump(eye, self.camera.right());
        }
        let mut scene = scene(eye, forward, self.camera.distance());
        let steps = std::mem::take(&mut self.particle_steps);
        gpu.render(&mut scene, self.hud.items(), steps)
    }

    /// Whether shots are being fired now.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn is_fight_on(&self) -> bool {
        self.shots > 60
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn world(&self) -> &dustline_sim::World {
        &self.play.world
    }

    /// Sets the camera and the panels up for a picture.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn pose(&mut self, at: Vec2, distance: f32, yaw: f32, pitch: f32) {
        self.camera.set(at, distance, yaw, pitch);
        self.camera.tick(100.0, &self.play.world.land);
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn open(&mut self, panel: &str) {
        match panel {
            "people" => self.people_open = true,
            "help" => self.help_open = true,
            "soldier" | "truck" | "workshop" | "camp" | "soldiers" => {
                let world = &self.play.world;
                let mut soldiers = world.folk(US).filter(|p| p.is_soldier());
                let building = |kind| {
                    let mut all = world.buildings_of(self.base);
                    all.find(|b| b.kind == kind).map(|b| Thing::Building(b.id))
                };
                let (units, thing) = match panel {
                    "soldier" => (
                        soldiers
                            .next()
                            .map(|p| Unit::Person(p.id))
                            .into_iter()
                            .collect(),
                        None,
                    ),
                    "soldiers" => (soldiers.map(|p| Unit::Person(p.id)).collect(), None),
                    "truck" => {
                        let truck = world.vehicles_of(US).next().map(|v| Unit::Vehicle(v.id));
                        (truck.into_iter().collect(), None)
                    }
                    "workshop" => (Vec::new(), building(BuildingKind::Workshop)),
                    _ => (Vec::new(), building(BuildingKind::Camp)),
                };
                self.selection = Selection { units, thing };
            }
            _ => {}
        }
    }

    /// What the page and its checks can read (`window.dustline`).
    pub fn state(&self, renderer: &str) -> String {
        let world = &self.play.world;
        let tribe = |id: TribeId| {
            let info = &world.tribes[id.index()];
            serde_json::json!({
                "people": world.folk(id).count(),
                "soldiers": world.folk(id).filter(|p| p.is_soldier()).count(),
                "learning": world.folk(id).filter(|p| p.training.is_some()).count(),
                "buildings": world.bases_of(id).map(|b| world.buildings_of(b.id).count()).sum::<usize>(),
                "vehicles": world.vehicles_of(id).count(),
                "dead": info.dead,
                "left": info.left,
            })
        };
        let stock = world.bases[self.base.index()].stock;
        serde_json::json!({
            "renderer": renderer,
            "seed": world.seed,
            "ticks": world.tick,
            "hash": format!("{:016x}", world.hash()),
            "us": tribe(US),
            "them": tribe(TribeId(1)),
            "stock": dustline_sim::Resource::ALL.map(|good| stock[good]),
            "selected": self.selection.units.len(),
            "ordered": world.folk(US).filter(|p| p.order.is_some()).count(),
            "hauling": world.vehicles_of(US).filter(|v| v.route.is_some()).count(),
            "bases": world.bases_of(US).count(),
            "asking": self.mode.is_some(),
            "help": self.help_open,
            "paused": self.paused,
            "placing": matches!(self.mode, Some(Mode::Place(_))),
            "buttons": self.hud.places(),
            "winner": world.winner.map(|w| w.0),
        })
        .to_string()
    }
}

fn grading() -> ColorGrading {
    let section = ColorGradingSection {
        saturation: 1.08,
        contrast: 1.03,
        ..ColorGradingSection::default()
    };
    ColorGrading::with_identical_sections(
        ColorGradingGlobal {
            temperature: 0.04,
            ..ColorGradingGlobal::default()
        },
        section,
    )
}

/// The light of the wasteland: a low sun through dust.
fn scene(eye: Vec3, forward: Vec3, distance: f32) -> Scene {
    Scene {
        camera: Lens {
            eye,
            target: eye + forward,
            fov_y: FOV_Y,
            near: 0.5,
            ev100: 12.6,
            shadow_filter: ShadowFilter::Gaussian,
            tonemapping: Tonemapping::AcesFitted,
        },
        clear_color: Vec3::new(0.62, 0.45, 0.30),
        sun: Some(Sun {
            direction: Vec3::new(0.58, -0.70, 0.42).normalize(),
            color: Vec3::new(1.0, 0.84, 0.64),
            illuminance: 38_000.0,
            shadows: Some(SunShadows {
                first_cascade_far_bound: (distance * 1.1).clamp(30.0, 120.0),
                max_distance: (distance * 3.0).clamp(140.0, 420.0),
                min_caster_texels: 1.0,
                ..SunShadows::default()
            }),
        }),
        moon: None,
        sky: Some(Sky::default()),
        point_lights: Vec::new(),
        spot_lights: Vec::new(),
        shadow_maps: ShadowMapSizes::default(),
        ambient: Ambient {
            color: Vec3::new(0.90, 0.84, 0.80),
            brightness: 3_600.0,
        },
        environment: None,
        fog: Some(Fog {
            color: Vec3::new(0.60, 0.44, 0.30).extend(0.6),
            falloff: FogFalloff::Linear {
                start: 170.0,
                end: 800.0,
            },
            ..Fog::default()
        }),
        overlay: Vec::new(),
        time: 0.0,
    }
}
