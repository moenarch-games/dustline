//! What stands in the wasteland, as render-engine instances: the land, the people, their vehicles
//! and buildings, and the marks on what is selected. It only reads the simulation.

mod ground;
mod haze;
mod kit;
mod library;
mod models;
mod recoil;

use crate::shape::Dice;
use crate::texture::{self, Surface};
use dustline_sim::combat::BLEEDING;
use dustline_sim::land::Scenery;
use dustline_sim::people::{Fate, Place};
use dustline_sim::{
    Attribute, BuildingKind, Clan, Known, Person, Profession, Resource, Target, Task, TribeId,
    Unit, Vehicle, World as Sim,
};
use library::{BLOWS, FALLS, Figure, Left, Library, Meshes, Paint, Pose, STEPS, Shape};
use render_engine::glam::{Mat4, Quat, Vec2, Vec3, Vec4};
use render_engine::material::{Sampler, StandardMaterial, TextureData};
use render_engine::world::{
    Appearance, Instance, InstanceId, MaterialId, MeshId, ShadowCasting, World,
};
use std::collections::HashMap;
use std::collections::hash_map::Entry;

pub use kit::Kit;
#[cfg(target_arch = "wasm32")]
pub use kit::untar;
pub use models::{clan_color, good_color};

/// Seconds the dead lie where they fell.
const GRAVE: f32 = 30.0;
/// Seconds the trace of a shot can be seen.
const TRACE: f32 = 0.09;
/// How high above the feet the seat of somebody sitting is.
const SITTING: f32 = 0.52;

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
    Garb(u32),
    Load(u32),
    Vehicle(u32),
    Wheel(u32, u8),
    Gun(u32),
    Cargo(u32),
    Building(u32),
    Dressing(u32),
    Heap(u32),
    Banner(u32),
    Scaffold(u32),
    Deposit(u32),
    Wreck(u32),
    Ruin(u32),
    Scenery(u32),
    Litter(u32),
    Ghost,
    Mark(u32),
    Trace(u32),
}

/// A part's instances: its body, what has the tribe's colour, and its lamps.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Coat {
    Body,
    Tribe,
    Glow,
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

/// Something that lies on the land and is only looked at.
struct Litter {
    shape: Shape,
    place: Mat4,
    size: f32,
    shade: f32,
}

/// See the module.
pub struct Stage {
    palette: Palette,
    library: Library,
    ring: MeshId,
    beam: MeshId,
    land: MeshId,
    haze: haze::Haze,
    drawn: HashMap<(Part, Coat), (Drawn, u64)>,
    litter: Vec<Litter>,
    /// Where it is looked at from.
    eye: Vec3,
    eyes: Eyes,
    /// Counts the frames, to find what is no longer there.
    frame: u64,
    fell: HashMap<u32, f32>,
    traces: Vec<Trace>,
    pub recoil: recoil::Recoil,
}

impl Stage {
    pub fn new(world: &mut World, sim: &Sim) -> Self {
        let palette = Palette::new(world);
        let land = world.add_mesh(&ground::mesh(&sim.land));
        world.add_instance(Instance {
            shadow: ShadowCasting::NONE,
            ..instance(land, palette.ground, Mat4::IDENTITY)
        });
        let haze = haze::Haze::new(world, &sim.land);
        let ring = world.add_mesh(&models::ring());
        let beam = world.add_mesh(&models::beam());
        let mut this = Self {
            library: Library::new(Paint {
                lit: palette.worn,
                glow: palette.glow,
            }),
            palette,
            ring,
            beam,
            land,
            haze,
            drawn: HashMap::new(),
            litter: Vec::new(),
            eye: Vec3::ZERO,
            eyes: Eyes(None),
            frame: 0,
            fell: HashMap::new(),
            traces: Vec::new(),
            recoil: recoil::Recoil::default(),
        };
        this.furnish(world, sim);
        this
    }

    /// Takes every model from the wasteland kit from now on.
    pub fn stock(&mut self, world: &mut World, sim: &Sim, kit: Kit) {
        self.strike(world);
        self.library.stock(world, kit);
        self.furnish(world, sim);
    }

