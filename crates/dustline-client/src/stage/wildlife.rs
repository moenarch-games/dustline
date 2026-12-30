//! What lives and blows about on the land and takes no part in the match: crows at the wrecks, a
//! stray dog at a camp, dry balls of weed in the wind. It is not in the simulation: nobody can point
//! at it, and it shies only from who the player sees, so that it gives nobody away.

use super::field::{Animal, Field};
use super::{Eyes, instance, normal};
use crate::dice::Dice;
use dustline_sim::land::{Scenery, bearing, half_turn, heading};
use dustline_sim::{Target, World as Sim};
use render_engine::glam::{Mat4, Quat, Vec2, Vec3};
use render_engine::material::StandardMaterial;
use render_engine::world::{Appearance, InstanceId, MaterialId, MeshId, SkinId, World};
use render_engine_kits::skeleton::Skeleton;
use std::collections::HashMap;
use std::f32::consts::TAU;

/// Crows are drawn larger than life, as people are.
const CROW: f32 = 1.7;
const DOG: f32 = 1.25;
/// Metres a second of a flying crow, and how fast it turns.
const FLIES: f32 = 8.5;
const BANKS: f32 = 1.35;
/// Nearer than this nobody comes to a crow.
const SHY: f32 = 8.0;
/// Seconds in which one movement passes into the next.
const BLEND: f32 = 0.25;
/// Where the wind blows, as in [`crate::effects`].
const WIND: Vec2 = Vec2::new(0.94, 0.34);

type Transforms = Vec<render_engine_kits::Transform>;

/// A kind of animal in the world.
struct Kind {
    mesh: MeshId,
    material: MaterialId,
    skeleton: Skeleton,
    animal: Animal,
}

impl Kind {
    fn new(world: &mut World, animal: Animal) -> Self {
        let color = world.add_texture(&animal.color);
        Self {
            mesh: world.add_mesh(&animal.mesh),
            material: world.add_material(&StandardMaterial {
                base_color_texture: Some(color),
                perceptual_roughness: 0.85,
                reflectance: 0.3,
                ..StandardMaterial::default()
            }),
            skeleton: animal.skeleton.clone(),
            animal,
        }
    }

    fn seconds(&self, clip: &str) -> f32 {
        self.animal.clips.get(clip).map_or(1.0, |clip| clip.seconds)
    }

    fn pose(&self, clip: &str, now: f32) -> Transforms {
        let mut pose = self.skeleton.rest_pose();
        let Some(moves) = self.animal.clips.get(clip) else {
            return pose;
        };
        let loops = self.animal.about[clip]["loop"].as_bool().unwrap_or(true);
        let now = if loops {
            now.rem_euclid(moves.seconds.max(1e-3))
        } else {
            now.min(moves.seconds)
        };
        for (joint, transform) in self.skeleton.joints().iter().zip(&mut pose) {
            let (at, turn) = moves.at(&joint.name, now);
            transform.translation = at.unwrap_or(transform.translation);
            transform.rotation = turn.unwrap_or(transform.rotation);
        }
        pose
    }

    /// How fast a clip's feet go.
    fn pace(&self, clip: &str) -> f32 {
        let pace = self.animal.about[clip]["travel"]["metresPerSecond"].as_f64();
        pace.unwrap_or(1.0) as f32
    }

    /// The way a clip goes by itself: metres ahead and up at `now`.
    fn way(&self, clip: &str, now: f32) -> (f32, f32) {
        let rows = self.animal.about[clip]["root"].as_array();
        let mut last = (0.0, 0.0, 0.0);
        for row in rows.into_iter().flatten() {
            let part = |i: usize| row[i].as_f64().unwrap_or(0.0) as f32;
            let here = (part(0), part(1), part(4));
            if here.0 >= now {
                let share = (now - last.0) / (here.0 - last.0).max(1e-4);
                let mix = |a: f32, b: f32| a + (b - a) * share.clamp(0.0, 1.0);
                return (mix(last.1, here.1), mix(last.2, here.2));
            }
            last = here;
        }
        (last.1, last.2)
    }
}

/// One animal's body as drawn.
struct Beast {
    skin: SkinId,
    drawn: Option<InstanceId>,
    clip: &'static str,
    /// Seconds into the clip.
    at: f32,
    from: Transforms,
    pose: Transforms,
    since: f32,
}

