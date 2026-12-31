//! A match being played: the simulation at its fixed rate, the player's input as its commands,
//! and the frame that shows it. It knows no window; [`crate::app`] and the offscreen run feed it.

#[cfg(not(target_arch = "wasm32"))]
mod parade;
mod pointing;
mod reports;

use crate::Start;
use crate::audio::Sounds;
use crate::camera::{Camera, FOV_Y};
use crate::controls::{self, Controls};
use crate::effects::Effects;
use crate::gpu::Gpu;
use crate::hud::{Button, Choice, Hud, News, Selection, Shown, Sort, Thing, is_idle};
use crate::menu::{Left, Menu};
use crate::settings::{Setting, Settings};
use crate::stage::{Eyes, Ghost, Kits, Mark, Motion, Stage};
use crate::store::{self, Kept};
use dustline_sim::land::bearing;
use dustline_sim::replay::Match;
use dustline_sim::rival::{Doctrine, Mind, THINKS_EVERY};
use dustline_sim::{
    BaseId, BuildingKind, Command, Event, Known, Order, PersonId, Refusal, Route, Setup, Source,
    TICK, Target, TribeId, Unit, VehicleId, VehicleKind,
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
/// Seconds between two saves of a match that goes on.
const SAVES_EVERY: f32 = 30.0;
/// Before a match the camera goes around the land from here, so many radians a second.
const OVERLOOK: (f32, f32) = (150.0, 0.03);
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
    choosing: Option<Choice>,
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
    /// Seconds of the match the particles have not seen yet.
    unseen: f32,
    shots: u32,
    /// Shots between two enemies.
    #[cfg(not(target_arch = "wasm32"))]
    clash: u32,
    /// The screen before a match; the match behind it stands still and shows the land.
    menu: Option<Menu>,
    /// Whether the player goes on watching without a tribe.
    watching: bool,
    /// A picture without panels.
    bare: bool,
    /// Whether matches are saved, seconds since the last save, and the tick it was at.
    keeps: bool,
    unsaved: f32,
    saved: Option<u64>,
}

/// Lets the chosen tribe stand there with what only it has, for the screen before a match.
fn show_off(world: &mut dustline_sim::World) {
    let clan = world.clan(US);
    let home = world.bases[0].at;
    if let Some(kind) = clan.own_building()
        && let Some(at) = world.find_place(BaseId(0), kind, home + Vec2::new(9.0, 9.0))
    {
        let build = Command::Build {
            base: BaseId(0),
            kind,
            at,
            yaw: 0.0,
        };
        if world.apply(US, &build).is_ok()
            && let Some(building) = world.buildings.last_mut()
        {
            building.built = 1.0;
            building.health = kind.spec().toughness;
        }
    }
    let ram = |kind: VehicleKind| kind.build().gun.is_some();
    if let Some(own) = clan.own_vehicle().filter(|kind| ram(*kind)) {
        for vehicle in &mut world.vehicles {
            if vehicle.tribe == US && ram(vehicle.kind) {
                vehicle.kind = own;
            }
        }
    }
}

/// Over the home of the player's tribe, for the screen before a match.
fn overlook(play: &Match) -> Camera {
    let mut camera = Camera::new(Vec2::ZERO, Vec2::NEG_Y, play.world.land.size());
    camera.set(play.world.bases[0].at, OVERLOOK.0, 0.0, 0.72);
    camera.tick(100.0, &play.world.land);
    camera
}

fn camera_at(play: &Match) -> Camera {
    let world = &play.world;
    let home = world.bases[0].at;
    let ahead = home - home.normalize_or(Vec2::X) * 30.0;
    Camera::new(home + (ahead - home) * 0.15, ahead, world.land.size())
}

