//! The wasteland of one match: a square heightfield, the rocks and ruins on it, and the places
//! the tribes fight over.
//!
//! [`Land`] is the only thing the rest of the game knows about the terrain. It comes from
//! rust-kernels' noise, which is plain arithmetic and so the same on every platform; worldgen's
//! regional relief differs between native and `wasm32` for some seeds (worldgen#298).
//!
//! Positions on the map are metres: `x` east, `y` south (the world's z). Heights go up.

use glam::{Vec2, Vec3};
use noise_kernels::{Permutation, simplex2};
use serde::{Deserialize, Serialize};

use crate::hash::{Chance, Hasher};

/// The map's side in metres; the map's centre is the origin.
pub const MAP_SIZE: f32 = 400.0;
/// Spacing of the height samples in metres.
pub const CELL: f32 = 4.0;
/// Samples along one side.
pub const SIDE: usize = (MAP_SIZE / CELL) as usize + 1;
/// How far the walls of the basin reach into the map.
const RIM: f32 = 16.0;
/// Level ground around where a base starts and around a site.
const BASE_CLEARING: f32 = 46.0;
const SITE_CLEARING: f32 = 24.0;
/// How far from the middle the tribes start.
const BASE_DISTANCE: f32 = 132.0;

/// What stands on the land for good and stops people, vehicles and shots.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Scenery {
    Boulder,
    /// A broken wall of what was here before.
    Ruin,
    /// The hull of a dead machine.
    Hulk,
}

/// One piece of scenery as an upright box.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Obstacle {
    pub kind: Scenery,
    pub at: Vec2,
    pub half: Vec3,
    pub yaw: f32,
}

impl Obstacle {
    /// The radius of the circle around it.
    #[must_use]
    pub fn reach(&self) -> f32 {
        Vec2::new(self.half.x, self.half.z).length()
    }
}

/// Where the match's places are.
#[derive(Clone, Debug, PartialEq)]
pub struct Places {
    /// Where each tribe starts, and the site beside it.
    pub starts: Vec<(Vec2, Vec2)>,
    /// The rich site both tribes want.
    pub far_site: Vec2,
}

#[derive(Clone, Debug)]
pub struct Land {
    heights: Vec<f32>,
    pub obstacles: Vec<Obstacle>,
    pub places: Places,
}

/// The unit vector at `angle` radians from x towards y.
#[must_use]
pub fn heading(angle: f32) -> Vec2 {
    let (sin, cos) = libm::sincosf(angle);
    Vec2::new(cos, sin)
}

/// `v` turned by `angle` radians from x towards y.
#[must_use]
pub fn turned(v: Vec2, angle: f32) -> Vec2 {
    heading(angle).rotate(v)
}

/// The angle of `v` from x towards y.
#[must_use]
pub fn bearing(v: Vec2) -> f32 {
    libm::atan2f(v.y, v.x)
}

/// The angle `angle` within half a turn of 0.
#[must_use]
pub fn half_turn(angle: f32) -> f32 {
    let turn = std::f32::consts::TAU;
    angle - (angle / turn).round() * turn
}