impl Beast {
    fn new(world: &mut World, kind: &Kind, clip: &'static str, at: f32) -> Self {
        let pose = kind.pose(clip, at);
        Self {
            skin: world.add_skin(&kind.skeleton.palette(&pose)),
            drawn: None,
            clip,
            at,
            from: pose.clone(),
            pose,
            since: 10.0,
        }
    }

    fn play(&mut self, clip: &'static str) {
        if clip != self.clip {
            (self.clip, self.at, self.since) = (clip, 0.0, 0.0);
            self.from = self.pose.clone();
        }
    }

    fn is_over(&self, kind: &Kind) -> bool {
        self.at >= kind.seconds(self.clip)
    }

    fn show(&mut self, world: &mut World, kind: &Kind, place: Option<Mat4>, by: f32, pace: f32) {
        self.at += by * pace;
        self.since += by;
        let Some(place) = place else {
            self.hide(world);
            return;
        };
        self.pose = kind.pose(self.clip, self.at);
        let share = self.since / BLEND;
        if share < 1.0 {
            for (to, from) in self.pose.iter_mut().zip(&self.from) {
                to.translation = from.translation.lerp(to.translation, share);
                to.rotation = from.rotation.slerp(to.rotation, share);
            }
        }
        world.set_skin(self.skin, &kind.skeleton.palette(&self.pose));
        let shown = render_engine::world::Instance {
            skin: Some(self.skin),
            ..instance(kind.mesh, kind.material, place)
        };
        match self.drawn {
            Some(id) => world.set_instance(id, shown),
            None => self.drawn = Some(world.add_instance(shown)),
        }
    }

    fn hide(&mut self, world: &mut World) {
        if let Some(id) = self.drawn.take() {
            world.remove_instance(id);
        }
    }

