//! What stands in the wasteland, as render-engine instances: the land, the people, their vehicles
//! and buildings, and the marks on what is selected. It only reads the simulation.

mod ground;
mod models;

use crate::shape::Dice;
use crate::texture::{self, Surface};
use dustline_sim::combat::BLEEDING;
use dustline_sim::land::Scenery;
use dustline_sim::people::{Fate, Place};
use dustline_sim::{
    BuildingKind, Person, Profession, Resource, Task, TribeId, Unit, Vehicle, VehicleKind,
    World as Sim,
};
use models::{Model, Pose};
use render_engine::glam::{Mat4, Quat, Vec2, Vec3, Vec4};
use render_engine::material::{Sampler, StandardMaterial, TextureData};
use render_engine::world::{
    Appearance, Instance, InstanceId, MaterialId, MeshId, ShadowCasting, World,
};
use std::collections::HashMap;
use std::collections::hash_map::Entry;

pub use models::{TRIBES, good_color};

/// Seconds the dead lie where they fell.
const GRAVE: f32 = 30.0;
/// Seconds the trace of a shot can be seen.
const TRACE: f32 = 0.09;

fn plain(color: Vec3, roughness: f32) -> StandardMaterial {
    StandardMaterial {
        base_color: color.extend(1.0),
        perceptual_roughness: roughness,
        reflectance: 0.3,
        ..StandardMaterial::default()
    }
}

struct Palette {
    /// Everything made by hand; vertex colours say of what.
    worn: MaterialId,
    ground: MaterialId,
    /// Lamps, marks and shots.
    glow: MaterialId,
}

impl Palette {
    fn new(world: &mut World) -> Self {
        let mut textured = |surface: &Surface, roughness: f32| {
            let mut add = |texture: &TextureData| {
                world.add_texture(&TextureData {
                    sampler: Sampler {
                        anisotropy_clamp: Some(8),
                        ..Sampler::default()
                    },
                    ..texture.clone()
                })
            };
            StandardMaterial {
                base_color_texture: Some(add(&surface.color)),
                normal_map_texture: Some(add(&surface.normal)),
                ..plain(Vec3::ONE, roughness)
            }
        };
        let worn = textured(&texture::worn(), 0.72);
        let ground = textured(&texture::sand(), 0.98);
        Self {
            worn: world.add_material(&worn),
            ground: world.add_material(&ground),
            glow: world.add_material(&StandardMaterial {
                unlit: true,
                ..plain(Vec3::ONE, 1.0)
            }),
        }
    }
}

fn instance(mesh: MeshId, material: MaterialId, place: Mat4) -> Instance {
    Instance {
        mesh,
        material,
        world_from_local: place,
        skin: None,
        shadow: ShadowCasting::ALL,
        appearance: Appearance::DEFAULT,
        previous_world_from_local: None,
    }
}

/// An instance and what it last was, so that the world hears only of real changes.
struct Drawn {
    id: InstanceId,
    instance: Instance,
}

impl Drawn {
    fn set(&mut self, world: &mut World, instance: Instance) {
        if self.instance != instance {
            self.instance = instance;
            world.set_instance(self.id, instance);
        }
    }
}

/// Which thing an instance shows, for as long as it is there.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Part {
    Person(u32),
    Load(u32),
    Vehicle(u32),
    Gun(u32),
    Cargo(u32),
    Building(u32),
    Scaffold(u32),
    Deposit(u32),
    Ghost,
    Mark(u32),
    Trace(u32),
}

/// The meshes, made when they are first needed.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Shape {
    Person(Profession, u32, Pose),
    Load(Resource),
    Vehicle(VehicleKind, u32),
    Gun,
    Cargo(Resource),
    Building(BuildingKind, u32),
    Scaffold,
    Deposit(Resource),
    Boulder(u32),
}

/// A model's meshes in the world.
#[derive(Clone, Copy)]
struct Meshes {
    body: MeshId,
    glow: Option<MeshId>,
}

