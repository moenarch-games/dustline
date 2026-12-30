//! What the ground of a match is: where its sand is blown clear to cracked earth, gravel and rock,
//! where the old roads run, where people tread, wheels go and something burnt. Two textures over the
//! whole land say it to the ground's layers ([`super::field::LAYERS`]); wheels and fires go on
//! writing into the second while a match is played.

use dustline_sim::land::{Scenery, heading};
use dustline_sim::{Land, World as Sim};
use noise_kernels::{Permutation, simplex4};
use render_engine::glam::Vec2;
use render_engine::material::{Sampler, TextureData};
use render_engine::wgpu;
use render_engine::world::{TextureId, World};

/// Texels a side of what the land is made of, and of what was done to it.
const LAND: usize = 1024;
const MARKS: usize = 2048;

/// What a texel of the second texture holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    Burnt,
    /// Pressed down by wheels, or oily.
    Track,
    Asphalt,
    /// The lines along the middle of a road.
    Paint,
}

/// Smooth noise looked up in a table that repeats after [`Waves::PERIOD`] of its hills: a million
/// places are asked for a dozen kinds of it.
pub struct Waves(Vec<f32>);

impl Waves {
    const SIDE: usize = 512;
    const PERIOD: f32 = 32.0;

    pub fn new(seed: u64) -> Self {
        let lattice = Permutation::from_seed(seed);
        // A sheet rolled up both ways, so that its edges meet.
        let round = f64::from(Self::PERIOD) / std::f64::consts::TAU;
        let ring: Vec<(f64, f64)> = (0..Self::SIDE)
            .map(|i| {
                let turn = i as f64 / Self::SIDE as f64 * std::f64::consts::TAU;
                (turn.sin() * round, turn.cos() * round)
            })
            .collect();
        let rows = ring.iter().flat_map(|v| ring.iter().map(move |u| (u, v)));
        Self(
            rows.map(|(u, v)| simplex4(&lattice, u.0, u.1, v.0, v.1) as f32)
                .collect(),
        )
    }

    /// About −1..1, with hills and hollows about `size` metres across.
    pub fn at(&self, at: Vec2, size: f32) -> f32 {
        const SCALE: f32 = Waves::SIDE as f32 / Waves::PERIOD;
        // Each size has a part of the table of its own.
        let at = at / size * SCALE + Vec2::new(size * 37.0, size * 91.0);
        let floor = at.floor();
        let (s, t) = (at.x - floor.x, at.y - floor.y);
        let mask = Self::SIDE - 1;
        let (i, j) = (
            floor.x as i32 as usize & mask,
            floor.y as i32 as usize & mask,
        );
        let row = |j: usize| {
            let row = (j & mask) * Self::SIDE;
            let (a, b) = (self.0[row + i], self.0[row + ((i + 1) & mask)]);
            a + (b - a) * s
        };
        let (a, b) = (row(j), row(j + 1));
        a + (b - a) * t
    }
}

