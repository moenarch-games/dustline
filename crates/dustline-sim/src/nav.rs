//! Finding ways: a grid of what can be walked and what can be driven, and A* over it.

use glam::Vec2;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

use crate::land::{Land, turned};

/// Side of a cell in metres.
pub const NAV_CELL: f32 = 2.0;

/// Who is looking for a way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mover {
    Foot,
    Wheels,
}

impl Mover {
    /// The room it needs beside it.
    const fn margin(self) -> f32 {
        match self {
            Self::Foot => 0.7,
            Self::Wheels => 2.0,
        }
    }

    /// The steepest ground it takes, rise over run.
    const fn slope(self) -> f32 {
        match self {
            Self::Foot => 0.75,
            Self::Wheels => 0.5,
        }
    }
}

/// An upright box on the map.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Footprint {
    pub at: Vec2,
    pub half: Vec2,
    pub yaw: f32,
}

impl Footprint {
    /// How far `point` is from the box; 0 inside.
    #[must_use]
    pub fn gap(&self, point: Vec2) -> f32 {
        let local = turned(point - self.at, -self.yaw).abs() - self.half;
        local.max(Vec2::ZERO).length()
    }
}

/// How many things block each cell, for people and for vehicles.
#[derive(Clone, Debug)]
pub struct Nav {
    grid: Grid,
    blocked: [Vec<u8>; 2],
    search: Search,
}

#[derive(Clone, Debug)]
struct Search {
    /// The search that last touched a cell, its cost and where it was reached from.
    seen: Vec<u32>,
    cost: Vec<u32>,
    from: Vec<u32>,
    run: u32,
}

const NEIGHBOURS: [(i32, i32, u32); 8] = [
    (1, 0, 10),
    (-1, 0, 10),
    (0, 1, 10),
    (0, -1, 10),
    (1, 1, 14),
    (1, -1, 14),
    (-1, 1, 14),
    (-1, -1, 14),
];

/// The cells: `n` along each side of a square around the origin.
#[derive(Clone, Copy, Debug)]
struct Grid {
    n: usize,
    half: f32,
}

impl Grid {
    fn centre(self, cell: usize) -> Vec2 {
        let place = Vec2::new((cell % self.n) as f32, (cell / self.n) as f32);
        (place + 0.5) * NAV_CELL - Vec2::splat(self.half)
    }

    fn cell_of(self, at: Vec2) -> usize {
        let grid = ((at + Vec2::splat(self.half)) / NAV_CELL)
            .clamp(Vec2::ZERO, Vec2::splat(self.n as f32 - 1.0));
        grid.y as usize * self.n + grid.x as usize
    }
}

impl Nav {
    #[must_use]
    pub fn new(land: &Land) -> Self {
        let n = (land.size() / NAV_CELL) as usize;
        let grid = Grid {
            n,
            half: land.size() / 2.0,
        };
        let blocked = [Mover::Foot, Mover::Wheels].map(|mover| {
            (0..n * n)
                .map(|cell| {
                    let at = grid.centre(cell);
                    let open = land.contains(at, 3.0) && land.slope(at, 1.5) < mover.slope();
                    u8::from(!open)
                })
                .collect()
        });
        let mut nav = Self {
            grid,
            blocked,
            search: Search {
                seen: vec![0; n * n],
                cost: vec![0; n * n],
                from: vec![0; n * n],
                run: 0,
            },
        };
        for obstacle in &land.obstacles {
            nav.block(&Footprint {
                at: obstacle.at,
                half: Vec2::new(obstacle.half.x, obstacle.half.z),
                yaw: obstacle.yaw,
            });
        }
        nav
    }

    fn stamp(&mut self, box_: &Footprint, change: impl Fn(&mut u8)) {
        let (grid, n) = (self.grid, self.grid.n);
        for mover in [Mover::Foot, Mover::Wheels] {
            let reach = box_.half.length() + mover.margin();
            let steps = (reach / NAV_CELL).ceil() as i32;
            let middle = grid.cell_of(box_.at);
            for dy in -steps..=steps {
                for dx in -steps..=steps {
                    let (x, y) = ((middle % n) as i32 + dx, (middle / n) as i32 + dy);
                    if x < 0 || y < 0 || x >= n as i32 || y >= n as i32 {
                        continue;
                    }
                    let cell = y as usize * n + x as usize;
                    if box_.gap(grid.centre(cell)) < mover.margin() {
                        change(&mut self.blocked[mover as usize][cell]);
                    }
                }
            }
        }
    }

    pub fn block(&mut self, footprint: &Footprint) {
        self.stamp(footprint, |count| *count += 1);
    }

    pub fn unblock(&mut self, footprint: &Footprint) {
        self.stamp(footprint, |count| *count -= 1);
    }

    #[must_use]
    pub fn is_open(&self, at: Vec2, mover: Mover) -> bool {
        self.blocked[mover as usize][self.grid.cell_of(at)] == 0
    }

    /// The open cell nearest to `at` (or `at` itself), within 30 m.
    #[must_use]
    pub fn open_near(&self, at: Vec2, mover: Mover) -> Option<Vec2> {
        if self.is_open(at, mover) {
            return Some(at);
        }
        let (grid, n) = (self.grid, self.grid.n);
        let middle = grid.cell_of(at);
        let (cx, cy) = ((middle % n) as i32, (middle / n) as i32);
        let mut best: Option<(f32, Vec2)> = None;
        for ring in 1..15i32 {
            for (dx, dy) in
                (-ring..=ring).flat_map(|a| [(a, -ring), (a, ring), (-ring, a), (ring, a)])
            {
                let (x, y) = (cx + dx, cy + dy);
                if x < 0 || y < 0 || x >= n as i32 || y >= n as i32 {
                    continue;
                }
                let cell = y as usize * n + x as usize;
                if self.blocked[mover as usize][cell] == 0 {
                    let distance = grid.centre(cell).distance_squared(at);
                    if best.is_none_or(|(least, _)| distance < least) {
                        best = Some((distance, grid.centre(cell)));
                    }
                }
            }
            if best.is_some() {
                break;
            }
        }
        best.map(|(_, at)| at)
    }

