//! What grows and lies about on the land and is only looked at: dry tufts, thorn, stones, bones and
//! what people threw away. It stands still, so its instances are only touched when somebody looks at
//! its place, or no longer does, or builds there.

use super::field::Field;
use super::wear::{HALF_ROAD, Waves, Wear};
use super::{Eyes, instance, normal};
use crate::dice::Dice;
use dustline_sim::land::{Scenery, bearing, heading};
use dustline_sim::{Land, Target, World as Sim};
use render_engine::glam::{Mat4, Quat, Vec2, Vec3};
use render_engine::world::{Appearance, InstanceId, MaterialId, MeshId, ShadowCasting, World};
use std::collections::HashMap;
use std::f32::consts::TAU;

const GRASS: [&str; 3] = ["grass-1", "grass-2", "grass-3"];
const THORN: [&str; 2] = ["thorn-1", "thorn-2"];
const STONES: [&str; 3] = ["stones-1", "stones-2", "stones-3"];
const REFUSE: [&str; 7] = ["tyre", "sheet", "planks", "rubble", "drum", "pipe", "rag"];
/// Square metres of land to a tuft, and to a few stones, where they may be.
const TUFT: f32 = 20.0;
const STONE: f32 = 70.0;
/// Metres from the camera beyond which a slow renderer leaves it out.
const NEAR: f32 = 95.0;
/// In so many frames every piece is looked after once.
const ROUNDS: usize = 12;

struct Grown {
    piece: &'static str,
    at: Vec2,
    place: Mat4,
    shade: f32,
    drawn: Option<(InstanceId, f32)>,
    /// A building stands on it.
    covered: bool,
}

/// See the module.
#[derive(Default)]
pub struct Growth {
    meshes: HashMap<&'static str, MeshId>,
    all: Vec<Grown>,
    round: usize,
    /// How many buildings there were when it was last looked where they stand.
    buildings: usize,
    /// For a slow renderer: only what is near the camera is there, and casts no shadow.
    reduced: bool,
}

struct Sower<'a> {
    sim: &'a Sim,
    waves: Waves,
    dice: Dice,
    all: Vec<Grown>,
}