    fn remove(mut self, world: &mut World) {
        self.hide(world);
        world.remove_skin(self.skin);
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Flight {
    /// On the ground until then (seconds of the match).
    Sits(f32),
    /// Rises along its clip from here.
    Rises(Vec3),
    /// Goes round until then.
    Circles(f32),
    /// To where it comes down, and first to a place it can come from.
    Comes { down: Vec2, turn: f32, lined: bool },
    /// Along its clip to `Vec2`, off by this much at first.
    Lands(Vec2, Vec3),
}

struct Crow {
    beast: Beast,
    flight: Flight,
    at: Vec3,
    yaw: f32,
    bank: f32,
    /// The wreck it keeps to.
    home: Vec2,
    round: f32,
}

struct Dog {
    beast: Beast,
    base: usize,
    at: Vec2,
    yaw: f32,
    /// Where it goes, or how long it stays.
    to: Option<Vec2>,
    until: f32,
}

struct Weed {
    drawn: Option<InstanceId>,
    at: Vec2,
    /// Metres rolled.
    gone: f32,
    size: f32,
}

/// See the module.
#[derive(Default)]
pub struct Wildlife {
    kinds: HashMap<&'static str, Kind>,
    weed: Option<MeshId>,
    crows: Vec<Crow>,
    dogs: Vec<Dog>,
    weeds: Vec<Weed>,
    now: f32,
    dice: Option<Dice>,
}

impl Wildlife {
    pub fn stock(&mut self, world: &mut World, field: &mut Field) {
        for name in ["crow", "dog"] {
            if let Some(animal) = field.animals.remove(name) {
                self.kinds.insert(name, Kind::new(world, animal));
            }
        }
        let weed = field.pieces.get("tumbleweed");
        self.weed = weed.map(|mesh| world.add_mesh(mesh));
    }

    /// Lives on another land from now on.
    pub fn settle(&mut self, world: &mut World, sim: &Sim) {
        for crow in self.crows.drain(..) {
            crow.beast.remove(world);
        }
        for dog in self.dogs.drain(..) {
            dog.beast.remove(world);
        }
        for id in self.weeds.drain(..).filter_map(|weed| weed.drawn) {
            world.remove_instance(id);
        }
        let land = &sim.land;
        let seed = land.obstacles.first().map_or(1, |o| o.at.y.to_bits());
        let mut dice = Dice::new(seed ^ 0x5eed);
        self.now = sim.seconds();
        if let Some(kind) = self.kinds.get("crow") {
            let hulks = land.obstacles.iter().filter(|o| o.kind == Scenery::Hulk);
            let sites = land.places.contested.iter().map(|(at, _)| *at);
            let homes: Vec<Vec2> = sites.chain(hulks.map(|o| o.at).step_by(4)).collect();
            for home in homes.into_iter().take(9) {
                for _ in 0..2 + (dice.next() * 2.9) as u32 {
                    let at = home + heading(dice.between(0.0, TAU)) * dice.between(3.5, 9.0);
                    self.crows.push(Crow {
                        beast: Beast::new(world, kind, "Idle", dice.between(0.0, 5.0)),
                        flight: Flight::Sits(self.now + dice.between(5.0, 60.0)),
                        at: land.above(at, 0.0),
                        yaw: dice.between(0.0, TAU),
                        bank: 0.0,
                        home,
                        round: if dice.next() < 0.5 { 1.0 } else { -1.0 },
                    });
                }
            }
        }
        if let Some(kind) = self.kinds.get("dog") {
            for (i, base) in sim.bases.iter().enumerate() {
                if dice.next() < 0.6 || i == 0 {
                    self.dogs.push(Dog {
                        beast: Beast::new(world, kind, "Idle", dice.between(0.0, 5.0)),
                        base: i,
                        at: base.at + heading(dice.between(0.0, TAU)) * 8.5,
                        yaw: 0.0,
                        to: None,
                        until: self.now + dice.between(1.0, 8.0),
                    });
                }
            }
        }
        let half = land.size() / 2.0;
        self.weeds = (0..(land.size() / 45.0) as u32)
            .map(|_| Weed {
                drawn: None,
                at: Vec2::new(dice.between(-half, half), dice.between(-half, half)),
                gone: dice.between(0.0, 9.0),
                size: dice.between(1.0, 1.6),
            })
            .collect();
        self.dice = Some(dice);
    }

    /// Lets it live on until `now` seconds of the match and shows what `eyes` can see of it.
    pub fn show(&mut self, world: &mut World, sim: &Sim, eyes: Eyes, plain: MaterialId, now: f32) {
        let by = (now - self.now).clamp(0.0, 0.25);
        self.now = now;
        let Some(dice) = &mut self.dice else {
            return;
        };
        let seen = |at: Vec2| eyes.clear(sim, at) == Some(1.0);
        if let Some(kind) = self.kinds.get("crow") {
            let people = sim.people.iter().filter(|p| p.is_here() && p.is_outside());
            let people = people.filter(|p| eyes.see(sim, Target::Person(p.id)));
            let vehicles = sim.vehicles.iter().filter(|v| !v.gone);
            let vehicles = vehicles.filter(|v| eyes.see(sim, Target::Vehicle(v.id)));
            let feared: Vec<Vec2> = people
                .map(|p| p.spot())
                .chain(vehicles.map(|v| v.spot()))
                .collect();
            for crow in &mut self.crows {
                crow.live(kind, sim, dice, &feared, now, by);
                let at = Vec2::new(crow.at.x, crow.at.z);
                let place = seen(at).then(|| crow.place(sim));
                crow.beast.show(world, kind, place, by, 1.0);
            }
        }
        if let Some(kind) = self.kinds.get("dog") {
            for dog in &mut self.dogs {
                let pace = dog.live(kind, sim, dice, now, by);
                let there = !sim.bases[dog.base].lost && seen(dog.at);
                let place = there.then(|| dog.place(sim));
                dog.beast.show(world, kind, place, by, pace);
            }
        }
        let Some(mesh) = self.weed else { return };
        let half = sim.land.size() / 2.0;
        for weed in &mut self.weeds {
            // Gusts.
            let gust = 1.2 + 1.6 * (now * 0.31 + weed.size * 9.0).sin().max(-0.5);
            let climb = sim.land.gradient(weed.at, 2.0);
            let way = (WIND * gust - climb * 1.4) * by;
            weed.at += way;
            weed.gone += way.length();
            if weed.at.abs().max_element() > half {
                weed.at = Vec2::new(-half + 1.0, dice.between(-half, half));
            }
            let light = eyes.clear(sim, weed.at).filter(|light| *light == 1.0);
            if light.is_none() {
                if let Some(id) = weed.drawn.take() {
                    world.remove_instance(id);
                }
                continue;
            }
            let round = 0.42 * weed.size;
            let hop = 0.16 * (weed.gone * 1.9).sin().abs();
            let roll = Quat::from_axis_angle(
                Vec3::new(way.y, 0.0, -way.x).normalize_or(Vec3::Z),
                weed.gone / round % TAU,
            );
            let place = Mat4::from_scale_rotation_translation(
                Vec3::splat(weed.size),
                roll,
                sim.land.above(weed.at, round + hop - 0.05),
            );
            let shown = render_engine::world::Instance {
                appearance: Appearance::DEFAULT,
                ..instance(mesh, plain, place)
            };
            match weed.drawn {
                Some(id) => world.set_instance(id, shown),
                None => weed.drawn = Some(world.add_instance(shown)),
            }
        }
    }
}

impl Crow {
    /// Turned to where it goes: its head is at +Z in the file.
    fn place(&self, sim: &Sim) -> Mat4 {
        let turned = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2 - self.yaw);
        let ground = match self.flight {
            Flight::Sits(_) => normal(sim.land.gradient(Vec2::new(self.at.x, self.at.z), 0.6)),
            _ => Vec3::Y,
        };
        Mat4::from_scale_rotation_translation(
            Vec3::splat(CROW),
            Quat::from_rotation_arc(Vec3::Y, ground) * turned * Quat::from_rotation_z(self.bank),
            self.at,
        )
    }

    fn live(
        &mut self,
        kind: &Kind,
        sim: &Sim,
        dice: &mut Dice,
        feared: &[Vec2],
        now: f32,
        by: f32,
    ) {
        let here = Vec2::new(self.at.x, self.at.z);
        let ground = |at: Vec2, up: f32| sim.land.above(at, up);
        let scared = |at: Vec2, near: f32| feared.iter().any(|who| who.distance(at) < near);
        match self.flight {
            Flight::Sits(until) => {
                self.bank = 0.0;
                if now > until || scared(here, SHY) {
                    if let Some(who) = feared
                        .iter()
                        .min_by(|a, b| a.distance(here).total_cmp(&b.distance(here)))
                        && who.distance(here) < SHY * 1.5
                    {
                        self.yaw = bearing(here - *who) + dice.between(-0.4, 0.4);
                    }
                    self.beast.play("TakeOff");
                    self.flight = Flight::Rises(self.at);
                } else if self.beast.is_over(kind) {
                    let next = ["Idle", "Eat", "LookAround", "Eat", "Preen"];
                    self.beast.play(next[(dice.next() * 4.99) as usize]);
                    self.beast.at = 0.0;
                }
            }
            Flight::Rises(from) => {
                let (ahead, up) = kind.way("TakeOff", self.beast.at);
                let along = heading(self.yaw) * ahead * CROW;
                let at = Vec2::new(from.x, from.z) + along;
                self.at = ground(at, 0.0).with_y(from.y.max(sim.land.height(at)) + up * CROW);
                if self.beast.is_over(kind) {
                    self.beast.play("Fly");
                    self.flight = Flight::Circles(now + dice.between(14.0, 45.0));
                }
            }
            Flight::Circles(until) => {
                let off = here - self.home;
                let reach = 16.0 + 5.0 * self.round;
                // Along the circle, and back to it.
                let round = bearing(off) + self.round * std::f32::consts::FRAC_PI_2;
                let back = ((off.length() - reach) / 9.0).clamp(-1.0, 1.0) * self.round * 0.9;
                self.fly(sim, round + back, 11.0 + 3.0 * self.round, by);
                let glides = (now * 0.4 + reach).sin() > 0.1;
                self.beast.play(if glides { "Glide" } else { "Fly" });
                if now > until {
                    let down = self.home + heading(dice.between(0.0, TAU)) * dice.between(3.5, 9.0);
                    let open = sim.land.obstacles.iter();
                    let open = open.map(|o| o.at.distance(down) - o.reach());
                    let open = open.fold(f32::MAX, f32::min) > 0.6;
                    if open && !scared(down, SHY * 1.6) && sim.land.contains(down, 4.0) {
                        let turn = bearing(down - here);
                        self.flight = Flight::Comes {
                            down,
                            turn,
                            lined: false,
                        };
                    } else {
                        self.flight = Flight::Circles(now + 3.0);
                    }
                }
            }
            Flight::Comes { down, turn, lined } => {
                let (long, high) = kind.way("Land", 9.0);
                let _ = high;
                let start = down - heading(turn) * long * CROW;
                let to = if lined {
                    start
                } else {
                    start - heading(turn) * 26.0
                };
                let far = to.distance(here);
                let high = if lined {
                    kind.way("Land", 0.0).1 * CROW + far * 0.22
                } else {
                    7.0
                };
                self.fly(sim, bearing(to - here), high, by);
                self.beast.play("Glide");
                if far < if lined { 1.6 } else { 6.0 } {
                    if lined {
                        let from = ground(start, 0.0);
                        self.beast.play("Land");
                        self.flight = Flight::Lands(
                            down,
                            self.at - from - Vec3::Y * kind.way("Land", 0.0).1 * CROW,
                        );
                        self.yaw = turn;
                    } else {
                        self.flight = Flight::Comes {
                            down,
                            turn,
                            lined: true,
                        };
                    }
                }
            }
            Flight::Lands(down, off) => {
                self.bank *= 1.0 - (6.0 * by).min(1.0);
                let (ahead, up) = kind.way("Land", self.beast.at);
                let (long, _) = kind.way("Land", 9.0);
                let left = heading(self.yaw) * (long - ahead) * CROW;
                let share = (self.beast.at / 0.9).clamp(0.0, 1.0);
                let off = off * (1.0 - share * share * (3.0 - 2.0 * share));
                let at = down - left + Vec2::new(off.x, off.z);
                self.at = ground(at, up * CROW + off.y);
                if self.beast.is_over(kind) {
                    self.at = ground(down, 0.0);
                    self.beast.play("Idle");
                    self.flight = Flight::Sits(now + dice.between(12.0, 70.0));
                }
            }
        }
    }

    /// Flies on, turning to `wanted` and rising or sinking to `high` over the ground.
    fn fly(&mut self, sim: &Sim, wanted: f32, high: f32, by: f32) {
        let turn = half_turn(wanted - self.yaw).clamp(-1.0, 1.0);
        self.yaw += turn * BANKS * by;
        self.bank += (turn * 0.55 - self.bank) * (4.0 * by).min(1.0);
        let at = Vec2::new(self.at.x, self.at.z) + heading(self.yaw) * FLIES * by;
        let wish = sim.land.height(at) + high;
        let rise = (wish - self.at.y).clamp(-3.2, 2.6);
        self.at = Vec3::new(at.x, self.at.y + rise * by, at.y);
    }
}

impl Dog {
    fn place(&self, sim: &Sim) -> Mat4 {
        let up = normal(sim.land.gradient(self.at, 0.8));
        Mat4::from_scale_rotation_translation(
            Vec3::splat(DOG),
            Quat::from_rotation_arc(Vec3::Y, up)
                * Quat::from_rotation_y(std::f32::consts::FRAC_PI_2 - self.yaw),
            sim.land.above(self.at, 0.0),
        )
    }

