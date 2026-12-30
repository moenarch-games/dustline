//! What stands in the wasteland, as render-engine instances of the kits' models: the people, their
//! vehicles and buildings, what lies on the land, and the marks on what is selected.

use super::field::Field;
use super::folk::{Folk, Placed, clock};
use super::growth::Growth;
use super::kit::Kit;
use super::library::{Figure, Left, Library, Meshes, Shape};
use super::marks::{Marks, clan_color};
use super::moves::{CHEST, Moves};
use super::recoil::Recoil;
use super::wear::Wear;
use super::wildlife::Wildlife;
use super::{Eyes, Ghost, Mark, Motion, instance, normal, plain};
use crate::dice::Dice;
use dustline_sim::combat::BLEEDING;
use dustline_sim::land::Scenery;
use dustline_sim::people::{Fate, Place};
use dustline_sim::{
    Attribute, BuildingKind, Clan, Person, Profession, Resource, Target, Task, Unit, Vehicle,
    World as Sim,
};
use render_engine::glam::{Mat4, Quat, Vec2, Vec3};
use render_engine::material::{Mapping, Sampling, StandardMaterial};
use render_engine::world::{
    Appearance, Instance, InstanceId, MaterialId, MeshId, ShadowCasting, SkinId, World,
};
use std::collections::HashMap;
use std::collections::hash_map::Entry;

/// Seconds the dead lie where they fell.
const GRAVE: f32 = 30.0;
/// Seconds the trace of a shot can be seen.
const TRACE: f32 = 0.09;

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
    Pistol(u32),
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
pub struct Cast {
    library: Library,
    moves: Moves,
    folk: Folk,
    pub wear: Wear,
    growth: Growth,
    wildlife: Wildlife,
    marks: Marks,
    /// What has its colour in its vertices alone.
    painted: MaterialId,
    /// Boulders are of the rock the hills are of.
    rock: MaterialId,
    pistol: Option<MeshId>,
    drawn: HashMap<(Part, Coat), (Drawn, u64)>,
    litter: Vec<Litter>,
    /// Where it is looked at from.
    eye: Vec3,
    /// Counts the frames, to find what is no longer there.
    frame: u64,
    fell: HashMap<u32, f32>,
    traces: Vec<Trace>,
    /// Where the wheels of every vehicle last pressed the ground.
    pressed: HashMap<u32, Vec2>,
}

/// What is shown, and how far between the last two ticks.
#[derive(Clone, Copy)]
pub struct Scene<'a> {
    pub sim: &'a Sim,
    pub motion: &'a Motion,
    pub share: f32,
    pub eyes: Eyes,
    pub recoil: &'a Recoil,
}

impl Cast {
    pub fn new(
        world: &mut World,
        sim: &Sim,
        kit: Kit,
        mut field: Field,
        reduced: bool,
    ) -> Result<Self, String> {
        let painted = world.add_material(&plain(Vec3::ONE, 0.9));
        let rock = &field.ground[3];
        let (color, relief) = (
            world.add_texture(&rock.color),
            world.add_texture(&rock.normal),
        );
        let rock = world.add_material(&StandardMaterial {
            base_color_texture: Some(color),
            normal_map_texture: Some(relief),
            sampling: Some(Sampling {
                mapping: Mapping::Triplanar {
                    metres_per_tile: 4.5,
                    sharpness: 6.0,
                    skip_below: 0.05,
                },
                ..Sampling::default()
            }),
            ..plain(Vec3::new(1.35, 1.12, 0.95), 0.95)
        });
        let mut growth = Growth::default();
        growth.stock(world, &field, reduced);
        let mut wildlife = Wildlife::default();
        wildlife.stock(world, &mut field);
        let mut this = Self {
            moves: Moves::new(&kit, &field)?,
            folk: Folk::default(),
            library: Library::new(world, kit),
            wear: Wear::new(world, sim),
            growth,
            wildlife,
            marks: Marks::new(world),
            painted,
            rock,
            pistol: field.pieces.get("pistol").map(|mesh| world.add_mesh(mesh)),
            drawn: HashMap::new(),
            litter: Vec::new(),
            eye: Vec3::ZERO,
            frame: 0,
            fell: HashMap::new(),
            traces: Vec::new(),
            pressed: HashMap::new(),
        };
        this.furnish(world, sim);
        Ok(this)
    }