    /// Shows another match from now on.
    pub fn restart(&mut self, world: &mut World, sim: &Sim) {
        self.strike(world);
        self.fell.clear();
        self.traces.clear();
        self.recoil = recoil::Recoil::default();
        world.set_mesh(self.land, &ground::mesh(&sim.land));
        self.haze.restart(world, &sim.land);
        self.furnish(world, sim);
    }

    /// Takes everything down but the land.
    fn strike(&mut self, world: &mut World) {
        for (_, (drawn, _)) in self.drawn.drain() {
            world.remove_instance(drawn.id);
        }
    }

    fn furnish(&mut self, world: &mut World, sim: &Sim) {
        let obstacles = sim.land.obstacles.iter();
        let halves = obstacles.map(|obstacle| (obstacle.kind, obstacle.half));
        self.library.furnish(world, halves.collect());
        self.litter.clear();
        if self.library.is_whole() {
            self.scatter(sim);
        }
    }

    /// Bushes, and what is left of a road between two far corners.
    fn scatter(&mut self, sim: &Sim) {
        let land = &sim.land;
        let mut dice = Dice::new(
            land.obstacles
                .iter()
                .fold(sim.sites.len() as u32, |seed, o| {
                    seed.wrapping_mul(31).wrapping_add(o.at.x.to_bits())
                }),
        );
        let half = land.size() / 2.0 - 6.0;
        let free = |at: Vec2, room: f32| {
            let clear = |other: Vec2, far: f32| other.distance(at) > far + room;
            sim.sites.iter().all(|site| clear(site.at, 8.0))
                && land.obstacles.iter().all(|o| clear(o.at, o.half.x))
                && sim.bases.iter().all(|base| clear(base.at, 14.0))
        };
        let mut lay = |shape, at: Vec2, yaw: f32, size: f32, shade: f32| {
            let lie = Quat::from_rotation_arc(Vec3::Y, normal(land.gradient(at, 2.0)));
            self.litter.push(Litter {
                shape,
                place: Mat4::from_scale_rotation_translation(
                    Vec3::splat(size),
                    lie * Quat::from_rotation_y(yaw),
                    land.above(at, 0.0),
                ),
                size,
                shade,
            });
        };
        for i in 0..(land.size() * land.size() / 1500.0) as u32 {
            // Bushes stand together, where the ground holds some water.
            let middle = Vec2::new(dice.between(-half, half), dice.between(-half, half));
            for _ in 0..1 + (dice.next() * 3.4) as u32 {
                let off = Vec2::new(dice.between(-4.0, 4.0), dice.between(-4.0, 4.0));
                let at = (middle + off).clamp(Vec2::splat(-half), Vec2::splat(half));
                let (yaw, size) = (
                    dice.between(0.0, std::f32::consts::TAU),
                    dice.between(0.6, 1.5),
                );
                let shade = dice.between(0.8, 1.15);
                if free(at, 0.5) {
                    lay(Shape::Scrub(i), at, yaw, size, shade);
                }
            }
        }
        // It ran once from edge to edge, in a wide bend, and sand has covered half of it.
        let slant = dice.between(-0.5, 0.5);
        let bend = dice.between(-0.3, 0.3) * half;
        let along = |t: f32| Vec2::new(t * half, slant * t * half + bend * (1.0 - t * t));
        let mut t = -1.0;
        let mut bare = 0;
        while t < 1.0 {
            let (at, next) = (along(t), along(t + 0.01));
            let way = next - at;
            if bare == 0 {
                // Stretches of it, with sand between them.
                bare = if dice.next() < 0.65 {
                    2 + (dice.next() * 6.0) as i32
                } else {
                    -2
                };
            }
            let shows = bare > 0;
            bare -= bare.signum();
            let level = land.gradient(at, 3.0).length() < 0.3;
            if shows && level && at.y.abs() < half && free(at, 3.0) {
                let shade = dice.between(0.85, 1.1);
                lay(Shape::Road, at, -way.y.atan2(way.x), 1.0, shade);
            }
            t += 0.01 * 6.7 / way.length().max(0.01);
        }
    }

