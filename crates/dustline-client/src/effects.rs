//! Dust, smoke, fire and sparks, from the simulation's events and from what moves and burns.

use crate::dice::Dice;
use crate::game::US;
use crate::gpu::Gpu;
use dustline_sim::land::{heading, turned};
use dustline_sim::{Event, TICKS_PER_SECOND, Target, World};
use render_engine::glam::{Mat4, Quat, Vec2, Vec3, Vec4};
use render_engine::material::{Sampler, TextureData};
use render_engine::particles::{
    ColorBlend, ColorOverLife, Emitter, Gradient, InitModifier, Orient, ParticleBlend,
    ShapeDimension, Spawner, Value,
};
use render_engine::wgpu::{AddressMode, TextureFormat};

/// At most so many shots are seen to hit in a tick.
const SHOTS: usize = 10;
/// What was destroyed goes on smoking for so many ticks.
const SMOULDERS: u64 = 45 * TICKS_PER_SECOND as u64;

pub struct Effects {
    dust: usize,
    haze: usize,
    grit: usize,
    smoke: usize,
    flames: usize,
    flash: usize,
    sparks: usize,
    cloth: usize,
    /// Where something burnt out, how large it was, and until which tick it smokes.
    embers: Vec<(Vec3, f32, u64)>,
}

/// A soft, ragged puff, white, thinner outwards.
fn puff() -> TextureData {
    const SIDE: usize = 64;
    let mut dice = Dice::new(41);
    let lobes: Vec<(Vec2, f32)> = (0..11)
        .map(|_| {
            let way = Vec2::from_angle(dice.between(0.0, std::f32::consts::TAU));
            (way * dice.between(0.0, 0.52), dice.between(0.22, 0.46))
        })
        .collect();
    let mut level: Vec<f32> = (0..SIDE * SIDE)
        .map(|i| {
            let at = Vec2::new((i % SIDE) as f32, (i / SIDE) as f32) + 0.5;
            let at = at / SIDE as f32 * 2.0 - 1.0;
            let thick = lobes.iter().map(|&(middle, size)| {
                let off = (at - middle).length() / size;
                0.55 * (1.0 - off * off).max(0.0)
            });
            let edge = (1.0 - at.length()).clamp(0.0, 1.0);
            (1.0 - (-1.7 * thick.sum::<f32>()).exp()) * (edge * 2.4).min(1.0)
        })
        .collect();
    let (mut levels, mut side) = (Vec::new(), SIDE);
    loop {
        let texels = level.iter();
        let texels = texels.flat_map(|alpha| [255, 255, 255, (alpha * 255.0) as u8]);
        levels.push(texels.collect());
        if side == 1 {
            break;
        }
        let half = side / 2;
        level = (0..half * half)
            .map(|i| {
                let at = i / half * 2 * side + i % half * 2;
                (level[at] + level[at + 1] + level[at + side] + level[at + side + 1]) / 4.0
            })
            .collect();
        side = half;
    }
    TextureData {
        width: SIDE as u32,
        height: SIDE as u32,
        format: TextureFormat::Rgba8UnormSrgb,
        levels,
        sampler: Sampler {
            address_mode_u: AddressMode::ClampToEdge,
            address_mode_v: AddressMode::ClampToEdge,
            ..Sampler::default()
        },
    }
}

/// How something is coloured over its life.
fn turning(keys: &[(f32, Vec4)]) -> Option<ColorOverLife> {
    Some(ColorOverLife {
        gradient: Gradient::new(keys.to_vec()),
        blend: ColorBlend::Overwrite,
    })
}

fn fading(color: Vec3, keys: [(f32, f32); 3]) -> Option<ColorOverLife> {
    turning(&keys.map(|(at, alpha)| (at, color.extend(alpha))))
}

fn growing(keys: &[(f32, f32)]) -> Option<Gradient<Vec2>> {
    let keys = keys.iter().map(|&(at, size)| (at, Vec2::splat(size)));
    Some(Gradient::new(keys.collect()))
}

const fn from_to(min: f32, max: f32) -> Value<f32> {
    Value::Uniform { min, max }
}