fn smooth(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Land {
    /// The land of `seed` for two tribes.
    #[must_use]
    pub fn generate(seed: u64) -> Self {
        let mut chance = Chance::new(seed, 1);
        let angle = chance.between(0.0, std::f32::consts::TAU);
        let starts = [angle, angle + std::f32::consts::PI]
            .map(|angle| {
                let base = heading(angle) * BASE_DISTANCE;
                // The near site lies on the outer side or beside the base, not towards the enemy.
                let side = if chance.unit() < 0.5 { -1.0 } else { 1.0 };
                let aside = side * chance.between(1.1, 1.9);
                let site = base + turned(heading(angle), aside) * chance.between(43.0, 49.0);
                (base, site.clamp(Vec2::splat(-168.0), Vec2::splat(168.0)))
            })
            .to_vec();
        // As far from one tribe as from the other.
        let side = if chance.unit() < 0.5 { -1.0 } else { 1.0 };
        let far_site =
            turned(heading(angle), std::f32::consts::FRAC_PI_2) * side * chance.between(20.0, 58.0);
        let places = Places { starts, far_site };

        let swell = Permutation::from_seed(seed ^ 0x51);
        let table = Permutation::from_seed(seed ^ 0x7ab1e);
        let mut heights = Vec::with_capacity(SIDE * SIDE);
        for row in 0..SIDE {
            for column in 0..SIDE {
                heights.push(height_at(
                    sample_position(column, row),
                    &places,
                    &swell,
                    &table,
                ));
            }
        }
        let mut land = Self {
            heights,
            obstacles: Vec::new(),
            places,
        };
        land.scatter(&mut chance);
        land
    }

    /// Level land without scenery, for tests that need nothing in the way.
    #[must_use]
    pub fn flat(places: Places) -> Self {
        Self {
            heights: vec![0.0; SIDE * SIDE],
            obstacles: Vec::new(),
            places,
        }
    }

    fn scatter(&mut self, chance: &mut Chance) {
        // Ruins around the far site: cover for whoever holds it.
        for i in 0..7 {
            let angle = i as f32 * std::f32::consts::TAU / 7.0 + chance.between(-0.25, 0.25);
            let at = self.places.far_site + heading(angle) * chance.between(21.0, 27.0);
            let kind = if i % 3 == 2 {
                Scenery::Hulk
            } else {
                Scenery::Ruin
            };
            let half = match kind {
                Scenery::Hulk => Vec3::new(3.4, 1.3, 1.5),
                _ => Vec3::new(chance.between(2.0, 3.6), chance.between(1.0, 2.2), 0.35),
            };
            let yaw = angle + std::f32::consts::FRAC_PI_2 + chance.between(-0.4, 0.4);
            self.put(kind, at, half, yaw);
        }
        let edge = MAP_SIZE / 2.0 - RIM - 6.0;
        for _ in 0..170 {
            let at = Vec2::new(chance.between(-edge, edge), chance.between(-edge, edge));
            let size = chance.between(0.7, 2.6);
            let kind = if chance.unit() < 0.1 {
                Scenery::Hulk
            } else {
                Scenery::Boulder
            };
            let half = match kind {
                Scenery::Hulk => Vec3::new(3.4, 1.3, 1.5),
                _ => Vec3::new(size, size * chance.between(0.6, 1.0), size * 0.85),
            };
            let yaw = chance.between(0.0, std::f32::consts::TAU);
            if self.clearance(at) > half.length() + 3.0 && self.slope(at, 3.0) < 0.35 {
                self.put(kind, at, half, yaw);
            }
        }
    }

    /// How far `at` is from the clearings.
    fn clearance(&self, at: Vec2) -> f32 {
        let sites = self.places.starts.iter().map(|(_, site)| *site);
        let bases = self
            .places
            .starts
            .iter()
            .map(|(base, _)| at.distance(*base) - BASE_CLEARING);
        sites
            .chain([self.places.far_site])
            .map(|site| at.distance(site) - SITE_CLEARING)
            .chain(bases)
            .fold(f32::INFINITY, f32::min)
    }

    fn put(&mut self, kind: Scenery, at: Vec2, half: Vec3, yaw: f32) {
        // Two pieces never leave a gap somebody gets stuck in.
        let reach = Vec2::new(half.x, half.z).length();
        let free = |other: &Obstacle| other.at.distance(at) > other.reach() + reach + 3.5;
        if self.obstacles.iter().all(free) {
            self.obstacles.push(Obstacle {
                kind,
                at,
                half,
                yaw,
            });
        }
    }

    /// The height samples, row by row.
    #[must_use]
    pub fn samples(&self) -> &[f32] {
        &self.heights
    }

    #[must_use]
    pub fn sample(&self, column: usize, row: usize) -> f32 {
        self.heights[row * SIDE + column]
    }

    /// Whether `at` lies on the map, at least `margin` metres from its edge.
    #[must_use]
    pub fn contains(at: Vec2, margin: f32) -> bool {
        at.abs().max_element() <= MAP_SIZE / 2.0 - margin
    }

    /// The ground's height at `at`, on the triangles physics-engine collides with.
    #[must_use]
    pub fn height(&self, at: Vec2) -> f32 {
        let grid = ((at + Vec2::splat(MAP_SIZE / 2.0)) / CELL)
            .clamp(Vec2::ZERO, Vec2::splat((SIDE - 1) as f32));
        let column = (grid.x as usize).min(SIDE - 2);
        let row = (grid.y as usize).min(SIDE - 2);
        let (u, v) = (grid.x - column as f32, grid.y - row as f32);
        let [a, b, c, d] = [(0, 0), (1, 0), (0, 1), (1, 1)]
            .map(|(right, down)| self.sample(column + right, row + down));
        if u + v <= 1.0 {
            a + (b - a) * u + (c - a) * v
        } else {
            d + (c - d) * (1.0 - u) + (b - d) * (1.0 - v)
        }
    }

    /// The place `at` on the ground, `up` metres above it.
    #[must_use]
    pub fn above(&self, at: Vec2, up: f32) -> Vec3 {
        Vec3::new(at.x, self.height(at) + up, at.y)
    }

    /// The rise over run around `at`, measured across `reach` metres each way.
    #[must_use]
    pub fn slope(&self, at: Vec2, reach: f32) -> f32 {
        self.gradient(at, reach).length()
    }

    /// Which way the ground rises at `at`, and how steeply.
    #[must_use]
    pub fn gradient(&self, at: Vec2, reach: f32) -> Vec2 {
        let along = |axis: Vec2| {
            (self.height(at + axis * reach) - self.height(at - axis * reach)) / (2.0 * reach)
        };
        Vec2::new(along(Vec2::X), along(Vec2::Y))
    }

    /// Where the ray from `origin` along the unit vector `direction` first meets the ground.
    #[must_use]
    pub fn cast(&self, origin: Vec3, direction: Vec3) -> Option<Vec2> {
        let below = |t: f32| {
            let at = origin + direction * t;
            at.y < self.height(Vec2::new(at.x, at.z))
        };
        let (mut near, mut t) = (0.0, 0.0);
        while t < 4.0 * MAP_SIZE {
            if below(t) {
                for _ in 0..20 {
                    let middle = 0.5 * (near + t);
                    if below(middle) {
                        t = middle;
                    } else {
                        near = middle;
                    }
                }
                let at = origin + direction * t;
                let at = Vec2::new(at.x, at.z);
                return Self::contains(at, 0.0).then_some(at);
            }
            near = t;
            t += 0.8;
        }
        None
    }

    /// The hash of every height and obstacle.
    pub fn hash_into(&self, hasher: &mut Hasher) {
        self.heights.iter().for_each(|height| hasher.real(*height));
        for obstacle in &self.obstacles {
            hasher.point(obstacle.at);
            hasher.real(obstacle.yaw);
        }
    }
}

/// Where the sample in `column` and `row` lies.
#[must_use]
pub fn sample_position(column: usize, row: usize) -> Vec2 {
    Vec2::new(column as f32, row as f32) * CELL - Vec2::splat(MAP_SIZE / 2.0)
}

fn height_at(at: Vec2, places: &Places, swell: &Permutation, table: &Permutation) -> f32 {
    let noise = |lattice: &Permutation, wavelength: f32| {
        let p = at / wavelength;
        simplex2(lattice, f64::from(p.x), f64::from(p.y)) as f32
    };
    // Long dunes, and ripples on them.
    let dunes = 2.6 * noise(swell, 120.0) + 0.7 * noise(swell, 31.0);
    // Tables of rock with steep sides, never near a place or between the bases and the far site.
    let mut open = 1.0f32;
    let mut level = 0.0f32;
    let mut clear = |centre: Vec2, radius: f32| {
        let distance = at.distance(centre);
        open = open.min(smooth(radius, radius + 22.0, distance));
        level = level.max(1.0 - smooth(radius - 14.0, radius + 14.0, distance));
    };
    for (base, site) in &places.starts {
        clear(*base, BASE_CLEARING);
        clear(*site, SITE_CLEARING);
    }
    clear(places.far_site, SITE_CLEARING + 4.0);
    for (base, _) in &places.starts {
        let way = places.far_site - *base;
        let along = ((at - *base).dot(way) / way.length_squared()).clamp(0.0, 1.0);
        open = open.min(smooth(9.0, 24.0, at.distance(*base + way * along)));
    }
    let mass = noise(table, 74.0) + 0.3 * noise(table, 27.0);
    let tables = 11.0 * smooth(0.40, 0.56, mass * open) + 4.0 * smooth(0.72, 0.84, mass * open);
    // The rim closes the basin.
    let inward = MAP_SIZE / 2.0 - at.abs().max_element();
    let rim = 17.0 * (1.0 - smooth(3.0, RIM, inward + 3.0 * noise(table, 40.0)));
    (dunes * (1.0 - 0.85 * level) + tables + rim).max(-8.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_seed_fixes_the_land() {
        let hash = |seed| {
            let mut hasher = Hasher::default();
            Land::generate(seed).hash_into(&mut hasher);
            hasher.finish()
        };
        assert_eq!(hash(5), hash(5));
        assert_ne!(hash(5), hash(6));
    }

    #[test]
    fn bases_and_sites_lie_on_level_ground_with_room() {
        for seed in 0..12 {
            let land = Land::generate(seed);
            for (base, site) in &land.places.starts {
                assert!(land.slope(*base, 8.0) < 0.12, "{seed}");
                assert!(land.slope(*site, 6.0) < 0.2, "{seed}");
                assert!(Land::contains(*site, 24.0), "{seed}: {site}");
                let away = base.distance(land.places.far_site);
                assert!(away > 110.0, "{seed}: {away}");
            }
            let steep = (0..SIDE * SIDE)
                .filter(|i| land.slope(sample_position(i % SIDE, i / SIDE), 2.0) > 0.9)
                .count();
            assert!(steep > 200, "{seed}: no cliffs ({steep})");
        }
    }

    #[test]
    fn a_ray_meets_the_ground_it_points_at() {
        let land = Land::generate(5);
        let aim = Vec2::new(30.0, -50.0);
        let eye = Vec3::new(0.0, 90.0, 0.0);
        let hit = land.cast(eye, (land.above(aim, 0.0) - eye).normalize());
        assert!(hit.unwrap().distance(aim) < 0.2, "{hit:?}");
        assert!(land.cast(eye, Vec3::Y).is_none());
    }
}