/// Where everybody was a tick ago and is now, to be drawn in between.
#[derive(Default)]
pub struct Motion {
    people: Vec<Moved>,
    vehicles: Vec<Moved>,
}

#[derive(Clone, Copy)]
struct Moved {
    before: (Vec3, f32),
    now: (Vec3, f32),
    /// Metres gone in all.
    gone: f32,
}

/// Farther than this in a tick somebody was put somewhere else.
const JUMP: f32 = 2.5;

impl Moved {
    fn at(place: (Vec3, f32)) -> Self {
        Self {
            before: place,
            now: place,
            gone: 0.0,
        }
    }

    fn step(&mut self, place: (Vec3, f32)) {
        self.before = self.now;
        self.now = place;
        let gone = self.before.0.distance(place.0);
        if gone > JUMP {
            self.before = place;
        } else {
            self.gone += gone;
        }
    }

    fn between(&self, share: f32) -> (Vec3, f32) {
        let turn = dustline_sim::land::half_turn(self.now.1 - self.before.1);
        (
            self.before.0.lerp(self.now.0, share),
            self.before.1 + turn * share,
        )
    }
}

fn follow(moved: &mut Vec<Moved>, places: impl Iterator<Item = (Vec3, f32)>) {
    for (i, place) in places.enumerate() {
        if let Some(known) = moved.get_mut(i) {
            known.step(place);
        } else {
            moved.push(Moved::at(place));
        }
    }
}

impl Motion {
    /// Reads the match after a tick.
    pub fn read(&mut self, sim: &Sim) {
        follow(
            &mut self.people,
            sim.people.iter().map(|p| (p.at, p.facing)),
        );
        follow(
            &mut self.vehicles,
            sim.vehicles.iter().map(|v| (v.at, v.heading)),
        );
    }

    /// Where the feet of `unit` are drawn.
    pub fn place(&self, unit: Unit, share: f32) -> Option<Vec3> {
        let moved = match unit {
            Unit::Person(id) => self.people.get(id.index()),
            Unit::Vehicle(id) => self.vehicles.get(id.index()),
        };
        moved.map(|m| m.between(share).0)
    }
}

/// A building about to be placed.
#[derive(Clone, Copy, Debug)]
pub struct Ghost {
    pub kind: BuildingKind,
    pub at: Vec2,
    pub yaw: f32,
    pub fits: bool,
}

/// A ring on the ground.
#[derive(Clone, Copy, Debug)]
pub struct Mark {
    pub at: Vec3,
    pub radius: f32,
    pub color: Vec3,
}

#[derive(Clone, Copy)]
struct Trace {
    from: Vec3,
    to: Vec3,
    heavy: bool,
    left: f32,
}

/// See the module.
pub struct Stage {
    palette: Palette,
    shapes: HashMap<Shape, Meshes>,
    ring: MeshId,
    beam: MeshId,
    land: MeshId,
    /// Bodies and glows of what is drawn now.
    drawn: HashMap<(Part, bool), (Drawn, u64)>,
    /// The scenery of this land, with the meshes that were made for one piece alone.
    fixed: Vec<(InstanceId, Option<Meshes>)>,
    /// Counts the frames, to find what is no longer there.
    frame: u64,
    fell: HashMap<u32, f32>,
    traces: Vec<Trace>,
}

impl Stage {
    pub fn new(world: &mut World, sim: &Sim) -> Self {
        let palette = Palette::new(world);
        let land = world.add_mesh(&ground::mesh(&sim.land));
        world.add_instance(Instance {
            shadow: ShadowCasting::NONE,
            ..instance(land, palette.ground, Mat4::IDENTITY)
        });
        let ring = world.add_mesh(&models::ring());
        let beam = world.add_mesh(&models::beam());
        let mut this = Self {
            palette,
            shapes: HashMap::new(),
            ring,
            beam,
            land,
            drawn: HashMap::new(),
            fixed: Vec::new(),
            frame: 0,
            fell: HashMap::new(),
            traces: Vec::new(),
        };
        this.furnish(world, sim);
        this
    }