/// Where new ones are, within `radius` of a place, how fast they leave it and how long they last.
/// They fly from `below` it.
fn thrown(radius: f32, below: f32, speed: Value<f32>, lasts: Value<f32>) -> Vec<InitModifier> {
    vec![
        InitModifier::PositionSphere {
            center: Vec3::ZERO,
            radius,
            dimension: ShapeDimension::Volume,
        },
        InitModifier::VelocitySphere {
            center: Vec3::NEG_Y * below,
            speed,
        },
        InitModifier::Lifetime(lasts),
    ]
}

/// A cloud of puffs that spread and fade; only [`Gpu::burst`] starts them.
fn puffs(capacity: u32, seed: u32, color: Vec3) -> Emitter {
    Emitter {
        capacity,
        spawner: Spawner::once(0.0),
        seed,
        init: thrown(0.5, 0.5, from_to(0.4, 2.4), from_to(0.9, 2.4)),
        // The wind takes it.
        accel: Vec3::new(0.35, 0.15, 0.12),
        size_over_life: growing(&[(0.0, 0.5), (0.25, 1.6), (1.0, 3.2)]),
        color_over_life: fading(color, [(0.0, 0.55), (0.3, 0.28), (1.0, 0.0)]),
        orient: Orient::CameraPlane,
        texture: None,
        roundness: 0.0,
        depth_fade: 0.6,
        lighting: None,
        fog: false,
        blend: ParticleBlend::Alpha,
        active: false,
        cosmetic: false,
    }
}

/// Bits that fly and fall.
fn bits(capacity: u32, seed: u32, color: Vec3) -> Emitter {
    Emitter {
        init: thrown(0.3, 0.4, from_to(2.0, 8.0), from_to(0.5, 1.2)),
        accel: Vec3::new(0.0, -9.8, 0.0),
        size_over_life: growing(&[(0.0, 0.11), (1.0, 0.06)]),
        color_over_life: fading(color, [(0.0, 1.0), (0.85, 1.0), (1.0, 0.0)]),
        depth_fade: 0.0,
        roundness: 0.35,
        ..puffs(capacity, seed, Vec3::ONE)
    }
}

/// What a shot leaves the muzzle in, ahead along +X, gone within a frame or three.
fn flash(capacity: u32, seed: u32) -> Emitter {
    Emitter {
        init: vec![
            InitModifier::Position(Value::Uniform {
                min: Vec3::new(0.0, -0.05, -0.05),
                max: Vec3::new(0.45, 0.05, 0.05),
            }),
            InitModifier::Velocity(Value::Uniform {
                min: Vec3::new(1.0, -0.5, -0.5),
                max: Vec3::new(6.0, 0.9, 0.5),
            }),
            InitModifier::Lifetime(from_to(0.05, 0.10)),
        ],
        accel: Vec3::ZERO,
        size_over_life: growing(&[(0.0, 0.85), (0.4, 0.6), (1.0, 0.15)]),
        color_over_life: turning(&[
            (0.0, Vec4::new(3.4, 2.4, 1.1, 1.0)),
            (0.5, Vec4::new(2.6, 1.2, 0.3, 0.9)),
            (1.0, Vec4::new(0.8, 0.2, 0.0, 0.0)),
        ]),
        blend: ParticleBlend::Add,
        depth_fade: 0.0,
        ..puffs(capacity, seed, Vec3::ONE)
    }
}

/// What metal gives when it is hit.
fn sparks(capacity: u32, seed: u32) -> Emitter {
    Emitter {
        init: thrown(0.1, 0.05, from_to(3.0, 9.0), from_to(0.12, 0.42)),
        accel: Vec3::new(0.0, -9.8, 0.0),
        size_over_life: Some(Gradient::new(vec![
            (0.0, Vec2::new(0.34, 0.045)),
            (1.0, Vec2::new(0.10, 0.02)),
        ])),
        color_over_life: turning(&[
            (0.0, Vec4::new(3.2, 2.0, 0.8, 1.0)),
            (1.0, Vec4::new(1.4, 0.35, 0.05, 0.2)),
        ]),
        orient: Orient::AlongVelocity,
        blend: ParticleBlend::Add,
        depth_fade: 0.0,
        ..puffs(capacity, seed, Vec3::ONE)
    }
}

