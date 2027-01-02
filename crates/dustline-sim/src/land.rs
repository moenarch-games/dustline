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

use crate::goods::Stock;
use crate::hash::{Chance, Hasher};

/// Spacing of the height samples in metres.
pub const CELL: f32 = 4.0;
/// How far the walls of the basin reach into the map.
const RIM: f32 = 16.0;
/// Level ground around where a base starts and around a site.
const BASE_CLEARING: f32 = 46.0;
const SITE_CLEARING: f32 = 24.0;
/// How far from the edge the tribes start.
const BASE_MARGIN: f32 = 68.0;
/// Neighbours farther apart than this leave room for a site of each tribe's own beyond the first.
const ROOMY: f32 = 340.0;

/// How large the land is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum LandSize {
    Small,
    Medium,
    Large,
}

impl LandSize {
    pub const ALL: [Self; 3] = [Self::Small, Self::Medium, Self::Large];

    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Small => "Small",
            Self::Medium => "Medium",
            Self::Large => "Large",
        }
    }

    /// The side in metres.
    #[must_use]
    pub const fn metres(self) -> f32 {
        match self {
            Self::Small => 400.0,
            Self::Medium => 520.0,
            Self::Large => 640.0,
        }
    }

    /// The most tribes that have room on it.
    #[must_use]
    pub const fn tribes(self) -> usize {
        match self {
            Self::Small => 3,
            Self::Medium => 4,
            Self::Large => 5,
        }
    }
}

/// What a site is and so what it is worth.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SiteKind {
    /// Beside a tribe's first camp: enough to begin with.
    Home,
    /// Where the old roads met: the richest, as far from one tribe as from the other.
    Crossroads,
    Scrapyard,
    Depot,
    Spring,
    /// A small one nearer to one tribe than to the others.
    Outpost,
}

impl SiteKind {
    /// What the tribes call it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Home => "home site",
            Self::Crossroads => "crossroads",
            Self::Scrapyard => "scrapyard",
            Self::Depot => "fuel depot",
            Self::Spring => "spring",
            Self::Outpost => "old outpost",
        }
    }

    /// What lies there at first. Every contested one has scrap and fuel, so that no border is
    /// worthless; each has more of one thing.
    #[must_use]
    pub const fn stock(self) -> Stock {
        match self {
            Self::Home => Stock::new(230.0, 0.0, 60.0, 240.0),
            Self::Crossroads => Stock::new(500.0, 160.0, 480.0, 1360.0),
            Self::Scrapyard => Stock::new(160.0, 0.0, 200.0, 1020.0),
            Self::Depot => Stock::new(160.0, 60.0, 620.0, 680.0),
            Self::Spring => Stock::new(780.0, 220.0, 200.0, 680.0),
            Self::Outpost => Stock::new(160.0, 60.0, 170.0, 510.0),
        }
    }
}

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
    /// The sites the tribes fight over.
    pub contested: Vec<(Vec2, SiteKind)>,
    /// Which contested sites lie at whose door, by their numbers: the ways kept open.
    ways: Vec<(usize, usize)>,
}