impl Sower<'_> {
    fn land(&self) -> &Land {
        &self.sim.land
    }

    fn somewhere(&mut self) -> Vec2 {
        let half = self.land().size() / 2.0 - 3.0;
        Vec2::new(
            self.dice.between(-half, half),
            self.dice.between(-half, half),
        )
    }

    /// Whether nothing stands within `room` of `at`.
    fn is_free(&self, at: Vec2, room: f32) -> bool {
        let clear = |other: Vec2, far: f32| other.distance(at) > far + room;
        let half = self.land().size() / 2.0 - 2.0;
        at.abs().max_element() < half
            && self
                .land()
                .obstacles
                .iter()
                .all(|o| clear(o.at, o.half.x.min(o.half.z)))
            && self.sim.deposits.iter().all(|d| clear(d.at, 2.4))
            && self.sim.bases.iter().all(|base| clear(base.at, 7.0))
    }

    /// How trodden a place is by whoever lives or gathers there.
    fn trodden(&self, at: Vec2) -> f32 {
        let places = &self.land().places;
        let camps = places.starts.iter().map(|(at, _)| (*at, 25.0));
        let sites = places.starts.iter().map(|(_, at)| (*at, 13.0));
        let contested = places.contested.iter().map(|(at, _)| (*at, 22.0));
        camps
            .chain(sites)
            .chain(contested)
            .map(|(middle, reach)| 1.0 - (at.distance(middle) / reach - 0.6).clamp(0.0, 1.0))
            .fold(0.0, f32::max)
    }

    fn lay(&mut self, piece: &'static str, at: Vec2, size: f32, yaw: f32) {
        let land = self.land();
        let lie = Quat::from_rotation_arc(Vec3::Y, normal(land.gradient(at, 1.2)));
        let place = Mat4::from_scale_rotation_translation(
            Vec3::splat(size),
            lie * Quat::from_rotation_y(yaw),
            land.above(at, 0.0),
        );
        let shade = self.dice.between(0.82, 1.12);
        self.all.push(Grown {
            piece,
            at,
            place,
            shade,
            drawn: None,
            covered: false,
        });
    }

    fn turn(&mut self) -> f32 {
        self.dice.between(0.0, TAU)
    }

    fn sow(&mut self, wear: &Wear) {
        let area = self.land().size() * self.land().size();
        let on_road = |at: Vec2| {
            let mut points = wear.roads.iter().flat_map(|road| &road.points);
            points.any(|point| point.distance_squared(at) < (HALF_ROAD + 0.6).powi(2))
        };
        for _ in 0..(area / TUFT) as u32 {
            let at = self.somewhere();
            let steep = self.land().gradient(at, 2.0).length();
            // Together, where the ground holds some water.
            let damp = self.waves.at(at, 34.0) + 0.6 * self.waves.at(at, 9.0) - 1.6 * steep;
            if damp < 0.02 + 0.5 * self.dice.next()
                || self.trodden(at) > 0.45 * self.dice.next()
                || on_road(at) && self.dice.next() < 0.8
                || !self.is_free(at, 0.4)
            {
                continue;
            }
            let share = self.dice.next();
            let piece = if share < 0.88 {
                GRASS[(self.dice.next() * 2.99) as usize]
            } else {
                THORN[(self.dice.next() * 1.99) as usize]
            };
            let (size, yaw) = (self.dice.between(1.1, 2.3), self.turn());
            self.lay(piece, at, size, yaw);
        }
        for _ in 0..(area / STONE) as u32 {
            let at = self.somewhere();
            let steep = self.land().gradient(at, 2.0).length();
            // At the foot of what crumbles.
            let falls = self.waves.at(at, 26.0) + 3.0 * steep;
            if falls < 0.15 + 0.6 * self.dice.next()
                || steep > 0.7
                || self.trodden(at) > 0.6
                || on_road(at)
                || !self.is_free(at, 0.8)
            {
                continue;
            }
            let piece = STONES[(self.dice.next() * 2.99) as usize];
            let (size, yaw) = (self.dice.between(0.8, 1.8), self.turn());
            self.lay(piece, at, size, yaw);
        }
        self.throw_away(&on_road);
        self.line(wear);
    }

    /// Refuse about the sites and ruins, and bones where nobody lives.
    fn throw_away(&mut self, on_road: &impl Fn(Vec2) -> bool) {
        let mut heaps: Vec<(Vec2, f32, u32)> = Vec::new();
        let places = &self.land().places;
        heaps.extend(places.contested.iter().map(|(at, _)| (*at, 30.0, 22)));
        heaps.extend(places.starts.iter().map(|(_, at)| (*at, 14.0, 5)));
        let obstacles = self.land().obstacles.iter();
        let made = obstacles.filter(|o| o.kind != Scenery::Boulder);
        heaps.extend(made.map(|o| (o.at, 5.5, 3)));
        for (middle, reach, count) in heaps {
            for _ in 0..count {
                let away = reach * self.dice.next().sqrt();
                let at = middle + heading(self.turn()) * away;
                if self.is_free(at, 0.9) && !on_road(at) {
                    let piece = REFUSE[(self.dice.next() * 6.99) as usize];
                    let (size, yaw) = (self.dice.between(0.85, 1.15), self.turn());
                    self.lay(piece, at, size, yaw);
                }
            }
        }
        for _ in 0..(self.land().size() / 26.0) as u32 {
            let at = self.somewhere();
            if self.is_free(at, 1.2)
                && self.trodden(at) < 0.1
                && self.land().gradient(at, 2.0).length() < 0.25
            {
                let (size, yaw) = (self.dice.between(0.9, 1.3), self.turn());
                self.lay("bones", at, size, yaw);
            }
        }
    }

    /// The poles that stood beside the old roads, and a sign now and then.
    fn line(&mut self, wear: &Wear) {
        for road in &wear.roads {
            for (i, pair) in road.points.windows(2).enumerate().step_by(11) {
                let along = (pair[1] - pair[0]).normalize_or(Vec2::X);
                let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                let piece = match self.dice.next() {
                    share if share < 0.45 => "pole",
                    share if share < 0.6 => "sign",
                    _ => continue,
                };
                let aside = HALF_ROAD + self.dice.between(1.6, 3.4);
                let at = pair[0] + along.perp() * side * aside;
                if self.is_free(at, 2.6) && self.land().gradient(at, 3.0).length() < 0.3 {
                    let yaw = -bearing(along) + self.dice.between(-0.7, 0.7);
                    self.lay(piece, at, 1.0, yaw);
                }
            }
        }
    }
}