/// What rises from a fire: flames that shrink as they go.
fn flames(capacity: u32, seed: u32) -> Emitter {
    Emitter {
        init: thrown(0.5, 1.0, from_to(0.8, 2.0), from_to(0.35, 0.9)),
        accel: Vec3::new(0.35, 1.6, 0.1),
        size_over_life: growing(&[(0.0, 0.8), (0.3, 1.05), (1.0, 0.2)]),
        color_over_life: turning(&[
            (0.0, Vec4::new(1.25, 0.62, 0.14, 0.95)),
            (0.45, Vec4::new(1.0, 0.26, 0.03, 0.85)),
            (1.0, Vec4::new(0.35, 0.04, 0.0, 0.0)),
        ]),
        depth_fade: 0.25,
        ..puffs(capacity, seed, Vec3::ONE)
    }
}

/// Smoke that grows and drifts.
fn smoke(capacity: u32, seed: u32) -> Emitter {
    Emitter {
        init: thrown(0.45, 1.0, from_to(0.8, 1.9), from_to(2.4, 5.2)),
        accel: Vec3::new(0.48, 0.55, 0.17),
        size_over_life: growing(&[(0.0, 0.7), (0.4, 2.2), (1.0, 4.8)]),
        color_over_life: fading(Vec3::splat(0.03), [(0.0, 0.0), (0.12, 0.7), (1.0, 0.0)]),
        ..puffs(capacity, seed, Vec3::ONE)
    }
}

/// What a shot meets.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Met {
    Metal,
    Body,
    Ground,
}

fn met(world: &World, hit: bool, at: Vec3) -> Met {
    let spot = Vec2::new(at.x, at.z);
    let mut vehicles = world.vehicles.iter().filter(|v| !v.gone);
    let mut buildings = world.buildings.iter().filter(|b| !b.gone);
    if vehicles.any(|v| v.spot().distance(spot) < 2.6)
        || buildings.any(|b| b.footprint().gap(spot) < 0.8)
    {
        Met::Metal
    } else if hit {
        Met::Body
    } else {
        Met::Ground
    }
}

fn size(at: Vec3, by: f32) -> Mat4 {
    Mat4::from_translation(at) * Mat4::from_scale(Vec3::splat(by))
}

impl Effects {
    pub fn new(gpu: &mut Gpu) -> Self {
        gpu.set_puff(&puff());
        let sand = Vec3::new(1.0, 0.70, 0.42);
        Self {
            dust: gpu.add_emitter(&puffs(1024, 1, sand), true),
            // What feet and wheels stir up: thin, and low over the ground.
            haze: gpu.add_emitter(
                &Emitter {
                    init: thrown(0.25, 1.5, from_to(0.15, 0.6), from_to(0.7, 1.7)),
                    size_over_life: growing(&[(0.0, 0.35), (0.3, 0.9), (1.0, 1.9)]),
                    color_over_life: fading(sand, [(0.0, 0.46), (0.3, 0.26), (1.0, 0.0)]),
                    ..puffs(1024, 4, sand)
                },
                true,
            ),
            grit: gpu.add_emitter(&bits(1024, 2, Vec3::new(0.30, 0.22, 0.14)), false),
            smoke: gpu.add_emitter(&smoke(1024, 3), true),
            flames: gpu.add_emitter(&flames(768, 5), true),
            flash: gpu.add_emitter(&flash(512, 6), true),
            sparks: gpu.add_emitter(&sparks(512, 7), false),
            cloth: gpu.add_emitter(
                &Emitter {
                    init: thrown(0.12, 0.2, from_to(0.4, 1.8), from_to(0.25, 0.6)),
                    accel: Vec3::new(0.2, -1.5, 0.0),
                    size_over_life: growing(&[(0.0, 0.25), (1.0, 0.8)]),
                    ..puffs(256, 8, Vec3::new(0.24, 0.13, 0.09))
                },
                true,
            ),
            embers: Vec::new(),
        }
    }

    /// Nothing of another match smokes on.
    pub fn restart(&mut self) {
        self.embers.clear();
    }