    /// Shows another match from now on.
    pub fn restart(&mut self, world: &mut World, sim: &Sim) {
        for (_, (drawn, _)) in self.drawn.drain() {
            world.remove_instance(drawn.id);
        }
        for (id, own) in self.fixed.drain(..) {
            world.remove_instance(id);
            if let Some(meshes) = own {
                world.remove_mesh(meshes.body);
            }
        }
        self.fell.clear();
        self.traces.clear();
        world.set_mesh(self.land, &ground::mesh(&sim.land));
        self.furnish(world, sim);
    }

    fn furnish(&mut self, world: &mut World, sim: &Sim) {
        for (i, obstacle) in sim.land.obstacles.iter().enumerate() {
            let seed = i as u32;
            let mut dice = Dice::new(seed);
            let turned = Quat::from_rotation_y(-obstacle.yaw);
            let foot = sim.land.above(obstacle.at, 0.0);
            let mut own = None;
            let (meshes, place) = match obstacle.kind {
                Scenery::Boulder => {
                    let middle = foot + Vec3::Y * obstacle.half.y * 0.8;
                    let meshes = self.shape(world, Shape::Boulder(seed % 5));
                    let size = obstacle.half * Vec3::new(1.12, 1.3, 1.12);
                    let place = Mat4::from_scale_rotation_translation(size, turned, middle);
                    (meshes, place)
                }
                kind => {
                    let model = models::scenery(kind, obstacle.half, seed);
                    let place = Mat4::from_rotation_translation(turned, foot);
                    let meshes = add(world, &model);
                    own = Some(meshes);
                    (meshes, place)
                }
            };
            let mut stone = instance(meshes.body, self.palette.worn, place);
            stone.appearance.tint = Vec3::splat(dice.between(0.75, 1.2));
            self.fixed.push((world.add_instance(stone), own));
        }
    }

    fn shape(&mut self, world: &mut World, shape: Shape) -> Meshes {
        *self
            .shapes
            .entry(shape)
            .or_insert_with(|| add(world, &model_of(shape)))
    }

    /// Shows `mesh` as `part` in this frame.
    fn put(&mut self, world: &mut World, part: (Part, bool), instance: Instance) {
        match self.drawn.entry(part) {
            Entry::Occupied(mut known) => {
                let (drawn, seen) = known.get_mut();
                drawn.set(world, instance);
                *seen = self.frame;
            }
            Entry::Vacant(free) => {
                let id = world.add_instance(instance);
                free.insert((Drawn { id, instance }, self.frame));
            }
        }
    }

    fn put_model(&mut self, world: &mut World, part: Part, shape: Shape, place: Mat4, look: Look) {
        let meshes = self.shape(world, shape);
        let appearance = Appearance {
            tint: look.tint,
            fade: look.fade,
        };
        let body = Instance {
            appearance,
            ..instance(meshes.body, self.palette.worn, place)
        };
        self.put(world, (part, false), body);
        if let Some(glow) = meshes.glow
            && look.lit
        {
            let glow = Instance {
                shadow: ShadowCasting::NONE,
                ..instance(glow, self.palette.glow, place)
            };
            self.put(world, (part, true), glow);
        }
    }

    pub fn shot(&mut self, from: Vec3, to: Vec3, heavy: bool) {
        if self.traces.len() < 80 {
            self.traces.push(Trace {
                from,
                to,
                heavy,
                left: TRACE,
            });
        }
    }