impl Game {
    /// Sets the first match up in `gpu`'s world. Without `sounds` it is a run nobody sees, which
    /// keeps no options and explains nothing.
    pub fn new(gpu: &mut Gpu, mut sounds: Option<Sounds>, start: Start) -> Self {
        let keeps = sounds.is_some() && !start.autoplay;
        let menu = start.setup.is_none().then(before);
        let setup = start.setup.or(menu.as_ref().map(|menu| menu.setup.clone()));
        let mut play = Match::new(&setup.unwrap_or_else(|| Menu::first(crate::new_seed())));
        if menu.is_some() {
            show_off(&mut play.world);
        }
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
            camera: if menu.is_some() {
                overlook(&play)
            } else {
                camera_at(&play)
            },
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
            help_open: keeps && menu.is_none(),
            sounds,
            controls: Controls::new(),
            settings,
            hud: Hud::default(),
            selection: Selection::default(),
            wheels: Vec::new(),
            mode: None,
            turned: 0,
            people_open: false,
            choosing: None,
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
            unseen: 0.0,
            shots: 0,
            #[cfg(not(target_arch = "wasm32"))]
            clash: 0,
            menu,
            watching: false,
            bare: false,
            keeps,
            unsaved: 0.0,
            saved: None,
        }
    }

    pub fn controls(&mut self) -> &mut Controls {
        &mut self.controls
    }

    pub fn set_frame(&mut self, size: Vec2, density: f32) {
        self.size = size;
        self.density = density;
    }

    /// Leaves the panels out from now on, for a picture.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn lay_bare(&mut self) {
        self.bare = true;
    }

    /// Shows everything with the models of `kits`, and plays, from now on.
    ///
    /// # Errors
    ///
    /// If they lack what the game cannot do without.
    pub fn stock(&mut self, gpu: &mut Gpu, kits: Kits) -> Result<(), String> {
        let reduced = gpu.renderer() == "webgl2";
        self.stage
            .stock(&mut gpu.world, &self.play.world, kits, reduced)
    }

    /// A user gesture happened: the browser lets sound start.
    pub fn unlock_sound(&mut self) {
        if let Some(sounds) = &mut self.sounds {
            sounds.unlock();
        }
    }

    /// Shows `play` from now on, as if nothing had been before.
    fn adopt(&mut self, gpu: &mut Gpu, play: Match) {
        self.play = play;
        self.mind = self.autoplay.then(|| Mind::new(Doctrine::STEADY));
        self.motion = Motion::default();
        self.motion.read(&self.play.world);
        self.stage.restart(&mut gpu.world, &self.play.world);
        self.effects.restart();
        self.camera = camera_at(&self.play);
        let home = self.play.world.bases_of(US).next();
        self.base = home.map_or(BaseId(0), |base| base.id);
        self.selection = Selection::default();
        self.wheels.clear();
        self.mode = None;
        self.reports = Reports::default();
        self.refusal = None;
        self.orders.clear();
        self.people_open = false;
        self.choosing = None;
        self.help_open = false;
        self.paused = false;
        self.speed = 1;
        self.owed = 0.0;
        self.watching = false;
        self.unsaved = 0.0;
        self.saved = None;
    }

    /// Lets the land behind the screen before a match be the one that is chosen there.
    fn preview(&mut self, gpu: &mut Gpu) {
        let Some(menu) = &self.menu else { return };
        let world = &self.play.world;
        let known = &world.setup;
        let (chosen, seconds) = (&menu.setup, world.tick);
        if seconds > 0
            || (
                known.seed,
                known.land,
                known.tribes(),
                known.fog,
                known.clan,
            ) != (
                chosen.seed,
                chosen.land,
                chosen.tribes(),
                chosen.fog,
                chosen.clan,
            )
        {
            let mut play = Match::new(chosen);
            show_off(&mut play.world);
            self.adopt(gpu, play);
            self.camera = overlook(&self.play);
        }
    }

    /// Writes the match down, so that it goes on from here another time.
    pub fn save(&mut self) {
        if let Err(why) = self.try_save() {
            crate::log(&format!("the match is not saved: {why}"));
        }
    }

    fn try_save(&mut self) -> Result<(), String> {
        self.unsaved = 0.0;
        let world = &self.play.world;
        if !self.keeps || self.menu.is_some() || world.tick == 0 || self.saved == Some(world.tick) {
            return Ok(());
        }
        if world.is_over() {
            store::clear(Kept::Match);
            self.saved = None;
            return Ok(());
        }
        let text = self.play.save()?;
        store::write(Kept::Match, &text)?;
        self.saved = Some(self.play.world.tick);
        Ok(())
    }

    /// Goes on with the match that was left.
    fn go_on(&mut self, gpu: &mut Gpu) {
        let text = store::read(Kept::Match).unwrap_or_default();
        match Match::load(&text) {
            Ok(play) => {
                self.menu = None;
                self.adopt(gpu, play);
                self.saved = Some(self.play.world.tick);
                // Whoever comes back looks around first.
                self.paused = true;
            }
            Err(why) => {
                if let Some(menu) = &mut self.menu {
                    menu.left = Left::Refused(why.to_string());
                }
            }
        }
    }

    /// Types a character on the screen before a match.
    pub fn typed(&mut self, text: &str) {
        let Some(menu) = &mut self.menu else { return };
        for character in text.chars() {
            match character {
                '\u{8}' | '\u{7f}' => menu.type_digit(None),
                other => {
                    if let Some(digit) = other.to_digit(10) {
                        menu.type_digit(Some(digit));
                    }
                }
            }
        }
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
            Button::Choose(choice) => {
                let open = self.choosing == Some(choice);
                self.choosing = (!open).then_some(choice);
                self.people_open = false;
            }
            Button::Teach(id, to) => {
                self.command(Command::Train {
                    people: vec![id],
                    to,
                });
            }
            Button::Introduce(a, b) => {
                self.command(Command::Introduce { a, b });
                self.choosing = None;
            }
            Button::Children(welcome) => {
                self.command(Command::Children { welcome });
            }
            Button::Train(to) => {
                let people = self.selection.people().collect();
                self.command(Command::Train { people, to });
            }
            Button::SelectTrade(trade) => {
                let world = &self.play.world;
                let people = world
                    .residents(base)
                    .filter(|p| p.profession == trade && p.is_up() && p.is_grown())
                    .filter(|p| p.training.is_none());
                self.selection = Selection {
                    units: people.map(|p| Unit::Person(p.id)).collect(),
                    thing: None,
                };
            }
            Button::NextIdle => self.next_idle(),
            Button::Pick(id) => {
                self.push_pick(id);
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
            Button::Keep(kept) => {
                let people = self.selection.people().collect();
                self.command(Command::Keep { people, kept });
            }
            Button::LetGo => {
                let people = self.selection.people().collect();
                self.command(Command::LetGo { people });
            }
            Button::Burn(base, free) => {
                if free {
                    let world = &self.play.world;
                    let taken = world.residents(base).filter(|p| p.uprooted > 0.0);
                    let people: Vec<_> = taken.filter(|p| p.is_grown()).map(|p| p.id).collect();
                    if !people.is_empty() {
                        self.command(Command::LetGo { people });
                    }
                }
                self.command(Command::Burn { base });
            }
            Button::Plate => {
                let people = self.selection.people().collect();
                self.command(Command::Plate { people });
            }
            Button::Quarter(give) => {
                self.command(Command::Quarter { give });
            }
            Button::Hold => self.guard(),
            Button::FallBack => self.order(Order::Home),
            Button::Release => {
                let units = self.selection.units.clone();
                self.command(Command::Release { units });
            }
            Button::Escort => self.mode = Some(Mode::Escort),
            Button::Haul(site) => self.haul(Source::Site(site)),
            Button::Found => {
                let world = &self.play.world;
                let truck = self
                    .selection
                    .vehicles()
                    .find(|id| world.vehicles[id.index()].kind.hauls());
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
            Button::People => {
                self.people_open = !self.people_open;
                self.choosing = None;
            }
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
                let play = Match::new(&self.play.world.setup);
                self.adopt(gpu, play);
            }
            Button::ToMenu => {
                let kept = self.try_save();
                let mut menu = before();
                if let Err(why) = kept {
                    menu.left = Left::Refused(format!("the match could not be saved: {why}"));
                }
                self.menu = Some(menu);
                self.preview(gpu);
            }
            Button::Watch => self.watching = true,
            Button::Begin => {
                if let Some(menu) = self.menu.take() {
                    let play = Match::new(&menu.setup);
                    self.adopt(gpu, play);
                    self.help_open = self.keeps;
                }
            }
            Button::Continue => self.go_on(gpu),
            Button::Land(_)
            | Button::MoreRivals
            | Button::FewerRivals
            | Button::Skill(..)
            | Button::Lead(_)
            | Button::Against(_)
            | Button::Fog(_)
            | Button::NewSeed => {
                if let Some(menu) = &mut self.menu {
                    match button {
                        Button::Land(land) => menu.choose_land(land),
                        Button::Fog(fog) => menu.setup.fog = fog,
                        Button::MoreRivals => menu.add_rival(),
                        Button::FewerRivals => menu.drop_rival(),
                        Button::Skill(rival, skill) => menu.set_skill(rival.into(), skill),
                        Button::Lead(clan) => menu.lead(clan),
                        Button::Against(rival) => menu.next_clan(rival.into()),
                        _ => {
                            menu.setup.seed = crate::new_seed();
                            menu.fresh = true;
                        }
                    }
                }
            }
            Button::Visit(at) => self.camera.look_at(at),
            Button::Map(at, side) => {
                self.on_map = Some((at, side));
                self.look_on_map();
            }
        }
    }

    fn push_pick(&mut self, id: PersonId) {
        self.selection = Selection {
            units: vec![Unit::Person(id)],
            thing: None,
        };
    }

    fn look_on_map(&mut self) {
        if let (Some((at, side)), Some(pointer)) = (self.on_map, self.pointer) {
            let share = ((pointer - at) / side).clamp(Vec2::ZERO, Vec2::ONE);
            self.camera
                .look_at((share - 0.5) * self.play.world.land.size());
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

    /// Lets every selected truck haul from `from` to the shown base.
    fn haul(&mut self, from: Source) {
        let trucks: Vec<_> = self.selection.vehicles().collect();
        for vehicle in trucks {
            if self.play.world.vehicles[vehicle.index()].kind.hauls() {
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
        } else if self.mode.take().is_some()
            || self.frame.take().is_some()
            || self.choosing.take().is_some()
        {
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
                controls::HOLD => self.guard(),
                controls::FALL_BACK if !self.selection.units.is_empty() => {
                    self.order(Order::Home);
                }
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
        let mut events = self.play.world.take_events();
        events.retain(|event| reports::is_noticed(&self.play.world, event));
        self.motion.read(&self.play.world);
        self.stage.recoil.advance(self.play.world.tick);
        self.shots = self.shots * 9 / 10;
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.clash = self.clash * 9 / 10;
        }
        for event in &events {
            match *event {
                Event::Shot {
                    shooter,
                    from,
                    to,
                    heavy,
                    by,
                    against,
                    ..
                } => {
                    if let Some(unit) = shooter
                        && !self.stage.recoil.accept(unit, from, by == US)
                    {
                        continue;
                    }
                    self.shots += 10;
                    #[cfg(not(target_arch = "wasm32"))]
                    if by != US && against != US {
                        self.clash += 10;
                    }
                    #[cfg(target_arch = "wasm32")]
                    let _ = (by, against);
                    if shooter.is_some() {
                        let from = crate::effects::muzzle(from, to, heavy);
                        self.stage.shot(from, to, heavy);
                    }
                }
                Event::Destroyed(target) => {
                    let world = &self.play.world;
                    let (at, reach) = match target {
                        Target::Building(id) => {
                            let building = &world.buildings[id.index()];
                            (building.at, building.kind.spec().half.x + 1.5)
                        }
                        Target::Vehicle(id) => (world.vehicles[id.index()].spot(), 3.6),
                        Target::Person(_) => continue,
                    };
                    self.stage.char(&mut gpu.world, at, reach);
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
            Unit::Person(id) => {
                let person = &world.people[id.index()];
                person.is_here() && person.tribe == US
            }
            Unit::Vehicle(id) => {
                let vehicle = &world.vehicles[id.index()];
                !vehicle.gone && vehicle.tribe == US
            }
        });
        let stays = match self.selection.thing {
            Some(Thing::Building(id)) => self.knows(&world.buildings[id.index()]),
            Some(Thing::Deposit(id)) => world.view(US).left_of(id) > 0.0,
            Some(Thing::Enemy(unit)) => world.unit_spot(unit).is_some() && self.sees(unit),
            None => true,
        };
        if !stays {
            self.selection.thing = None;
        }
        if let Some(Mode::Found(id)) = self.mode
            && (world.vehicles[id.index()].gone || world.vehicles[id.index()].tribe != US)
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
        self.seconds += seconds;
        if self.menu.is_some() {
            self.controls.take_pressed();
            self.preview(gpu);
            self.camera.orbit(OVERLOOK.1 * seconds, 0.0);
            self.camera.tick(seconds, &self.play.world.land);
            return;
        }
        self.take_input(gpu, seconds);
        self.unsaved += seconds;
        if self.unsaved > SAVES_EVERY {
            self.save();
        }
        let mut ticks = 0;
        if !self.paused && !self.help_open && self.stage.has_kit() {
            self.owed += seconds * f32::from(self.speed);
            self.unseen += seconds * f32::from(self.speed);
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
            _ => world.check_founding(US, at).is_ok(),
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
        let eyes = Eyes(Some(US));
        self.stage
            .recoil
            .sample(share, self.settings.share(Setting::Recoil));
        self.stage.look_from(self.camera.eye().0, eyes);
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
                choosing: self.choosing,
                help_open: self.help_open,
                sort: self.sort,
                scroll: self.scroll,
                mode: mode.as_deref(),
                settings: &self.settings,
                bars: &bars,
                sight: if self.menu.is_some() {
                    [None; 4]
                } else {
                    sight
                },
                frame: self.frame.zip(self.pointer),
                refusal: self.refusal.map(|(why, _)| why),
                menu: self.menu.as_ref(),
                watching: self.watching,
            },
            self.size,
            self.density,
        );
        self.camera.put_aside(self.hud.window(), self.size);
        let (eye, forward) = self.camera.eye();
        if let Some(sounds) = &mut self.sounds {
            sounds.pump(eye, self.camera.right());
        }
        let raised = eye + Vec3::Y * self.stage.recoil.camera(eye);
        let mut scene = scene(raised, forward, self.camera.distance());
        // What flies about goes on in every frame, not only with a tick of the match.
        let unseen = std::mem::take(&mut self.unseen);
        let steps = (unseen / TICK - 0.01).ceil().max(0.0) as u32;
        let steps = (
            steps.min(MOST_PARTICLE_STEPS),
            (unseen / steps.max(1) as f32).min(TICK),
        );
        let items = if self.bare { &[] } else { self.hud.items() };
        gpu.render(&mut scene, items, steps)
    }

    /// Whether shots are being fired now.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn is_fight_on(&self) -> bool {
        self.shots > 60
    }

    /// Whether two enemies are firing at each other now.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn is_clash_on(&self) -> bool {
        self.clash > 24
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
            "choose" => self.choosing = Some(Choice::Trade(dustline_sim::Profession::Medic)),
            "help" => self.help_open = true,
            "menu" => {
                self.menu = Some(Menu::new(self.play.world.setup.clone(), Left::Nothing));
                show_off(&mut self.play.world);
                self.camera = overlook(&self.play);
            }
            "child" | "mother" => {
                let mut folk = self.play.world.folk(US);
                let who = folk.find(|p| match panel {
                    "child" => p.is_helping(),
                    _ => p.carrying.is_some(),
                });
                let who = who.map(|p| p.id);
                drop(folk);
                if let Some(id) = who {
                    self.push_pick(id);
                }
            }
            "scout" => {
                let scout = self.play.world.folk(US).find(|p| p.is_scout());
                if let Some(id) = scout.map(|p| p.id) {
                    self.push_pick(id);
                }
            }
            "soldier" | "truck" | "workshop" | "camp" | "soldiers" | "own" | "neighbour" => {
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
                    "own" => {
                        let own = world.vehicles_of(US).find(|v| v.kind.owner().is_some());
                        let kind = world.clan(US).own_building();
                        (
                            own.map(|v| Unit::Vehicle(v.id)).into_iter().collect(),
                            kind.and_then(building),
                        )
                    }
                    "neighbour" => {
                        let mut camps = world.bases.iter();
                        let camp = camps.find(|b| b.tribe != US && !b.lost);
                        (Vec::new(), camp.map(|b| Thing::Building(b.camp)))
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
                "clan": info.clan.name(),
                "known": world.view(US).clan(id).map(dustline_sim::Clan::name),
                "own": world.buildings.iter().filter(|b| b.tribe == id && b.is_ready() && b.kind.owner().is_some()).count()
                    + world.vehicles_of(id).filter(|v| v.kind.owner().is_some()).count(),
                "people": world.folk(id).count(),
                "soldiers": world.folk(id).filter(|p| p.is_soldier()).count(),
                "women": world.census(id).women,
                "men": world.census(id).men,
                "children": world.census(id).children(),
                "expecting": world.census(id).expecting,
                "born": info.born,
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
            "models": if self.stage.has_kit() { "kit" } else { "none" },
            "seed": world.setup.seed,
            "setup": self.menu.as_ref().map_or(&world.setup, |menu| &menu.setup),
            "menu": self.menu.as_ref().map(|menu| match &menu.left {
                Left::Nothing => "nothing",
                Left::Match(_) => "match",
                Left::Refused(_) => "refused",
            }),
            "fog": world.setup.fog.name(),
            "explored": explored(world),
            "found": world.view(US).camps().count(),
            "scouts": world.folk(US).filter(|p| p.is_scout()).count(),
            "saved": self.saved,
            "ticks": world.tick,
            "hash": format!("{:016x}", world.hash()),
            "us": tribe(US),
            "them": world.tribes[1..].iter().map(|t| tribe(t.id)).collect::<Vec<_>>(),
            "news": self.reports.news().iter().map(|news| &news.text).collect::<Vec<_>>(),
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

/// The share of the land the player's tribe has seen.
fn explored(world: &dustline_sim::World) -> f32 {
    let (_, chart) = world.chart(US);
    let seen = chart.iter().filter(|known| **known != Known::No).count();
    seen as f32 / chart.len().max(1) as f32
}

/// The screen before a match, with what was played last and another land.
fn before() -> Menu {
    let left = Left::read();
    let mut setup = Menu::first(crate::new_seed());
    if let Left::Match(outline) = &left {
        setup = Setup {
            seed: setup.seed,
            ..outline.setup.clone()
        };
    }
    Menu::new(setup, left)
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
                // The engine takes skinned figures for casters without a size and would leave them out
                // (moritzbrantner/render-engine#708).
                min_caster_texels: 0.0,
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