    /// Raises what a tick's events raise, dust behind wheels and feet, and smoke and fire over what
    /// burns.
    pub fn tick(&mut self, gpu: &mut Gpu, world: &World, events: &[Event]) {
        let mut shots = 0;
        for event in events {
            let (at, dust, grit) = match *event {
                Event::Shot {
                    shooter,
                    from,
                    to,
                    hit,
                    heavy,
                    ..
                } => {
                    shots += 1;
                    if shots <= SHOTS {
                        self.fire(gpu, world, (from, to), (shooter.is_some(), hit, heavy));
                    }
                    continue;
                }
                Event::Destroyed(Target::Vehicle(id)) => {
                    let at = world.vehicles[id.index()].at + Vec3::Y * 0.8;
                    self.blaze(gpu, world.tick, at, 1.0);
                    (at, 14, 40)
                }
                Event::Destroyed(Target::Building(id)) => {
                    let building = &world.buildings[id.index()];
                    let at = world.land.above(building.at, 1.0);
                    self.blaze(gpu, world.tick, at, 1.7);
                    (at, 40, 60)
                }
                Event::Placed(id) => {
                    let building = &world.buildings[id.index()];
                    (world.land.above(building.at, 0.3), 10, 0)
                }
                Event::Founded(id) => {
                    let base = &world.bases[id.index()];
                    (world.land.above(base.at, 0.3), 30, 0)
                }
                _ => continue,
            };
            gpu.burst(self.dust, dust, Mat4::from_translation(at));
            gpu.burst(self.grit, grit, Mat4::from_translation(at));
        }
        self.stir(gpu, world);
        self.burn(gpu, world);
    }

    /// A shot: the flash it leaves in, and what it does where it ends.
    fn fire(
        &self,
        gpu: &mut Gpu,
        world: &World,
        (from, to): (Vec3, Vec3),
        (flies, hit, heavy): (bool, bool, bool),
    ) {
        let way = (to - from).normalize_or(Vec3::X);
        if flies {
            let big = if heavy { 1.7 } else { 1.0 };
            let muzzle = muzzle(from, to, heavy);
            let turn = Quat::from_rotation_arc(Vec3::X, way);
            let place = Mat4::from_scale_rotation_translation(Vec3::splat(big), turn, muzzle);
            gpu.burst(self.flash, 4, place);
            // Powder smoke, or the breath of a gun on wheels.
            if heavy {
                gpu.burst(self.haze, 1, Mat4::from_translation(muzzle));
            }
        }
        let back = Mat4::from_translation(to - way * 0.25);
        match met(world, hit, to) {
            Met::Metal => {
                gpu.burst(self.sparks, if heavy { 12 } else { 6 }, back);
                gpu.burst(self.haze, 1, back);
            }
            Met::Body => gpu.burst(self.cloth, 2, back),
            Met::Ground => {
                let ground = world.land.height(Vec2::new(to.x, to.z));
                if to.y < ground + 0.9 || !hit {
                    let place = Mat4::from_translation(to.with_y(ground + 0.1));
                    gpu.burst(self.dust, if heavy { 2 } else { 1 }, place);
                    gpu.burst(self.grit, if heavy { 7 } else { 3 }, place);
                }
            }
        }
    }

    /// Something goes up in flames.
    fn blaze(&mut self, gpu: &mut Gpu, tick: u64, at: Vec3, big: f32) {
        gpu.burst(self.flames, 30, size(at, big));
        gpu.burst(self.smoke, 20, size(at, big));
        gpu.burst(self.sparks, 30, Mat4::from_translation(at));
        self.embers.push((at, big, tick + SMOULDERS));
        if self.embers.len() > 40 {
            self.embers.remove(0);
        }
    }