    /// Brings the instances to where the match is, `share` of a tick after the last but one.
    pub fn show(
        &mut self,
        world: &mut World,
        sim: &Sim,
        motion: &Motion,
        share: f32,
        marks: &[Mark],
        ghost: Option<Ghost>,
    ) {
        self.frame += 1;
        for person in &sim.people {
            self.show_person(world, sim, motion, share, person);
        }
        for vehicle in sim.vehicles.iter().filter(|v| !v.gone) {
            self.show_vehicle(world, sim, motion, share, vehicle);
        }
        self.show_buildings(world, sim);
        for deposit in sim.deposits.iter().filter(|d| d.amount > 0.0) {
            let size = (deposit.amount / 170.0).sqrt().clamp(0.35, 1.15);
            let place = Mat4::from_scale_rotation_translation(
                Vec3::splat(size),
                Quat::from_rotation_y(deposit.id.0 as f32 * 1.7),
                sim.land.above(deposit.at, 0.0),
            );
            let part = Part::Deposit(deposit.id.0);
            self.put_model(
                world,
                part,
                Shape::Deposit(deposit.good),
                place,
                Look::WHOLE,
            );
        }
        if let Some(ghost) = ghost {
            let place = Mat4::from_rotation_translation(
                Quat::from_rotation_y(-ghost.yaw),
                sim.land.above(ghost.at, 0.1),
            );
            let tint = if ghost.fits {
                Vec3::new(0.6, 2.2, 1.0)
            } else {
                Vec3::new(3.0, 0.4, 0.3)
            };
            let look = Look {
                tint,
                fade: 0.6,
                lit: false,
            };
            self.put_model(
                world,
                Part::Ghost,
                Shape::Building(ghost.kind, 0),
                place,
                look,
            );
        }
        for (i, mark) in marks.iter().enumerate() {
            let slope = sim
                .land
                .gradient(Vec2::new(mark.at.x, mark.at.z), mark.radius);
            let lie = Quat::from_rotation_arc(Vec3::Y, normal(slope));
            let size = Vec3::new(mark.radius, 1.0, mark.radius);
            let place = Mat4::from_scale_rotation_translation(size, lie, mark.at + Vec3::Y * 0.16);
            self.glowing(world, Part::Mark(i as u32), self.ring, place, mark.color);
        }
        self.show_traces(world);
        let frame = self.frame;
        self.drawn.retain(|_, (drawn, seen)| {
            let stays = *seen == frame;
            if !stays {
                world.remove_instance(drawn.id);
            }
            stays
        });
    }

    fn glowing(&mut self, world: &mut World, part: Part, mesh: MeshId, place: Mat4, color: Vec3) {
        let glow = Instance {
            shadow: ShadowCasting::NONE,
            appearance: Appearance {
                tint: color,
                ..Appearance::DEFAULT
            },
            ..instance(mesh, self.palette.glow, place)
        };
        self.put(world, (part, true), glow);
    }

    fn show_person(
        &mut self,
        world: &mut World,
        sim: &Sim,
        motion: &Motion,
        share: f32,
        person: &Person,
    ) {
        let id = person.id.0;
        let now = sim.seconds();
        match person.fate {
            Fate::Here if person.place == Place::Outside => {}
            Fate::Dead(_) if now - *self.fell.entry(id).or_insert(now) < GRAVE => {}
            _ => return,
        }
        let Some(moved) = motion.people.get(person.id.index()) else {
            return;
        };
        let (feet, facing) = moved.between(share);
        let place = Mat4::from_rotation_translation(Quat::from_rotation_y(-facing), feet);
        let shape = Shape::Person(
            person.profession,
            person.tribe.0,
            pose(sim, person, moved.gone),
        );
        // Everybody a little different; who bleeds is redder.
        let mut dice = Dice::new(id);
        let shade = dice.between(0.85, 1.15);
        let bleeds = person.down.map_or(0.0, |left| 0.5 + 0.5 * left / BLEEDING);
        let look = Look {
            tint: Vec3::new(shade * (1.0 + bleeds * 0.5), shade, shade),
            lit: person.is_up(),
            ..Look::WHOLE
        };
        self.put_model(world, Part::Person(id), shape, place, look);
        if let Some((good, amount)) = person.load
            && amount > 0.5
            && person.is_up()
        {
            let back = place * Mat4::from_translation(Vec3::new(-0.62, 1.42, 0.0));
            self.put_model(world, Part::Load(id), Shape::Load(good), back, Look::WHOLE);
        }
    }