impl Growth {
    pub fn stock(&mut self, world: &mut World, field: &Field, reduced: bool) {
        self.reduced = reduced;
        let kinds = GRASS.iter().chain(&THORN).chain(&STONES).chain(&REFUSE);
        for piece in kinds.copied().chain(["bones", "pole", "sign"]) {
            if let Some(mesh) = field.pieces.get(piece) {
                self.meshes.insert(piece, world.add_mesh(mesh));
            }
        }
    }

    pub fn clear(&mut self, world: &mut World) {
        for grown in self.all.drain(..) {
            if let Some((id, _)) = grown.drawn {
                world.remove_instance(id);
            }
        }
    }

    /// Covers another land from now on; the same land always the same way.
    pub fn sow(&mut self, world: &mut World, sim: &Sim, wear: &Wear) {
        self.clear(world);
        let seed = sim.land.obstacles.iter().fold(9, |seed: u32, o| {
            seed.wrapping_mul(31).wrapping_add(o.at.x.to_bits())
        });
        let mut sower = Sower {
            sim,
            waves: Waves::new(23),
            dice: Dice::new(seed),
            all: Vec::new(),
        };
        sower.sow(wear);
        self.all = sower.all;
        self.buildings = usize::MAX;
        // All of it stands there in the first frame.
        self.round = ROUNDS;
    }

    /// Shows what `eyes` can see of it from `eye`.
    pub fn show(
        &mut self,
        world: &mut World,
        sim: &Sim,
        eyes: Eyes,
        material: MaterialId,
        eye: Vec3,
    ) {
        // Only what is known to stand: a bare place would give a building away.
        let known = |b: &&dustline_sim::Building| {
            !b.gone && eyes.see(sim, Target::Building(b.id)) || eyes.memory(sim, b.id).is_some()
        };
        let standing: Vec<_> = sim.buildings.iter().filter(known).collect();
        if standing.len() != self.buildings {
            self.buildings = standing.len();
            for grown in &mut self.all {
                let mut on = standing.iter();
                grown.covered = on.any(|b| b.footprint().gap(grown.at) < 0.3);
            }
        }
        let first = self.round >= ROUNDS;
        self.round = if first { 0 } else { (self.round + 1) % ROUNDS };
        let (from, step) = if first { (0, 1) } else { (self.round, ROUNDS) };
        for grown in self.all.iter_mut().skip(from).step_by(step) {
            let near = !self.reduced || eye.distance(grown.place.w_axis.truncate()) < NEAR;
            let light = eyes.clear(sim, grown.at);
            let light = light.filter(|_| near && !grown.covered);
            if light == grown.drawn.map(|(_, light)| light) {
                continue;
            }
            let Some(light) = light else {
                if let Some((id, _)) = grown.drawn.take() {
                    world.remove_instance(id);
                }
                continue;
            };
            let Some(mesh) = self.meshes.get(grown.piece) else {
                continue;
            };
            let shown = render_engine::world::Instance {
                shadow: ShadowCasting {
                    sun_cascades: if self.reduced { 0 } else { 2 },
                    ..ShadowCasting::ALL
                },
                appearance: Appearance {
                    tint: Vec3::splat(grown.shade * light),
                    ..Appearance::DEFAULT
                },
                ..instance(*mesh, material, grown.place)
            };
            match &mut grown.drawn {
                Some((id, was)) => {
                    world.set_instance(*id, shown);
                    *was = light;
                }
                None => grown.drawn = Some((world.add_instance(shown), light)),
            }
        }
    }
}