    /// Dust behind wheels and under quick feet.
    fn stir(&self, gpu: &mut Gpu, world: &World) {
        let seen = |target| world.sees(US, target);
        for vehicle in world.vehicles.iter().filter(|v| !v.gone) {
            let turn = world.tick + u64::from(vehicle.id.0) * 3;
            let fast = vehicle.speed.abs();
            if fast < 1.5 || !turn.is_multiple_of(if fast > 6.0 { 2 } else { 4 }) {
                continue;
            }
            if seen(Target::Vehicle(vehicle.id)) {
                let ahead = heading(vehicle.heading);
                let side = if turn.is_multiple_of(8) { 0.95 } else { -0.95 };
                let off = -ahead * 2.2 * vehicle.speed.signum() + ahead.perp() * side;
                let at = vehicle.at + Vec3::new(off.x, 0.15, off.y);
                gpu.burst(self.haze, 1, size(at, 1.3));
                if fast > 7.0 && turn.is_multiple_of(6) {
                    gpu.burst(self.dust, 1, Mat4::from_translation(at));
                }
            }
        }
        for person in &world.people {
            let turn = world.tick + u64::from(person.id.0) * 7;
            if turn.is_multiple_of(9)
                && person.is_up()
                && person.is_outside()
                && person.velocity.length_squared() > 7.0
                && seen(Target::Person(person.id))
            {
                gpu.burst(self.haze, 1, size(person.at + Vec3::Y * 0.05, 0.6));
            }
        }
    }

    /// Smoke over what is badly damaged, fire where it is worse, and what is left goes on smoking.
    fn burn(&mut self, gpu: &mut Gpu, world: &World) {
        let tick = world.tick;
        let seen = |target| world.sees(US, target);
        for vehicle in world.vehicles.iter().filter(|v| !v.gone) {
            let whole = vehicle.health / vehicle.kind.build().toughness;
            let turn = tick + u64::from(vehicle.id.0) * 3;
            if whole < 0.45 && turn.is_multiple_of(6) && seen(Target::Vehicle(vehicle.id)) {
                let at = vehicle.at + Vec3::Y * 1.6;
                gpu.burst(self.smoke, 1, size(at, 0.8));
                if whole < 0.22 {
                    gpu.burst(self.flames, 2, size(at, 0.6));
                }
            }
        }
        for building in world.buildings.iter().filter(|b| b.is_ready()) {
            let spec = building.kind.spec();
            let whole = building.health / spec.toughness;
            let turn = tick + u64::from(building.id.0) * 7;
            if whole > 0.6 || !turn.is_multiple_of(5) || !seen(Target::Building(building.id)) {
                continue;
            }
            // It burns in a few places, more of them the worse it is.
            for place in 0..1 + ((0.6 - whole) * 6.0) as u32 {
                let mut dice = Dice::new(building.id.0 * 4 + place);
                let half = Vec2::new(spec.half.x, spec.half.z) * 0.8;
                let off = half * Vec2::new(dice.between(-1.0, 1.0), dice.between(-1.0, 1.0));
                let at = building.at + turned(off, building.yaw);
                let at = world.land.above(at, spec.half.y * dice.between(1.1, 1.9));
                gpu.burst(self.smoke, 2, size(at, 1.1));
                if whole < 0.45 {
                    gpu.burst(self.flames, 6, size(at, 0.9));
                }
            }
        }
        self.embers.retain(|(_, _, until)| tick < *until);
        for (i, (at, big, until)) in self.embers.iter().enumerate() {
            let left = (until - tick) as f32 / SMOULDERS as f32;
            let every = 5 + (14.0 * (1.0 - left)) as u64;
            let spot = Vec2::new(at.x, at.z);
            if (tick + i as u64 * 3).is_multiple_of(every)
                && world.known(US, spot) == dustline_sim::Known::Now
            {
                gpu.burst(self.smoke, 1, size(*at, big * (0.4 + 0.6 * left)));
                if left > 0.6 {
                    gpu.burst(self.flames, 2, size(*at, big * 0.7));
                }
            }
        }
    }
}

/// Where the barrel ends that a shot leaves: the simulation has it in the middle of whoever fires.
pub fn muzzle(from: Vec3, to: Vec3, heavy: bool) -> Vec3 {
    let way = (to - from).with_y(0.0).normalize_or(Vec3::X);
    let ahead: f32 = if heavy { 2.0 } else { 1.0 };
    from + way * ahead.min(0.4 * from.distance(to)) + Vec3::Y * if heavy { 0.25 } else { 0.42 }
}