    fn show_land(&mut self, world: &mut World, sim: &Sim, eyes: Eyes) {
        for (i, obstacle) in sim.land.obstacles.iter().enumerate() {
            let seed = i as u32;
            let turned = Quat::from_rotation_y(-obstacle.yaw);
            let foot = sim.land.above(obstacle.at, 0.0);
            let half = obstacle.half;
            let (shape, size, middle) = match obstacle.kind {
                Scenery::Boulder => (
                    Shape::Boulder(seed % 5),
                    half * Vec3::new(1.12, 1.3, 1.12),
                    foot + Vec3::Y * half.y * 0.8,
                ),
                kind => {
                    let (shape, of) = if kind == Scenery::Ruin {
                        (Shape::Wall(seed), Vec3::new(3.0, 1.5, 0.35))
                    } else {
                        (Shape::Hulk(seed), Vec3::new(3.4, 1.3, 1.5))
                    };
                    // One made in code has its size already.
                    let whole = self.library.is_whole();
                    (shape, if whole { half / of } else { Vec3::ONE }, foot)
                }
            };
            let place = Mat4::from_scale_rotation_translation(size, turned, middle);
            let Some(clear) = eyes.clear(sim, obstacle.at) else {
                continue;
            };
            let look = Look {
                tint: Vec3::splat(Dice::new(seed).between(0.75, 1.2) * clear),
                size: size.max_element(),
                ..Look::WHOLE
            };
            self.put_model(world, Part::Scenery(seed), shape, place, look);
        }
        let litter = std::mem::take(&mut self.litter);
        for (i, litter) in litter.iter().enumerate() {
            let foot = litter.place.w_axis;
            let Some(clear) = eyes.clear(sim, Vec2::new(foot.x, foot.z)) else {
                continue;
            };
            let look = Look {
                tint: Vec3::splat(litter.shade * clear),
                size: litter.size,
                casts: litter.shape != Shape::Road,
                ..Look::WHOLE
            };
            let part = Part::Litter(i as u32);
            self.put_model(world, part, litter.shape, litter.place, look);
        }
        self.litter = litter;
    }