fn smooth(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The bed of an old road, as points a few metres apart.
pub struct Road {
    pub points: Vec<Vec2>,
}

/// Half as wide as the old roads were.
pub const HALF_ROAD: f32 = 3.1;

/// Two roads that met at the middle site, where the land is easiest to build on.
fn roads(land: &Land, waves: &Waves) -> Vec<Road> {
    let middle = land
        .places
        .contested
        .iter()
        .map(|(at, _)| *at)
        .min_by(|a, b| a.length().total_cmp(&b.length()))
        .unwrap_or(Vec2::ZERO);
    let half = land.size() / 2.0;
    let lay = |turn: f32| {
        let along = heading(turn);
        let steps = (land.size() * 0.75 / 3.0) as i32;
        let points = (-steps..=steps).map(|i| {
            let way = i as f32 * 3.0;
            let bend = 26.0 * waves.at(Vec2::new(way + turn * 300.0, turn * 90.0), 190.0);
            // Straight where they cross.
            let bend = bend * smooth(12.0, 90.0, way.abs());
            middle + along * way + along.perp() * bend
        });
        Road {
            points: points.filter(|at| at.abs().max_element() < half).collect(),
        }
    };
    let effort = |road: &Road| -> f32 {
        let climbs = road
            .points
            .iter()
            .map(|at| land.gradient(*at, 3.0).length().min(0.8));
        climbs.sum::<f32>() / road.points.len().max(1) as f32
    };
    let mut all: Vec<(f32, f32, Road)> = (0..18)
        .map(|i| {
            let turn = i as f32 * std::f32::consts::PI / 18.0;
            let road = lay(turn);
            (effort(&road), turn, road)
        })
        .collect();
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (_, first, road) = all.remove(0);
    let across = |turn: f32| (turn - first).sin().abs() > 0.75;
    let second = all.iter().position(|(_, turn, _)| across(*turn));
    let mut roads = vec![road];
    roads.extend(second.map(|i| all.remove(i).2));
    roads
}

/// See the module.
pub struct Wear {
    pub land: TextureId,
    pub marks: TextureId,
    size: f32,
    /// What the second texture holds, to be written again in part.
    texels: Vec<[u8; 4]>,
    waves: Waves,
    pub roads: Vec<Road>,
}

fn sheet(side: usize, texels: &[[u8; 4]]) -> TextureData {
    TextureData {
        width: side as u32,
        height: side as u32,
        format: wgpu::TextureFormat::Rgba8Unorm,
        levels: vec![texels.as_flattened().to_vec()],
        sampler: Sampler {
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            ..Sampler::default()
        },
    }
}

fn byte(share: f32) -> u8 {
    (share.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// A place of the land: how steep it is and what else its ground depends on.
struct Lie<'a> {
    sim: &'a Sim,
    waves: &'a Waves,
}

impl Lie<'_> {
    /// Cracked earth, gravel, rock, and trodden ground.
    fn made_of(&self, at: Vec2) -> [u8; 4] {
        let (land, waves) = (&self.sim.land, self.waves);
        let edge = Vec2::splat(land.size() / 2.0 - 2.0);
        let inside = at.clamp(-edge, edge);
        let steep = land.gradient(inside, 2.5).length();
        let (broad, mid, fine) = (waves.at(at, 64.0), waves.at(at, 17.0), waves.at(at, 4.6));
        let grain = waves.at(at, 1.7);
        let ragged = 0.5 * mid + 0.3 * fine + 0.2 * grain;
        // Rock where nothing stays lying, its foot full of gravel.
        let rock = smooth(0.36, 0.60, steep + 0.13 * ragged);
        let scree = smooth(0.15, 0.40, steep + 0.12 * ragged) * (1.0 - rock);
        // Pans where water stood once, on level ground.
        let level = 1.0 - smooth(0.05, 0.16, steep);
        let pan = smooth(0.22, 0.50, broad + 0.30 * mid + 0.16 * fine + 0.10 * grain);
        let bare = waves.at(at + Vec2::new(300.0, 70.0), 38.0);
        let stony = smooth(0.38, 0.72, bare + 0.42 * mid + 0.25 * fine + 0.18 * grain);
        let mut trodden: f32 = 0.0;
        let mut tread = |middle: Vec2, reach: f32, most: f32| {
            let off = at.distance(middle) / reach;
            if off < 1.6 {
                trodden = trodden.max(smooth(1.0, 0.35, off + 0.34 * ragged) * most);
            }
        };
        for (start, site) in &land.places.starts {
            tread(*start, 27.0, 0.95);
            tread(*site, 15.0, 0.95);
        }
        for (site, _) in &land.places.contested {
            tread(*site, 25.0, 1.0);
        }
        [
            byte(pan * level),
            byte(scree.max(0.85 * stony * (1.0 - rock))),
            byte(rock),
            byte(trodden),
        ]
    }
}

impl Wear {
    pub fn new(world: &mut World, sim: &Sim) -> Self {
        let (land, marks) = Self::blank();
        let mut this = Self {
            land: world.add_texture(&sheet(LAND, &land)),
            marks: world.add_texture(&sheet(MARKS, &marks)),
            size: sim.land.size(),
            texels: marks,
            waves: Waves::new(5),
            roads: Vec::new(),
        };
        this.restart(world, sim);
        this
    }

    fn blank() -> (Vec<[u8; 4]>, Vec<[u8; 4]>) {
        (vec![[0; 4]; LAND * LAND], vec![[0; 4]; MARKS * MARKS])
    }

    /// Covers another land from now on.
    pub fn restart(&mut self, world: &mut World, sim: &Sim) {
        self.size = sim.land.size();
        let lie = Lie {
            sim,
            waves: &self.waves,
        };
        let step = self.size / LAND as f32;
        let place = |i: usize| {
            (Vec2::new((i % LAND) as f32, (i / LAND) as f32) + 0.5) * step - self.size / 2.0
        };
        let land: Vec<[u8; 4]> = (0..LAND * LAND).map(|i| lie.made_of(place(i))).collect();
        let side = LAND as u32;
        world.write_texture(self.land, (0, 0), (side, side), land.as_flattened());
        self.texels.fill([0; 4]);
        self.roads = roads(&sim.land, &self.waves);
        self.pave(sim);
        self.wheel(sim);
        self.burn(sim);
        let side = MARKS as u32;
        let whole = self.texels.as_flattened();
        world.write_texture(self.marks, (0, 0), (side, side), whole);
    }

    /// Calls `f` for every texel within `reach` metres of `at`, with where it is, and returns the
    /// rectangle they lie in.
    fn around(
        &mut self,
        at: Vec2,
        reach: f32,
        mut f: impl FnMut(&Waves, Vec2, &mut [u8; 4]),
    ) -> Option<(usize, usize, usize, usize)> {
        let scale = MARKS as f32 / self.size;
        let low = ((at - reach + self.size / 2.0) * scale).floor();
        let high = ((at + reach + self.size / 2.0) * scale).ceil();
        let most = Vec2::splat(MARKS as f32);
        let (low, high) = (low.clamp(Vec2::ZERO, most), high.clamp(Vec2::ZERO, most));
        let (left, top) = (low.x as usize, low.y as usize);
        let (right, bottom) = (high.x as usize, high.y as usize);
        for y in top..bottom {
            for x in left..right {
                let place = (Vec2::new(x as f32, y as f32) + 0.5) / scale - self.size / 2.0;
                f(&self.waves, place, &mut self.texels[y * MARKS + x]);
            }
        }
        (right > left && bottom > top).then_some((left, top, right - left, bottom - top))
    }

    /// The old roads: whole in places, crumbled at the edges, under sand elsewhere.
    fn pave(&mut self, sim: &Sim) {
        for road in std::mem::take(&mut self.roads) {
            let mut along_so_far = 0.0;
            for pair in road.points.windows(2) {
                let (from, to) = (pair[0], pair[1]);
                let along = (to - from).normalize_or(Vec2::X);
                along_so_far += from.distance(to);
                let middle = (from + to) / 2.0;
                let steep = sim.land.gradient(middle, 3.0).length();
                let stands = 1.0 - smooth(0.16, 0.34, steep);
                self.around(middle, HALF_ROAD + 3.0, |waves, at, texel| {
                    let off = at - middle;
                    if off.dot(along).abs() > 2.2 {
                        return;
                    }
                    let aside = off.dot(along.perp()).abs();
                    let crumbs = 0.55 * waves.at(at, 2.6) + 0.35 * waves.at(at, 0.9);
                    let bed = smooth(HALF_ROAD + 0.35, HALF_ROAD - 0.35, aside + crumbs);
                    // Drifts across it, and holes.
                    let drift = waves.at(at, 31.0) + 0.5 * waves.at(at, 9.0) + 0.25 * crumbs;
                    let clear = 1.0 - smooth(-0.05, 0.42, drift);
                    let hole = smooth(0.62, 0.78, waves.at(at + 50.0, 5.0) + 0.2 * crumbs);
                    let share = bed * clear * stands * (1.0 - hole);
                    let slot = Mark::Asphalt as usize;
                    texel[slot] = texel[slot].max(byte(share));
                    let way = along_so_far + off.dot(along);
                    let dash = smooth(1.7, 1.5, ((way / 9.0).fract() * 9.0 - 1.8).abs());
                    let line = smooth(0.22, 0.08, aside) * dash;
                    let worn = smooth(0.75, 0.1, waves.at(at, 3.3) + crumbs * 0.6);
                    texel[Mark::Paint as usize] =
                        texel[Mark::Paint as usize].max(byte(share * line * worn * 0.7));
                    // The dirt beside it, driven on since.
                    let verge = smooth(HALF_ROAD + 2.4, HALF_ROAD, aside + crumbs) * stands;
                    let slot = Mark::Track as usize;
                    texel[slot] = texel[slot].max(byte(0.18 * verge));
                });
            }
            self.roads.push(road);
        }
    }

    /// The ways trucks took from every camp to the sites around it.
    fn wheel(&mut self, sim: &Sim) {
        let places = &sim.land.places;
        let mut ways: Vec<(Vec2, Vec2)> = places.starts.clone();
        for (start, _) in &places.starts {
            for (site, _) in &places.contested {
                if start.distance(*site) < 0.45 * self.size {
                    ways.push((*start, *site));
                }
            }
        }
        for (i, (from, to)) in ways.into_iter().enumerate() {
            let long = from.distance(to);
            let along = (to - from) / long.max(1.0);
            let point = |waves: &Waves, way: f32| {
                let share = smooth(0.0, 25.0, way) * smooth(long, long - 25.0, way);
                let bend = 9.0 * waves.at(Vec2::new(way, i as f32 * 71.0), 48.0)
                    + 1.5 * waves.at(Vec2::new(way, i as f32 * 31.0), 13.0);
                from + along * way + along.perp() * bend * share
            };
            let mut way = 5.0;
            let mut last = point(&self.waves, way);
            while way < long - 3.0 {
                way += 1.0;
                let next = point(&self.waves, way);
                let steep = sim.land.gradient(next, 3.0).length();
                let worn = 0.42 + 0.3 * self.waves.at(next, 23.0);
                let worn = worn * (1.0 - smooth(0.2, 0.4, steep));
                if worn > 0.05 {
                    self.rut(last, next, worn);
                }
                last = next;
            }
        }
    }

    /// Two wheel tracks from one place to the next.
    fn rut(&mut self, from: Vec2, to: Vec2, worn: f32) -> Option<(usize, usize, usize, usize)> {
        let along = (to - from).normalize_or_zero();
        let reach = from.distance(to) / 2.0 + 0.1;
        let middle = (from + to) / 2.0;
        self.around(middle, reach + 1.4, |waves, at, texel| {
            let off = at - middle;
            if off.dot(along).abs() > reach {
                return;
            }
            let aside = (off.dot(along.perp()).abs() - 0.92).abs();
            let press = smooth(0.34, 0.12, aside + 0.05 * waves.at(at, 1.1));
            let slot = Mark::Track as usize;
            texel[slot] = texel[slot].max(byte(press * worn));
        })
    }

    /// Where the hulks burnt out, and ash about the contested sites.
    fn burn(&mut self, sim: &Sim) {
        for (i, obstacle) in sim.land.obstacles.iter().enumerate() {
            match obstacle.kind {
                Scenery::Hulk => {
                    self.scorch(obstacle.at, 4.6);
                }
                Scenery::Ruin if i % 3 == 0 => {
                    self.scorch(obstacle.at + heading(i as f32) * 1.5, 2.6);
                }
                _ => {}
            }
        }
        for (i, (site, _)) in sim.land.places.contested.iter().enumerate() {
            for k in 0..5 {
                let turn = i as f32 + k as f32 * 2.4;
                let away = 5.0 + 3.6 * k as f32;
                self.scorch(*site + heading(turn) * away, 1.6 + 0.7 * (k % 3) as f32);
            }
        }
    }

    fn scorch(&mut self, middle: Vec2, reach: f32) -> Option<(usize, usize, usize, usize)> {
        self.around(middle, reach * 1.5, |waves, at, texel| {
            let ragged = 0.30 * waves.at(at, 2.3) + 0.22 * waves.at(at, 0.8);
            let off = at.distance(middle) / reach + ragged;
            let ash = smooth(1.05, 0.30, off) * 0.95;
            let slot = Mark::Burnt as usize;
            texel[slot] = texel[slot].max(byte(ash));
            let soot = smooth(1.45, 0.7, off) * 0.5;
            let slot = Mark::Track as usize;
            texel[slot] = texel[slot].max(byte(soot));
        })
    }

    fn write(&self, world: &mut World, (left, top, wide, high): (usize, usize, usize, usize)) {
        let rows = (top..top + high).flat_map(|y| {
            let row = y * MARKS + left;
            self.texels[row..row + wide].as_flattened().iter().copied()
        });
        let pixels: Vec<u8> = rows.collect();
        let origin = (left as u32, top as u32);
        world.write_texture(self.marks, origin, (wide as u32, high as u32), &pixels);
    }

    /// A vehicle drove from one place to the next.
    pub fn drive(&mut self, world: &mut World, from: Vec2, to: Vec2) {
        if let Some(part) = self.rut(from, to, 0.62) {
            self.write(world, part);
        }
    }

    /// Something burnt here.
    pub fn char(&mut self, world: &mut World, at: Vec2, reach: f32) {
        if let Some(part) = self.scorch(at, reach) {
            self.write(world, part);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dustline_sim::land::LandSize;

    #[test]
    fn two_old_roads_cross_at_the_middle_site_and_keep_off_the_hills() {
        for seed in 1..6 {
            let land = Land::generate(seed, LandSize::Small, 2);
            let roads = roads(&land, &Waves::new(5));
            assert_eq!(roads.len(), 2);
            let near = |road: &Road| {
                let sites = land.places.contested.iter();
                let mut far = sites.flat_map(|(at, _)| road.points.iter().map(|p| p.distance(*at)));
                far.any(|far| far < 2.0)
            };
            assert!(roads.iter().all(near), "{seed}");
            let climbs = |road: &Road| {
                let steep = road
                    .points
                    .iter()
                    .map(|at| land.gradient(*at, 3.0).length());
                steep.sum::<f32>() / road.points.len() as f32
            };
            assert!(climbs(&roads[0]) < 0.3, "{seed} {}", climbs(&roads[0]));
        }
    }

    #[test]
    fn the_noise_goes_on_over_the_edge_of_its_table() {
        let waves = Waves::new(5);
        for i in 0..400 {
            let at = Vec2::new(i as f32 * 1.7 - 300.0, i as f32 * -2.3);
            let step = waves.at(at, 4.0) - waves.at(at + 0.01, 4.0);
            assert!(step.abs() < 0.05, "{at} {step}");
        }
    }
}
