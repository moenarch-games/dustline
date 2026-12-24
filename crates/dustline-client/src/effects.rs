//! Dust and smoke, from the simulation's events and from what moves and burns.

use crate::game::US;
use crate::gpu::Gpu;
use dustline_sim::land::heading;
use dustline_sim::{Event, Target, World};
use render_engine::glam::{Mat4, Vec2, Vec3, Vec4};
use render_engine::particles::{
    ColorBlend, ColorOverLife, Emitter, Gradient, InitModifier, Orient, ParticleBlend,
    ShapeDimension, Spawner, Value,
};

/// At most so many shots raise dust in a tick.
const SHOTS: usize = 8;

pub struct Effects {
    dust: usize,
    smoke: usize,
    grit: usize,
}

/// A cloud of round puffs that spread and fade; only [`Gpu::burst`] starts them.
fn puffs(capacity: u32, seed: u32, color: Vec3) -> Emitter {
    Emitter {
        capacity,
        spawner: Spawner::once(0.0),
        seed,
        init: vec![
            InitModifier::PositionSphere {
                center: Vec3::ZERO,
                radius: 0.6,
                dimension: ShapeDimension::Volume,
            },
            InitModifier::VelocitySphere {
                center: Vec3::new(0.0, -0.5, 0.0),
                speed: Value::Uniform { min: 0.5, max: 2.6 },
            },
            InitModifier::Lifetime(Value::Uniform { min: 0.9, max: 2.4 }),
        ],
        accel: Vec3::new(0.25, 0.15, 0.0),
        size_over_life: Some(Gradient::new(vec![
            (0.0, Vec2::splat(0.5)),
            (0.25, Vec2::splat(1.5)),
            (1.0, Vec2::splat(3.0)),
        ])),
        color_over_life: Some(ColorOverLife {
            gradient: Gradient::new(vec![
                (0.0, color.extend(0.42)),
                (0.3, color.extend(0.22)),
                (1.0, color.extend(0.0)),
            ]),
            blend: ColorBlend::Overwrite,
        }),
        orient: Orient::CameraPlane,
        texture: None,
        roundness: 1.0,
        depth_fade: 0.6,
        lighting: None,
        fog: false,
        blend: ParticleBlend::Alpha,
        active: false,
        cosmetic: false,
    }
}

/// Chips that fly and fall.
fn chips(capacity: u32, seed: u32) -> Emitter {
    let shade = Vec4::new(0.30, 0.22, 0.14, 1.0);
    Emitter {
        init: vec![
            InitModifier::PositionSphere {
                center: Vec3::ZERO,
                radius: 0.35,
                dimension: ShapeDimension::Volume,
            },
            InitModifier::VelocitySphere {
                center: Vec3::new(0.0, -0.4, 0.0),
                speed: Value::Uniform { min: 2.0, max: 9.0 },
            },
            InitModifier::Lifetime(Value::Uniform { min: 0.5, max: 1.3 }),
        ],
        accel: Vec3::new(0.0, -9.8, 0.0),
        size_over_life: Some(Gradient::new(vec![
            (0.0, Vec2::splat(0.11)),
            (1.0, Vec2::splat(0.06)),
        ])),
        color_over_life: Some(ColorOverLife {
            gradient: Gradient::new(vec![(0.0, shade), (0.8, shade), (1.0, shade.with_w(0.0))]),
            blend: ColorBlend::Overwrite,
        }),
        depth_fade: 0.0,
        ..puffs(capacity, seed, Vec3::ONE)
    }
}

impl Effects {
    pub fn new(gpu: &mut Gpu) -> Self {
        Self {
            dust: gpu.add_emitter(&puffs(1024, 1, Vec3::new(0.52, 0.40, 0.27))),
            smoke: gpu.add_emitter(&Emitter {
                accel: Vec3::new(0.7, 1.5, 0.2),
                ..puffs(1024, 3, Vec3::splat(0.035))
            }),
            grit: gpu.add_emitter(&chips(1024, 2)),
        }
    }

    /// Raises what a tick's events raise, dust behind wheels and smoke over what burns.
    pub fn tick(&self, gpu: &mut Gpu, world: &World, events: &[Event]) {
        let mut shots = 0;
        for event in events {
            let (at, dust, smoke, grit) = match *event {
                Event::Shot { to, .. } => {
                    shots += 1;
                    if shots > SHOTS {
                        continue;
                    }
                    (to, 1, 0, 3)
                }
                Event::Destroyed(Target::Vehicle(id)) => {
                    (world.vehicles[id.index()].at, 14, 24, 40)
                }
                Event::Destroyed(Target::Building(id)) => {
                    let building = &world.buildings[id.index()];
                    (world.land.above(building.at, 1.0), 40, 14, 60)
                }
                Event::Placed(id) => {
                    let building = &world.buildings[id.index()];
                    (world.land.above(building.at, 0.3), 10, 0, 0)
                }
                Event::Founded(id) => {
                    let base = &world.bases[id.index()];
                    (world.land.above(base.at, 0.3), 30, 0, 0)
                }
                _ => continue,
            };
            let place = Mat4::from_translation(at);
            for (emitter, count) in [(self.dust, dust), (self.smoke, smoke), (self.grit, grit)] {
                if count > 0 {
                    gpu.burst(emitter, count, place);
                }
            }
        }
        let seen = |target| world.sees(US, target);
        for vehicle in world
            .vehicles
            .iter()
            .filter(|v| !v.gone && seen(Target::Vehicle(v.id)))
        {
            let turn = world.tick + u64::from(vehicle.id.0) * 3;
            if vehicle.speed.abs() > 3.0 && turn.is_multiple_of(5) {
                let behind = heading(vehicle.heading) * 2.4;
                let at = vehicle.at + Vec3::new(-behind.x, 0.2, -behind.y);
                gpu.burst(self.dust, 1, Mat4::from_translation(at));
            }
            let worn = vehicle.health / vehicle.kind.build().toughness;
            if worn < 0.45 && turn.is_multiple_of(6) {
                gpu.burst(
                    self.smoke,
                    1,
                    Mat4::from_translation(vehicle.at + Vec3::Y * 1.6),
                );
            }
        }
        for building in world.buildings.iter().filter(|b| b.is_ready()) {
            if !seen(Target::Building(building.id)) {
                continue;
            }
            let spec = building.kind.spec();
            let turn = world.tick + u64::from(building.id.0) * 7;
            if building.health < 0.5 * spec.toughness && turn.is_multiple_of(9) {
                let at = world.land.above(building.at, 2.0 * spec.half.y);
                gpu.burst(self.smoke, 1, Mat4::from_translation(at));
            }
        }
    }
}