impl Places {
    /// The tribes start on a ring, each as far from the next, with a site of its own beside it.
    /// Between any two neighbours lies one both want, in the middle one everybody wants, and
    /// where there is room each tribe has another within its reach.
    fn generate(chance: &mut Chance, size: f32, tribes: usize) -> Self {
        use std::f32::consts::{FRAC_PI_2, TAU};
        let ring = size / 2.0 - BASE_MARGIN;
        let edge = Vec2::splat(size / 2.0 - 32.0);
        let first = chance.between(0.0, TAU);
        let step = TAU / tribes as f32;
        let mut sides = Vec::new();
        let starts: Vec<(Vec2, Vec2)> = (0..tribes)
            .map(|i| {
                let angle = first + step * i as f32;
                let base = heading(angle) * ring;
                // The near site lies on the outer side or beside the base, not towards the enemy.
                let side = if chance.unit() < 0.5 { -1.0 } else { 1.0 };
                sides.push(side);
                let aside = side * chance.between(1.1, 1.9);
                let site = base + turned(heading(angle), aside) * chance.between(43.0, 49.0);
                (base, site.clamp(-edge, edge))
            })
            .collect();
        let mut contested = Vec::new();
        let mut ways = Vec::new();
        let neighbours = 2.0 * ring * libm::sinf(step / 2.0);
        if tribes == 2 {
            // As far from one tribe as from the other; a second one across where there is room.
            let side = if chance.unit() < 0.5 { -1.0 } else { 1.0 };
            let across = turned(heading(first), FRAC_PI_2) * side;
            contested.push((across * chance.between(20.0, 58.0), SiteKind::Crossroads));
            if neighbours > crate::knob::knob("roomy", ROOMY) {
                let away = chance.between(0.45, 0.6) * ring;
                contested.push((-across * away, SiteKind::Depot));
            }
            ways = (0..contested.len())
                .flat_map(|site| [(0, site), (1, site)])
                .collect();
        } else {
            let kinds = [SiteKind::Scrapyard, SiteKind::Depot, SiteKind::Spring];
            let turn = chance.below(kinds.len());
            for i in 0..tribes {
                let angle = first + step * (i as f32 + 0.5) + chance.between(-0.05, 0.05);
                let away = ring * chance.between(0.72, 0.84);
                ways.extend([(i, i), ((i + 1) % tribes, i)]);
                contested.push((heading(angle) * away, kinds[(turn + i) % kinds.len()]));
            }
            ways.extend((0..tribes).map(|i| (i, tribes)));
            let off = heading(chance.between(0.0, TAU)) * chance.between(0.0, 0.05 * ring);
            contested.push((off, SiteKind::Crossroads));
        }
        if neighbours > crate::knob::knob("oldposts", ROOMY) {
            for (i, (base, _)) in starts.iter().enumerate() {
                // On the side of the camp that its first site leaves free.
                let aside = -sides[i] * chance.between(2.0, 2.2);
                let out = heading(first + step * i as f32);
                let at = *base + turned(out, aside) * chance.between(92.0, 104.0);
                ways.push((i, contested.len()));
                contested.push((at.clamp(-edge, edge), SiteKind::Outpost));
            }
        }
        Self {
            starts,
            contested,
            ways,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Land {
    size: f32,
    side: usize,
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
    /// The land of `seed` for `tribes` tribes, of whom there are at least two.
    #[must_use]
    pub fn generate(seed: u64, size: LandSize, tribes: usize) -> Self {
        let tribes = tribes.clamp(2, size.tribes());
        let metres = match size {
            LandSize::Small => crate::knob::knob("small", 400.0),
            _ => size.metres(),
        };
        let side = (metres / CELL) as usize + 1;
        let mut chance = Chance::new(seed, 1);
        let places = Places::generate(&mut chance, metres, tribes);

        let swell = Permutation::from_seed(seed ^ 0x51);
        let table = Permutation::from_seed(seed ^ 0x7ab1e);
        let mut land = Self {
            size: metres,
            side,
            heights: Vec::with_capacity(side * side),
            obstacles: Vec::new(),
            places,
        };
        for row in 0..side {
            for column in 0..side {
                let at = land.sample_position(column, row);
                let height = height_at(at, metres, &land.places, &swell, &table);
                land.heights.push(height);
            }
        }
        land.scatter(&mut chance);
        land
    }

    /// The same without hills and scenery, for tests that need nothing in the way.
    #[must_use]
    pub fn flattened(self) -> Self {
        Self {
            heights: vec![0.0; self.heights.len()],
            obstacles: Vec::new(),
            ..self
        }
    }

    /// The side in metres; the middle of the land is the origin.
    #[must_use]
    pub fn size(&self) -> f32 {
        self.size
    }

    /// Height samples along one side.
    #[must_use]
    pub fn side(&self) -> usize {
        self.side
    }

    /// Where the sample in `column` and `row` lies.
    #[must_use]
    pub fn sample_position(&self, column: usize, row: usize) -> Vec2 {
        Vec2::new(column as f32, row as f32) * CELL - Vec2::splat(self.size / 2.0)
    }

    fn scatter(&mut self, chance: &mut Chance) {
        // Ruins around the contested sites: cover for whoever holds them.
        let contested = self.places.contested.clone();
        for (site, i) in contested
            .iter()
            .flat_map(|(at, _)| (0..7).map(move |i| (*at, i)))
        {
            let angle = i as f32 * std::f32::consts::TAU / 7.0 + chance.between(-0.25, 0.25);
            let at = site + heading(angle) * chance.between(21.0, 27.0);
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
        let edge = self.size / 2.0 - RIM - 6.0;
        let share = self.size / LandSize::Small.metres();
        for _ in 0..(170.0 * share * share) as u32 {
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
            .chain(self.places.contested.iter().map(|(at, _)| *at))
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
        self.heights[row * self.side + column]
    }

    /// Whether `at` lies on the map, at least `margin` metres from its edge.
    #[must_use]
    pub fn contains(&self, at: Vec2, margin: f32) -> bool {
        at.abs().max_element() <= self.size / 2.0 - margin
    }

    /// The ground's height at `at`, on the triangles physics-engine collides with.
    #[must_use]
    pub fn height(&self, at: Vec2) -> f32 {
        let grid = ((at + Vec2::splat(self.size / 2.0)) / CELL)
            .clamp(Vec2::ZERO, Vec2::splat((self.side - 1) as f32));
        let column = (grid.x as usize).min(self.side - 2);
        let row = (grid.y as usize).min(self.side - 2);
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
        while t < 4.0 * self.size {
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
                return self.contains(at, 0.0).then_some(at);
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

fn height_at(
    at: Vec2,
    size: f32,
    places: &Places,
    swell: &Permutation,
    table: &Permutation,
) -> f32 {
    let noise = |lattice: &Permutation, wavelength: f32| {
        let p = at / wavelength;
        simplex2(lattice, f64::from(p.x), f64::from(p.y)) as f32
    };
    // Long dunes, and ripples on them.
    let dunes = 2.6 * noise(swell, 120.0) + 0.7 * noise(swell, 31.0);
    // Tables of rock with steep sides, never near a place or on the ways between them.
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
    for (site, _) in &places.contested {
        clear(*site, SITE_CLEARING + 4.0);
    }
    for (tribe, site) in &places.ways {
        let base = places.starts[*tribe].0;
        let way = places.contested[*site].0 - base;
        let along = ((at - base).dot(way) / way.length_squared()).clamp(0.0, 1.0);
        open = open.min(smooth(9.0, 24.0, at.distance(base + way * along)));
    }
    let mass = noise(table, 74.0) + 0.3 * noise(table, 27.0);
    let tables = 11.0 * smooth(0.40, 0.56, mass * open) + 4.0 * smooth(0.72, 0.84, mass * open);
    // The rim closes the basin.
    let inward = size / 2.0 - at.abs().max_element();
    let rim = 17.0 * (1.0 - smooth(3.0, RIM, inward + 3.0 * noise(table, 40.0)));
    (dunes * (1.0 - 0.85 * level) + tables + rim).max(-8.0)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn duel(seed: u64) -> Land {
        Land::generate(seed, LandSize::Small, 2)
    }

    #[test]
    fn a_seed_fixes_the_land() {
        let hash = |land: Land| {
            let mut hasher = Hasher::default();
            land.hash_into(&mut hasher);
            hasher.finish()
        };
        assert_eq!(hash(duel(5)), hash(duel(5)));
        assert_ne!(hash(duel(5)), hash(duel(6)));
        assert_ne!(hash(duel(5)), hash(Land::generate(5, LandSize::Medium, 2)));
    }

    #[test]
    fn bases_and_sites_lie_on_level_ground_with_room() {
        for (size, tribes) in setups() {
            for seed in 0..6 {
                let land = Land::generate(seed, size, tribes);
                let what = format!("{size:?} for {tribes}, seed {seed}");
                let places = &land.places;
                assert_eq!(places.starts.len(), tribes);
                for (i, (base, site)) in places.starts.iter().enumerate() {
                    assert!(land.slope(*base, 8.0) < 0.12, "{what}");
                    assert!(land.slope(*site, 6.0) < 0.2, "{what}");
                    assert!(land.contains(*site, 24.0), "{what}: {site}");
                    for (other, _) in &places.starts[i + 1..] {
                        assert!(base.distance(*other) > 180.0, "{what}");
                    }
                }
                let sites = places.starts.iter().map(|(_, site)| *site);
                let sites: Vec<Vec2> = sites
                    .chain(places.contested.iter().map(|(at, _)| *at))
                    .collect();
                for (i, site) in sites.iter().enumerate() {
                    for other in &sites[i + 1..] {
                        let apart = site.distance(*other);
                        assert!(apart > 48.0, "{what}: {site} {other} {apart}");
                    }
                    for (base, _) in places.starts.iter().filter(|_| i >= tribes) {
                        assert!(base.distance(*site) > 85.0, "{what}: {site}");
                    }
                }
                let side = land.side();
                let steep = (0..side * side)
                    .filter(|i| land.slope(land.sample_position(i % side, i / side), 2.0) > 0.9)
                    .count();
                assert!(steep > 200, "{what}: no cliffs ({steep})");
            }
        }
    }

    pub(crate) fn setups() -> Vec<(LandSize, usize)> {
        let all = LandSize::ALL.into_iter();
        all.flat_map(|size| (2..=size.tribes()).map(move |tribes| (size, tribes)))
            .collect()
    }

    /// Nobody starts much closer to what everybody wants than the others.
    #[test]
    fn the_contested_sites_are_shared_out_fairly() {
        for (size, tribes) in setups() {
            for seed in 0..12 {
                let places = Land::generate(seed, size, tribes).places;
                let worth = |base: Vec2| -> f32 {
                    let near =
                        |(at, kind): &(Vec2, SiteKind)| kind.stock().total() / base.distance(*at);
                    places.contested.iter().map(near).sum()
                };
                let worths: Vec<f32> = places.starts.iter().map(|(at, _)| worth(*at)).collect();
                let least = worths.iter().copied().fold(f32::INFINITY, f32::min);
                let most = worths.iter().copied().fold(0.0, f32::max);
                assert!(most < 1.25 * least, "{size:?} {tribes} {seed}: {worths:?}");
            }
        }
    }

    #[test]
    fn a_ray_meets_the_ground_it_points_at() {
        let land = duel(5);
        let aim = Vec2::new(30.0, -50.0);
        let eye = Vec3::new(0.0, 90.0, 0.0);
        let hit = land.cast(eye, (land.above(aim, 0.0) - eye).normalize());
        assert!(hit.unwrap().distance(aim) < 0.2, "{hit:?}");
        assert!(land.cast(eye, Vec3::Y).is_none());
    }
}