    fn show_vehicle(
        &mut self,
        world: &mut World,
        sim: &Sim,
        motion: &Motion,
        share: f32,
        vehicle: &Vehicle,
    ) {
        let id = vehicle.id.0;
        let Some(moved) = motion.vehicles.get(vehicle.id.index()) else {
            return;
        };
        let (wheels, turned) = moved.between(share);
        let up = normal(sim.land.gradient(Vec2::new(wheels.x, wheels.z), 1.6));
        let stand = Quat::from_rotation_arc(Vec3::Y, up);
        let place = Mat4::from_rotation_translation(stand * Quat::from_rotation_y(-turned), wheels);
        let worn = vehicle.health / vehicle.kind.build().toughness;
        let look = Look {
            tint: Vec3::splat(0.45 + 0.55 * worn),
            lit: vehicle.driver.is_some(),
            ..Look::WHOLE
        };
        let shape = Shape::Vehicle(vehicle.kind, vehicle.tribe.0);
        self.put_model(world, Part::Vehicle(id), shape, place, look);
        if vehicle.kind == VehicleKind::Buggy {
            let aim = vehicle.aim.and_then(|aim| sim.target_spot(aim));
            let to = aim.map_or(turned, |aim| {
                dustline_sim::land::bearing(aim - vehicle.spot())
            });
            let gun = Mat4::from_rotation_translation(stand * Quat::from_rotation_y(-to), wheels);
            self.put_model(world, Part::Gun(id), Shape::Gun, gun, look);
        }
        if let Some(good) = vehicle.main_cargo()
            && vehicle.kind == VehicleKind::Truck
        {
            let full = vehicle.cargo.total() / vehicle.kind.build().cargo;
            // The bed's floor stays where it is while the load grows.
            let size = Vec3::new(1.0, 0.3 + 0.7 * full, 1.0);
            let lift = Vec3::Y * 1.05 * (1.0 - size.y);
            let place = place * Mat4::from_scale_rotation_translation(size, Quat::IDENTITY, lift);
            self.put_model(
                world,
                Part::Cargo(id),
                Shape::Cargo(good),
                place,
                Look::WHOLE,
            );
        }
    }

    fn show_buildings(&mut self, world: &mut World, sim: &Sim) {
        for building in sim.buildings.iter().filter(|b| !b.gone) {
            let id = building.id.0;
            let turned = Quat::from_rotation_y(-building.yaw);
            let foot = sim.land.above(building.at, 0.0);
            let spec = building.kind.spec();
            let rise = if building.built < 1.0 {
                0.12 + 0.88 * building.built
            } else {
                1.0
            };
            let size = Vec3::new(1.0, rise, 1.0);
            let place = Mat4::from_scale_rotation_translation(size, turned, foot);
            let whole = (building.health / spec.toughness).clamp(0.0, 1.0);
            let look = Look {
                tint: Vec3::splat(if building.built < 1.0 {
                    0.85
                } else {
                    0.35 + 0.65 * whole
                }),
                lit: building.is_ready(),
                ..Look::WHOLE
            };
            let shape = Shape::Building(building.kind, building.tribe.0);
            self.put_model(world, Part::Building(id), shape, place, look);
            if building.built < 1.0 {
                let around = spec.half * Vec3::new(1.0, 2.0, 1.0) + Vec3::new(0.5, 0.4, 0.5);
                let place = Mat4::from_scale_rotation_translation(around, turned, foot);
                let part = Part::Scaffold(id);
                self.put_model(world, part, Shape::Scaffold, place, Look::WHOLE);
            }
        }
    }