    /// Whether the straight line from `a` to `b` is open.
    #[must_use]
    pub fn is_straight(&self, a: Vec2, b: Vec2, mover: Mover) -> bool {
        let steps = (a.distance(b) / (NAV_CELL * 0.4)).ceil().max(1.0) as u32;
        (0..=steps).all(|i| self.is_open(a.lerp(b, i as f32 / steps as f32), mover))
    }

    /// The corners of the shortest way from `from` to `to`, `to` (or the nearest open place) last.
    /// `None` if there is no way.
    pub fn way(&mut self, from: Vec2, to: Vec2, mover: Mover) -> Option<Vec<Vec2>> {
        let goal = self.open_near(to, mover)?;
        let start = self.open_near(from, mover)?;
        if self.is_straight(start, goal, mover) {
            return Some(vec![goal]);
        }
        let (grid, n) = (self.grid, self.grid.n);
        let blocked = &self.blocked[mover as usize];
        let Search {
            seen,
            cost,
            from: came,
            run,
        } = &mut self.search;
        *run += 1;
        let run = *run;
        let (first, last) = (grid.cell_of(start), grid.cell_of(goal));
        let (gx, gy) = ((last % n) as i32, (last / n) as i32);
        let ahead = |cell: usize| {
            let dx = ((cell % n) as i32 - gx).unsigned_abs();
            let dy = ((cell / n) as i32 - gy).unsigned_abs();
            10 * dx.max(dy) + 4 * dx.min(dy)
        };
        let mut open = BinaryHeap::new();
        seen[first] = run;
        cost[first] = 0;
        came[first] = first as u32;
        open.push(Reverse((ahead(first), first as u32)));
        let mut found = false;
        while let Some(Reverse((estimate, cell))) = open.pop() {
            let cell = cell as usize;
            if cell == last {
                found = true;
                break;
            }
            if estimate > cost[cell] + ahead(cell) {
                continue;
            }
            let (x, y) = ((cell % n) as i32, (cell / n) as i32);
            for (dx, dy, step) in NEIGHBOURS {
                let (nx, ny) = (x + dx, y + dy);
                if nx < 0 || ny < 0 || nx >= n as i32 || ny >= n as i32 {
                    continue;
                }
                let next = ny as usize * n + nx as usize;
                // No cutting corners.
                if blocked[next] != 0
                    || blocked[y as usize * n + nx as usize] != 0
                    || blocked[ny as usize * n + x as usize] != 0
                {
                    continue;
                }
                let total = cost[cell] + step;
                if seen[next] != run || total < cost[next] {
                    seen[next] = run;
                    cost[next] = total;
                    came[next] = cell as u32;
                    open.push(Reverse((total + ahead(next), next as u32)));
                }
            }
        }
        if !found {
            return None;
        }
        let mut cells = vec![goal];
        let mut cell = last;
        while came[cell] as usize != cell {
            cell = came[cell] as usize;
            cells.push(grid.centre(cell));
        }
        cells.reverse();
        // Pull the string tight.
        let mut way = Vec::new();
        let (mut at, mut i) = (start, 0);
        while i < cells.len() {
            let mut far = i;
            while far + 1 < cells.len() && self.is_straight(at, cells[far + 1], mover) {
                far += 1;
            }
            at = cells[far];
            way.push(at);
            i = far + 1;
        }
        Some(way)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_way_goes_around_what_is_built_and_through_again_when_it_is_gone() {
        let land = Land::generate(1, crate::land::LandSize::Small, 2).flattened();
        let mut nav = Nav::new(&land);
        let wall = Footprint {
            at: Vec2::ZERO,
            half: Vec2::new(1.0, 12.0),
            yaw: 0.0,
        };
        let (from, to) = (Vec2::new(-15.0, 0.0), Vec2::new(15.0, 0.0));
        nav.block(&wall);
        let way = nav.way(from, to, Mover::Foot).unwrap();
        assert!(way.len() > 1 && *way.last().unwrap() == to);
        let mut at = from;
        for corner in &way {
            for i in 0..=20 {
                assert!(wall.gap(at.lerp(*corner, i as f32 / 20.0)) > 0.0);
            }
            at = *corner;
        }
        nav.unblock(&wall);
        assert_eq!(nav.way(from, to, Mover::Foot).unwrap(), [to]);
    }

    #[test]
    fn every_seed_connects_the_bases_and_the_sites() {
        for (size, tribes) in crate::land::tests::setups() {
            for seed in 0..16 {
                let land = Land::generate(seed, size, tribes);
                let mut nav = Nav::new(&land);
                for (base, site) in &land.places.starts {
                    let contested = land.places.contested.iter().map(|(at, _)| at);
                    for to in contested.chain([site]) {
                        for mover in [Mover::Foot, Mover::Wheels] {
                            let way = nav.way(*base, *to, mover);
                            assert!(way.is_some(), "{size:?} {tribes} {seed} {mover:?}: {to}");
                        }
                    }
                }
            }
        }
    }
}