    /// Shows another match from now on.
    pub fn restart(&mut self, world: &mut World, sim: &Sim) {
        for (_, (drawn, _)) in self.drawn.drain() {
            world.remove_instance(drawn.id);
        }
        self.folk.clear(world);
        self.fell.clear();
        self.traces.clear();
        self.pressed.clear();
        self.wear.restart(world, sim);
        self.furnish(world, sim);
    }

    fn furnish(&mut self, world: &mut World, sim: &Sim) {
        self.scatter(sim);
        self.growth.sow(world, sim, &self.wear);
        self.wildlife.settle(world, sim);
    }

    /// Bushes.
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
                    (shape, half / of, foot)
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
            let at = Vec2::new(foot.x, foot.z);
            let Some(clear) = eyes.clear(sim, at) else {
                continue;
            };
            // Whoever builds clears the ground first, as far as that is seen.
            let mut standing = sim.buildings.iter().filter(|b| {
                !b.gone && eyes.see(sim, Target::Building(b.id)) || eyes.memory(sim, b.id).is_some()
            });
            if standing.any(|b| b.footprint().gap(at) < 0.5) {
                continue;
            }
            let look = Look {
                tint: Vec3::splat(litter.shade * clear),
                size: litter.size,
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
        self.dress(world, part, shape, (place, None), look);
    }