    /// Lets shots fly on.
    pub fn pass(&mut self, seconds: f32) {
        self.traces.retain_mut(|trace| {
            trace.left -= seconds;
            trace.left > 0.0
        });
    }

    fn show_traces(&mut self, world: &mut World) {
        for (i, trace) in self.traces.clone().into_iter().enumerate() {
            let way = trace.to - trace.from;
            let along = way.normalize_or(Vec3::X);
            // A streak that flies from the muzzle to where it hits.
            let flown = 1.0 - trace.left / TRACE;
            let from = trace.from + way * (flown * 0.7);
            let long = way.length() * 0.3;
            let thick = if trace.heavy { 0.10 } else { 0.06 };
            let place = Mat4::from_scale_rotation_translation(
                Vec3::new(long, thick, thick),
                Quat::from_rotation_arc(Vec3::X, along),
                from,
            );
            let color = Vec3::new(3.0, 1.7, 0.5);
            self.glowing(world, Part::Trace(i as u32), self.beam, place, color);
        }
    }
}

/// How a model is coloured, faded and whether its lamps burn.
#[derive(Clone, Copy)]
struct Look {
    tint: Vec3,
    fade: f32,
    lit: bool,
}

impl Look {
    const WHOLE: Self = Self {
        tint: Vec3::ONE,
        fade: 1.0,
        lit: true,
    };
}

/// The ground's normal from its gradient.
fn normal(slope: Vec2) -> Vec3 {
    Vec3::new(-slope.x, 1.0, -slope.y).normalize()
}

fn add(world: &mut World, model: &Model) -> Meshes {
    Meshes {
        body: world.add_mesh(&model.body),
        glow: model.glow.as_ref().map(|glow| world.add_mesh(glow)),
    }
}

fn tribe_color(tribe: u32) -> Vec3 {
    TRIBES[tribe as usize % TRIBES.len()]
}

fn model_of(shape: Shape) -> Model {
    match shape {
        Shape::Person(trade, tribe, pose) => models::person(trade, tribe_color(tribe), pose),
        Shape::Load(good) => models::load(good),
        Shape::Vehicle(kind, tribe) => models::vehicle(kind, tribe_color(tribe)),
        Shape::Gun => models::gun(),
        Shape::Cargo(good) => models::cargo(good),
        Shape::Building(kind, tribe) => models::building(kind, tribe_color(tribe)),
        Shape::Scaffold => models::scaffold(),
        Shape::Deposit(good) => models::deposit(good),
        Shape::Boulder(seed) => models::scenery(Scenery::Boulder, Vec3::ONE, seed),
    }
}

/// What a body does, from its task and its way.
fn pose(sim: &Sim, person: &Person, gone: f32) -> Pose {
    if !person.is_up() {
        return Pose::Lie;
    }
    if person.velocity.length_squared() > 0.09 {
        let stride = (gone / models::STRIDE).fract();
        return Pose::Walk((stride * f32::from(models::STEPS)) as u8 % models::STEPS);
    }
    let works = match person.task {
        Task::Gather { done, .. } => done > 0.0,
        Task::Build { .. } | Task::Learn { .. } | Task::Treat { .. } => true,
        Task::Work { building, .. } => {
            let kind = sim.buildings[building.index()].kind;
            !matches!(kind, BuildingKind::Barracks | BuildingKind::GuardPost)
        }
        _ => false,
    };
    if person.aim.is_some() {
        Pose::Aim
    } else if works {
        let beat = sim.tick / 9 + u64::from(person.id.0);
        Pose::Work(beat.is_multiple_of(2))
    } else {
        Pose::Stand
    }
}

/// A tribe's colour on the panels.
pub fn banner(tribe: TribeId) -> Vec4 {
    (tribe_color(tribe.0) * 1.7).min(Vec3::ONE).extend(1.0)
}