    /// Shows `mesh` as `part` in this frame.
    fn put(&mut self, world: &mut World, part: (Part, Coat), instance: Instance) {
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
        let distance = place.w_axis.truncate().distance(self.eye);
        let meshes = self.library.meshes(world, shape, distance, look.size);
        let paint = self.library.paint_of(&meshes);
        let Meshes {
            body, tribe, glow, ..
        } = meshes;
        let shadow = if look.casts {
            ShadowCasting::ALL
        } else {
            ShadowCasting::NONE
        };
        let mut lit = |mesh: MeshId, coat: Coat, tint: Vec3| {
            let appearance = Appearance {
                tint,
                fade: look.fade,
            };
            let shown = Instance {
                appearance,
                shadow,
                ..instance(mesh, paint.lit, place)
            };
            self.put(world, (part, coat), shown);
        };
        if let Some(mesh) = body {
            lit(mesh, Coat::Body, look.tint);
        }
        if let Some(mesh) = tribe {
            // The low sun takes the blue out of everything, and a person shows little of the colour.
            let strong = if matches!(shape, Shape::Person(..) | Shape::Garb(..)) {
                2.4
            } else {
                1.7
            };
            lit(mesh, Coat::Tribe, look.tint * look.tribe * strong);
        }
        if let Some(mesh) = glow
            && look.lit
        {
            let shown = Instance {
                shadow: ShadowCasting::NONE,
                ..instance(mesh, paint.glow, place)
            };
            self.put(world, (part, Coat::Glow), shown);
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

    /// Whether the kit's models are shown.
    pub fn has_kit(&self) -> bool {
        self.library.is_whole()
    }

    /// Where the camera is, for what is far from it is drawn with fewer triangles, and through whose
    /// eyes it looks.
    pub fn look_from(&mut self, eye: Vec3, eyes: Eyes) {
        self.eye = eye;
        self.eyes = eyes;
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
        let eyes = self.eyes;
        self.frame += 1;
        self.haze.show(world, sim, eyes);
        self.show_land(world, sim, eyes);
        for person in &sim.people {
            let shown = if person.is_here() {
                eyes.see(sim, Target::Person(person.id))
            } else {
                eyes.clear(sim, person.spot()) == Some(1.0)
            };
            if shown {
                self.show_person(world, sim, motion, share, person);
            }
        }
        for vehicle in sim.vehicles.iter().filter(|v| !v.gone) {
            if eyes.see(sim, Target::Vehicle(vehicle.id)) {
                self.show_vehicle(world, sim, motion, share, vehicle);
            }
        }
        self.show_buildings(world, sim, eyes);
        self.show_deposits(world, sim, eyes);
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
                ..Look::WHOLE
            };
            self.put_model(world, Part::Ghost, Shape::Building(ghost.kind), place, look);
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
        self.put(world, (part, Coat::Glow), glow);
    }

    /// What lies at the sites, and wrecks for as long as there is something to salvage from them.
    fn show_deposits(&mut self, world: &mut World, sim: &Sim, eyes: Eyes) {
        for deposit in &sim.deposits {
            let amount = eyes.left(sim, deposit);
            let Some(clear) = eyes.clear(sim, deposit.at).filter(|_| amount > 0.0) else {
                continue;
            };
            let whole = self.library.is_whole();
            let id = deposit.id.0;
            let foot = sim.land.above(deposit.at, 0.0);
            let wreck = sim.vehicles.iter().find(|vehicle| {
                whole
                    && vehicle.gone
                    && deposit.site.is_none()
                    && vehicle.spot().distance(deposit.at) < 0.5
            });
            if let Some(vehicle) = wreck {
                let up = normal(sim.land.gradient(deposit.at, 1.6));
                let turned =
                    Quat::from_rotation_arc(Vec3::Y, up) * Quat::from_rotation_y(-vehicle.heading);
                let place = Mat4::from_rotation_translation(turned, foot);
                let look = Look {
                    tint: Vec3::splat(clear),
                    ..Look::of(sim.clan(vehicle.tribe))
                };
                self.put_model(
                    world,
                    Part::Wreck(id),
                    Shape::Wreck(vehicle.kind),
                    place,
                    look,
                );
                continue;
            }
            let share = amount / deposit.full.max(1.0);
            let (left, size) = if whole {
                let left = Left::of(share);
                (left, (deposit.full / 170.0).sqrt().clamp(0.5, 1.15))
            } else {
                let size = (amount / 170.0).sqrt().clamp(0.35, 1.15);
                (Left::Full, size)
            };
            let turned = Quat::from_rotation_y(id as f32 * 1.7);
            let place = Mat4::from_scale_rotation_translation(Vec3::splat(size), turned, foot);
            let look = Look {
                size,
                tint: Vec3::splat(clear),
                ..Look::WHOLE
            };
            let shape = Shape::Deposit(deposit.good, left);
            self.put_model(world, Part::Deposit(id), shape, place, look);
        }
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
        let fallen = match person.fate {
            Fate::Here => None,
            Fate::Dead(_) => Some(now - *self.fell.entry(id).or_insert(now)),
            _ => return,
        };
        // Nobody is shown the death of a child.
        if fallen.is_some_and(|since| since > GRAVE || !person.is_grown()) {
            return;
        }
        // Everybody a little different; who bleeds is redder.
        let mut dice = Dice::new(id);
        let shade = dice.between(0.85, 1.15);
        let down = person.down.filter(|_| person.is_grown());
        let bleeds = down.map_or(0.0, |left| 0.5 + 0.5 * left / BLEEDING);
        let look = Look {
            tint: Vec3::new(1.0 + bleeds * 0.5, 1.0, 1.0) * shade * garb(person),
            lit: person.is_up(),
            ..Look::of(sim.clan(person.tribe))
        };
        let seat = match person.place {
            Place::Outside => None,
            Place::Inside(_) => return,
            Place::Aboard(vehicle) => {
                let vehicle = &sim.vehicles[vehicle.index()];
                match self.seat(sim, motion, share, vehicle, person) {
                    Some(seat) => Some(seat),
                    None => return,
                }
            }
        };
        let Some(moved) = motion.people.get(person.id.index()) else {
            return;
        };
        let (mut feet, facing) = moved.between(share);
        if let (Some(_), Task::Work { building, spot }) = (sim.post_of(person), person.task) {
            // Up on the post, side by side if it holds two.
            let post = &sim.buildings[building.index()];
            let across = match post.kind.spec().places {
                1 => 0.0,
                _ => 0.41 - 0.82 * spot as f32,
            };
            let on = Vec2::from_angle(post.yaw).rotate(Vec2::new(0.45, across));
            feet = sim.land.above(post.at, post.kind.deck()) + Vec3::new(on.x, 0.0, on.y);
        }
        let size = if seat.is_some() {
            1.0
        } else {
            // Nobody is exactly as tall as the next.
            self.library.person_size(person) * (0.9 + 0.1 * person.attributes[Attribute::Strength])
        };
        let place = seat.unwrap_or_else(|| {
            let turned = Quat::from_rotation_y(-facing);
            Mat4::from_scale_rotation_translation(Vec3::splat(size), turned, feet)
        });
        let pose = match (seat, fallen) {
            (Some(_), _) => Pose::Sit,
            (_, Some(since)) => {
                let moment = since * f32::from(FALLS - 1);
                Pose::Fall((moment as u8).min(FALLS - 1))
            }
            _ => pose(sim, person, moved.gone / self.library.stride(person, size)),
        };
        let kick = self.recoil.displacement(Unit::Person(person.id));
        let (place, pose) = if kick > 0. && pose == Pose::Aim {
            // The kit has a combined rifle and upper body. Keep the feet fixed.
            let mut lean = Mat4::IDENTITY;
            lean.y_axis.x = -kick;
            (
                place * lean,
                if kick > 0.01 && person.is_soldier() {
                    Pose::Fire
                } else {
                    pose
                },
            )
        } else {
            (place, pose)
        };
        let figure = Figure::of(person);
        let look = Look { size, ..look };
        let shape = Shape::Person(figure, pose);
        self.put_model(world, Part::Person(id), shape, place, look);
        if person.is_grown() {
            let garb = Shape::Garb(sim.clan(person.tribe), figure, pose);
            self.put_model(world, Part::Garb(id), garb, place, look);
        }
        if let Some((good, amount)) = person.load
            && amount > 0.5
            && person.is_up()
        {
            let back = place * self.library.back();
            self.put_model(world, Part::Load(id), Shape::Pack(good), back, Look::WHOLE);
        }
    }

    /// Where somebody aboard sits, if that can be seen.
    fn seat(
        &self,
        sim: &Sim,
        motion: &Motion,
        share: f32,
        vehicle: &Vehicle,
        person: &Person,
    ) -> Option<Mat4> {
        let aboard = vehicle.driver.iter().chain(&vehicle.riders);
        let which = aboard.copied().position(|id| id == person.id)?;
        let seat = *self.library.seats(vehicle.kind).get(which)?;
        let (stand, wheels, turned) = stance(sim, motion, share, vehicle)?;
        let place = Mat4::from_rotation_translation(stand * Quat::from_rotation_y(-turned), wheels);
        // The clip sits as on a chair of half a metre.
        Some(place * Mat4::from_translation(seat - Vec3::Y * SITTING))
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
        let Some((stand, wheels, turned)) = stance(sim, motion, share, vehicle) else {
            return;
        };
        let place = Mat4::from_rotation_translation(stand * Quat::from_rotation_y(-turned), wheels);
        let worn = vehicle.health / vehicle.kind.build().toughness;
        let look = Look {
            tint: Vec3::splat(0.45 + 0.55 * worn),
            lit: vehicle.driver.is_some(),
            ..Look::of(sim.clan(vehicle.tribe))
        };
        let shape = Shape::Vehicle(vehicle.kind);
        self.put_model(world, Part::Vehicle(id), shape, place, look);
        let gone = motion.vehicles[vehicle.id.index()].gone;
        let middles = self.library.wheels(vehicle.kind);
        for (i, middle) in middles.into_iter().enumerate() {
            let i = i as u8;
            let roll = Quat::from_rotation_z(-(gone / middle.y.max(0.1)) % std::f32::consts::TAU);
            let wheel = place * Mat4::from_rotation_translation(roll, middle);
            let shape = Shape::Wheel(vehicle.kind, i);
            self.put_model(world, Part::Wheel(id, i), shape, wheel, look);
        }
        if vehicle.kind.build().gun.is_some() {
            // Whom an enemy aims at is seen, not where that one is when it is out of sight.
            let aim = vehicle.aim.and_then(|aim| sim.target_spot(aim));
            let to = aim.map_or(turned, |aim| {
                dustline_sim::land::bearing(aim - vehicle.spot())
            });
            let gun = place
                * Mat4::from_rotation_translation(
                    Quat::from_rotation_y(turned - to),
                    self.library.pivot(vehicle.kind),
                );
            let kick = self.recoil.displacement(Unit::Vehicle(vehicle.id));
            let gun = gun * Mat4::from_translation(-Vec3::X * kick);
            self.put_model(world, Part::Gun(id), Shape::Gun(vehicle.kind), gun, look);
        }
        if let Some(good) = vehicle.main_cargo()
            && vehicle.kind.hauls()
        {
            let full = vehicle.cargo.total() / vehicle.kind.build().cargo;
            // The bed's floor stays where it is while the load grows.
            let size = Vec3::new(1.0, 0.3 + 0.7 * full, 1.0);
            let lift = Vec3::Y * 1.05 * (1.0 - size.y);
            let place = place * Mat4::from_scale_rotation_translation(size, Quat::IDENTITY, lift);
            let cargo = Shape::Cargo(good);
            self.put_model(world, Part::Cargo(id), cargo, place, Look::WHOLE);
        }
    }

    fn show_buildings(&mut self, world: &mut World, sim: &Sim, eyes: Eyes) {
        for building in &sim.buildings {
            let id = building.id.0;
            let Some(clear) = eyes.clear(sim, building.at) else {
                continue;
            };
            let mut building = building.clone();
            if !eyes.see(sim, Target::Building(building.id)) {
                // As it was when it was last seen.
                match eyes.memory(sim, building.id) {
                    Some(built) => {
                        building.gone = false;
                        building.built = built;
                        building.health = building.kind.spec().toughness;
                    }
                    None if building.gone => {}
                    None => continue,
                }
            }
            let building = &building;
            let turned = Quat::from_rotation_y(-building.yaw);
            let foot = sim.land.above(building.at, 0.0);
            let spec = building.kind.spec();
            let clan = sim.clan(building.tribe);
            let mut look = Look::of(clan);
            if building.gone {
                // Its ruin lies there until somebody builds on it. What was never finished leaves
                // nothing.
                let covered = |other: &dustline_sim::Building| {
                    !other.gone && other.at.distance(building.at) < 9.0
                };
                if self.library.is_whole()
                    && building.built >= 1.0
                    && !sim.buildings.iter().any(covered)
                {
                    look.tint = Vec3::splat(0.8 * clear);
                    let place = Mat4::from_rotation_translation(turned, foot);
                    let ruin = Shape::Ruin(building.kind);
                    self.put_model(world, Part::Ruin(id), ruin, place, look);
                }
                continue;
            }
            let place = |rise: f32| {
                let size = Vec3::new(1.0, rise, 1.0);
                Mat4::from_scale_rotation_translation(size, turned, foot)
            };
            if building.built >= 1.0 {
                let whole = (building.health / spec.toughness).clamp(0.0, 1.0);
                look.tint = wash(building.kind) * (0.35 + 0.65 * whole) * clear;
                look.lit = building.is_ready() && clear == 1.0;
                let shape = Shape::Building(building.kind);
                self.put_model(world, Part::Building(id), shape, place(1.0), look);
                if building.kind == BuildingKind::Camp {
                    let dressing = Shape::Dressing(clan);
                    self.put_model(world, Part::Dressing(id), dressing, place(1.0), look);
                }
                if building.kind == BuildingKind::Mine {
                    // What they dug out, beside it.
                    let left = sim.bases[building.base.index()].seam / dustline_sim::building::SEAM;
                    let at = Vec2::new(-spec.half.x - 1.6, 0.0);
                    let at = sim.land.above(building.at + rotated(at, building.yaw), 0.0);
                    let heap = Shape::Deposit(Resource::Scrap, Left::of(left));
                    let place = Mat4::from_scale_rotation_translation(Vec3::splat(0.6), turned, at);
                    self.put_model(world, Part::Heap(id), heap, place, look);
                }
                if let Some(at) = flies(building.kind) {
                    // On the ground beside it, however the land falls away there.
                    let at = building.at + rotated(at, building.yaw);
                    let place = Mat4::from_rotation_translation(turned, sim.land.above(at, 0.0));
                    let banner = Shape::Banner(clan);
                    self.put_model(world, Part::Banner(id), banner, place, look);
                }
            } else {
                look.lit = self.library.is_whole();
                let place = place(0.25 + 0.75 * building.built);
                let shape = Shape::Frame(building.kind);
                self.put_model(world, Part::Scaffold(id), shape, place, look);
            }
        }
    }

    /// Lets shots fly on.
    pub fn pass(&mut self, seconds: f32) {
        self.haze.pass(seconds);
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

/// Through whose eyes the match is shown; `None` shows everything.
#[derive(Clone, Copy, Debug)]
pub struct Eyes(pub Option<TribeId>);

impl Eyes {
    /// How much light the place `at` gets: all where somebody looks, less where somebody was, and
    /// none, `None`, where nobody was yet.
    fn clear(self, sim: &Sim, at: Vec2) -> Option<f32> {
        match self.0.map_or(Known::Now, |tribe| sim.known(tribe, at)) {
            Known::Now => Some(1.0),
            Known::Before => Some(0.42),
            Known::No => None,
        }
    }

    fn see(self, sim: &Sim, target: Target) -> bool {
        self.0.is_none_or(|tribe| sim.sees(tribe, target))
    }

    /// How far built a building was that is out of sight now.
    fn memory(self, sim: &Sim, building: dustline_sim::BuildingId) -> Option<f32> {
        let known = &sim.knowledge(self.0?).buildings;
        known.iter().find(|m| m.id == building).map(|m| m.built)
    }

    fn left(self, sim: &Sim, deposit: &dustline_sim::Deposit) -> f32 {
        self.0
            .map_or(deposit.amount, |tribe| sim.view(tribe).left_of(deposit.id))
    }
}

/// How a model is coloured, faded and whether its lamps burn.
#[derive(Clone, Copy)]
struct Look {
    tint: Vec3,
    /// The colour of whose it is.
    tribe: Vec3,
    fade: f32,
    lit: bool,
    casts: bool,
    /// How much larger than made it is drawn, to choose how much detail can be seen.
    size: f32,
}

impl Look {
    const WHOLE: Self = Self {
        tint: Vec3::ONE,
        tribe: Vec3::ONE,
        fade: 1.0,
        lit: true,
        casts: true,
        size: 1.0,
    };

    fn of(clan: Clan) -> Self {
        Self {
            tribe: clan_color(clan),
            ..Self::WHOLE
        }
    }
}

/// How a vehicle stands on the slope, where its wheels are and where it heads.
fn stance(sim: &Sim, motion: &Motion, share: f32, vehicle: &Vehicle) -> Option<(Quat, Vec3, f32)> {
    let (wheels, turned) = motion.vehicles.get(vehicle.id.index())?.between(share);
    let up = normal(sim.land.gradient(Vec2::new(wheels.x, wheels.z), 1.6));
    Some((Quat::from_rotation_arc(Vec3::Y, up), wheels, turned))
}

/// The ground's normal from its gradient.
fn normal(slope: Vec2) -> Vec3 {
    Vec3::new(-slope.x, 1.0, -slope.y).normalize()
}

/// The colour of a building that shares the piece of another.
fn wash(kind: BuildingKind) -> Vec3 {
    match kind {
        BuildingKind::Mine => Vec3::new(0.95, 0.6, 0.4),
        BuildingKind::Nursery => Vec3::new(1.5, 1.3, 0.8),
        _ => Vec3::ONE,
    }
}

/// Where a clan's banner stands beside a building of this kind, if one does.
fn flies(kind: BuildingKind) -> Option<Vec2> {
    let half = kind.spec().half;
    match kind {
        BuildingKind::Camp => Some(Vec2::new(half.x + 1.4, half.z + 1.6)),
        BuildingKind::Barracks | BuildingKind::Storehouse => {
            Some(Vec2::new(half.x + 0.8, half.z + 0.6))
        }
        _ => None,
    }
}

/// `local` of something turned by `yaw`.
fn rotated(local: Vec2, yaw: f32) -> Vec2 {
    let (sin, cos) = yaw.sin_cos();
    Vec2::new(local.x * cos - local.y * sin, local.x * sin + local.y * cos)
}

/// What a body does, from its task and its way; `strides` it has walked in all.
fn pose(sim: &Sim, person: &Person, strides: f32) -> Pose {
    // Not everybody breathes and strikes at once.
    let beat = |ticks: u64| (sim.tick + u64::from(person.id.0) * 5) / ticks;
    if !person.is_up() {
        let drawn = beat(20).is_multiple_of(2);
        // A child is never shown hurt, only lying down.
        return if person.is_grown() {
            Pose::Wounded(drawn)
        } else {
            Pose::Lie(drawn)
        };
    }
    let soldier = person.profession.is_armed();
    if person.velocity.length_squared() > 0.09 {
        let step = (strides.fract() * f32::from(STEPS)) as u8 % STEPS;
        return if person.load.is_some_and(|(_, amount)| amount > 0.5) {
            Pose::Carry(step)
        } else if soldier {
            Pose::Patrol(step)
        } else {
            Pose::Walk(step)
        };
    }
    let works = match person.task {
        Task::Treat { .. } => return Pose::Tend(beat(12).is_multiple_of(2)),
        Task::Gather { done, .. } => done > 0.0,
        Task::Build { .. } | Task::Learn { .. } => true,
        Task::Work { building, .. } => {
            let kind = sim.buildings[building.index()].kind;
            kind != BuildingKind::Barracks && !kind.is_post()
        }
        _ => false,
    };
    if !person.is_grown() {
        // Children lend a hand, or play.
        return if works {
            Pose::Tend(beat(12).is_multiple_of(2))
        } else {
            Pose::Stand(beat(30).is_multiple_of(2))
        };
    }
    if person.aim.is_some() {
        Pose::Aim
    } else if works {
        Pose::Work((beat(4) % u64::from(BLOWS)) as u8)
    } else if soldier {
        Pose::Ready(beat(30).is_multiple_of(2))
    } else if person.profession == Profession::Scout {
        // The glasses go up for a while, and down again.
        Pose::Look(!beat(60).is_multiple_of(3))
    } else {
        Pose::Stand(beat(30).is_multiple_of(2))
    }
}

/// The colour of those who share the garb of another trade.
fn garb(person: &Person) -> Vec3 {
    match person.profession {
        _ if !person.is_grown() => Vec3::ONE,
        Profession::Marksman => Vec3::new(1.9, 1.45, 0.75),
        Profession::Miner => Vec3::new(0.6, 0.62, 0.8),
        Profession::Scavenger => Vec3::new(1.7, 0.85, 0.55),
        Profession::Nurse => Vec3::new(0.45, 0.95, 0.8),
        _ => Vec3::ONE,
    }
}

/// A clan's colour on the panels.
pub fn banner(clan: Clan) -> Vec4 {
    (clan_color(clan) * 1.7).min(Vec3::ONE).extend(1.0)
}