    /// Lives on and says how fast its clip runs.
    fn live(&mut self, kind: &Kind, sim: &Sim, dice: &mut Dice, now: f32, by: f32) -> f32 {
        let home = sim.bases[self.base].at;
        if let Some(to) = self.to {
            let far = to.distance(self.at);
            let clip = if self.beast.clip == "Trot" {
                "Trot"
            } else {
                "Walk"
            };
            let pace = kind.pace(clip) * DOG;
            let turn = half_turn(bearing(to - self.at) - self.yaw);
            self.yaw += turn.clamp(-1.0, 1.0) * (6.0 * by).min(1.0);
            // It walks only where it looks.
            let step = pace * by * turn.cos().max(0.0);
            self.at += heading(self.yaw) * step.min(far);
            if far < 0.5 || now > self.until {
                self.to = None;
                self.until = now + dice.between(3.0, 9.0);
                self.beast.play(
                    ["Sniff", "Idle", "LookAround", "SitDown"][(dice.next() * 3.99) as usize],
                );
            }
            return turn.cos().max(0.35);
        }
        match self.beast.clip {
            "SitDown" if self.beast.is_over(kind) => {
                self.beast.play("Sit");
                self.until = now + dice.between(6.0, 25.0);
            }
            "SitUp" if self.beast.is_over(kind) => self.beast.play("Idle"),
            "SitDown" | "SitUp" => {}
            _ if now < self.until => {}
            "Sit" => self.beast.play("SitUp"),
            _ => {
                // Somewhere about the camp it can see from here.
                let to = home + heading(dice.between(0.0, TAU)) * dice.between(6.5, 17.0);
                let clear = |at: Vec2| {
                    let mut standing = sim.buildings.iter().filter(|b| !b.gone);
                    standing.all(|b| b.footprint().gap(at) > 0.7)
                };
                let free = (0..=12).all(|i| clear(self.at.lerp(to, i as f32 / 12.0)));
                if free && sim.land.contains(to, 3.0) {
                    let trots = dice.next() < 0.4;
                    self.beast.play(if trots { "Trot" } else { "Walk" });
                    self.to = Some(to);
                    self.until = now + 14.0;
                }
            }
        }
        1.0
    }
}