    /// Shows a shape, on the joints of `skin` if it has any.
    fn dress(
        &mut self,
        world: &mut World,
        part: Part,
        shape: Shape,
        (place, skin): (Mat4, Option<SkinId>),
        look: Look,
    ) {
        let distance = place.w_axis.truncate().distance(self.eye);
        let meshes = self.library.meshes(world, shape, distance, look.size);
        let mut paint = self.library.paint();
        if matches!(shape, Shape::Boulder(_)) {
            paint.lit = self.rock;
        }
        let Meshes { body, tribe, glow } = meshes;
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
                skin,
                ..instance(mesh, paint.lit, place)
            };
            self.put(world, (part, coat), shown);
        };
        if let Some(mesh) = body {
            lit(mesh, Coat::Body, look.tint);
        }
        if let Some(mesh) = tribe {
            // The low sun takes the blue out of everything, and a person shows little of the colour.
            let strong = if matches!(shape, Shape::Person(_) | Shape::Garb(..)) {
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
                skin,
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

    /// Where the camera is, for what is far from it is drawn with fewer triangles.
    pub fn look_from(&mut self, eye: Vec3) {
        self.eye = eye;
    }

    /// Brings the instances to where the match is.
    pub fn show(&mut self, world: &mut World, scene: Scene, marks: &[Mark], ghost: Option<Ghost>) {
        let Scene {
            sim, share, eyes, ..
        } = scene;
        self.frame += 1;
        let now = clock(sim, share);
        self.folk.begin(now);
        self.show_land(world, sim, eyes);
        self.growth.show(world, sim, eyes, self.painted, self.eye);
        self.wildlife.show(world, sim, eyes, self.painted, now);
        for person in &sim.people {
            let shown = if person.is_here() {
                eyes.see(sim, Target::Person(person.id))
            } else {
                eyes.clear(sim, person.spot()) == Some(1.0)
            };
            if shown {
                self.show_person(world, scene, person);
            }
        }
        for vehicle in sim.vehicles.iter().filter(|v| !v.gone) {
            if eyes.see(sim, Target::Vehicle(vehicle.id)) {
                self.show_vehicle(world, scene, vehicle);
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
            let (ring, material) = (self.marks.ring, self.marks.material);
            self.glowing(
                world,
                Part::Mark(i as u32),
                (ring, material),
                place,
                mark.color,
            );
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
        self.folk.end(world);
    }

    fn glowing(
        &mut self,
        world: &mut World,
        part: Part,
        (mesh, material): (MeshId, MaterialId),
        place: Mat4,
        color: Vec3,
    ) {
        let glow = Instance {
            shadow: ShadowCasting::NONE,
            appearance: Appearance {
                tint: color,
                ..Appearance::DEFAULT
            },
            ..instance(mesh, material, place)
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
            let id = deposit.id.0;
            let foot = sim.land.above(deposit.at, 0.0);
            let wreck = sim.vehicles.iter().find(|vehicle| {
                vehicle.gone && deposit.site.is_none() && vehicle.spot().distance(deposit.at) < 0.5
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
            let left = Left::of(share);
            let size = (deposit.full / 170.0).sqrt().clamp(0.5, 1.15);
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
    fn show_person(&mut self, world: &mut World, scene: Scene, person: &Person) {
        let Scene {
            sim, motion, share, ..
        } = scene;
        let id = person.id.0;
        let now = clock(sim, share);
        let dead = match person.fate {
            Fate::Here => None,
            Fate::Dead(_) => Some(now - *self.fell.entry(id).or_insert(now)),
            _ => return,
        };
        // Nobody is shown the death of a child.
        if dead.is_some_and(|since| since > GRAVE || !person.is_grown()) {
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
                match self.seat(scene, vehicle, person) {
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
        let shown = self.folk.show(
            world,
            &self.moves,
            sim,
            person,
            &Placed {
                feet,
                facing,
                size,
                ground: normal(sim.land.gradient(Vec2::new(feet.x, feet.z), 0.8)),
                seat,
                dead,
                recoil: (
                    scene.recoil.amount(),
                    scene.recoil.displacement(Unit::Person(person.id)),
                ),
            },
        );
        let figure = Figure::of(person);
        let look = Look { size, ..look };
        let at = (shown.place, Some(shown.skin));
        self.dress(world, Part::Person(id), Shape::Person(figure), at, look);
        if person.is_grown() {
            let garb = Shape::Garb(sim.clan(person.tribe), figure);
            self.dress(world, Part::Garb(id), garb, at, look);
        }
        if let Some((good, amount)) = person.load
            && amount > 0.5
            && person.is_up()
        {
            // On the back, wherever that goes.
            let back = shown.place * shown.palette[CHEST] * self.library.back();
            self.put_model(world, Part::Load(id), Shape::Pack(good), back, Look::WHOLE);
        }
        if let Some(mesh) = self.pistol.filter(|_| shown.pistol) {
            let hand = shown.place * shown.fist;
            let pistol = Instance {
                shadow: ShadowCasting::NONE,
                ..instance(mesh, self.painted, hand)
            };
            self.put(world, (Part::Pistol(id), Coat::Body), pistol);
        }
    }

    /// Where somebody aboard sits, if that can be seen, and whether they drive.
    fn seat(&self, scene: Scene, vehicle: &Vehicle, person: &Person) -> Option<(Mat4, bool)> {
        let aboard = vehicle.driver.iter().chain(&vehicle.riders);
        let which = aboard.copied().position(|id| id == person.id)?;
        let seat = *self.library.seats(vehicle.kind).get(which)?;
        let (stand, wheels, turned) = stance(scene, vehicle)?;
        let place = Mat4::from_rotation_translation(stand * Quat::from_rotation_y(-turned), wheels);
        let drives = vehicle.driver == Some(person.id);
        Some((place * Mat4::from_translation(seat), drives))
    }

    fn show_vehicle(&mut self, world: &mut World, scene: Scene, vehicle: &Vehicle) {
        let Scene { sim, motion, .. } = scene;
        let id = vehicle.id.0;
        let Some((stand, wheels, turned)) = stance(scene, vehicle) else {
            return;
        };
        self.press(world, vehicle, Vec2::new(wheels.x, wheels.z));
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
            let kick = scene.recoil.displacement(Unit::Vehicle(vehicle.id));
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

    /// Wheels leave their tracks behind them.
    fn press(&mut self, world: &mut World, vehicle: &Vehicle, at: Vec2) {
        let last = self.pressed.entry(vehicle.id.0).or_insert(at);
        let far = last.distance(at);
        if far > 6.0 {
            *last = at;
        } else if far > 0.7 {
            let from = std::mem::replace(last, at);
            self.wear.drive(world, from, at);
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
                if building.built >= 1.0 && !sim.buildings.iter().any(covered) {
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
                let place = place(0.25 + 0.75 * building.built);
                let shape = Shape::Frame(building.kind);
                self.put_model(world, Part::Scaffold(id), shape, place, look);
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
            let thick = if trace.heavy { 0.10 } else { 0.05 };
            let place = Mat4::from_scale_rotation_translation(
                Vec3::new(long, thick, thick),
                Quat::from_rotation_arc(Vec3::X, along),
                from,
            );
            let color = Vec3::new(3.0, 1.7, 0.5);
            let streak = (self.marks.streak, self.marks.material);
            self.glowing(world, Part::Trace(i as u32), streak, place, color);
        }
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
fn stance(scene: Scene, vehicle: &Vehicle) -> Option<(Quat, Vec3, f32)> {
    let moved = scene.motion.vehicles.get(vehicle.id.index())?;
    let (wheels, turned) = moved.between(scene.share);
    let slope = scene.sim.land.gradient(Vec2::new(wheels.x, wheels.z), 1.6);
    let up = normal(slope);
    Some((Quat::from_rotation_arc(Vec3::Y, up), wheels, turned))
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
