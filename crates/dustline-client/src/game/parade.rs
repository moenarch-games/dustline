//! All five peoples side by side, for a picture that shows what tells them apart. Nobody plays such
//! a match: it only moves what a match on the large land already has.

use super::Game;
use dustline_sim::land::bearing;
use dustline_sim::{BuildingKind, TribeId, World};
use render_engine::glam::Vec2;

/// Metres from one camp to the next.
const APART: f32 = 21.0;

/// The most level place for five camps in a row.
fn level_place(world: &World) -> Vec2 {
    let uneven = |at: Vec2| {
        let spots = (-10..=10).flat_map(|x| [-8.0, 8.0].map(|y| Vec2::new(x as f32 * 5.0, y)));
        let clear = |b: &dustline_sim::Building| b.at.distance(at) > 90.0;
        let steep: f32 = spots
            .map(|off| world.land.gradient(at + off, 2.0).length())
            .sum();
        let sites = world.deposits.iter().filter(|d| d.at.distance(at) < 70.0);
        let within = |o: &&dustline_sim::land::Obstacle| {
            (o.at - at).abs().cmplt(Vec2::new(58.0, 24.0)).all()
        };
        let rocks = world.land.obstacles.iter().filter(within);
        steep
            + sites.count() as f32 * 10.0
            + rocks.count() as f32 * 0.5
            + if world.buildings.iter().all(clear) {
                0.0
            } else {
                1e6
            }
    };
    let places =
        (-10..=10).flat_map(|x| (-10..=10).map(move |y| Vec2::new(x as f32, y as f32) * 20.0));
    places
        .min_by(|a, b| uneven(*a).total_cmp(&uneven(*b)))
        .unwrap_or(Vec2::ZERO)
}

fn line_up(world: &mut World) -> Vec2 {
    let middle = level_place(world);
    for i in 0..world.tribes.len() {
        let tribe = TribeId(i as u32);
        let clan = world.clan(tribe);
        let at = middle + Vec2::new((i as f32 - 2.0) * APART, -4.0);
        let camp = world
            .buildings
            .iter()
            .position(|b| b.tribe == tribe && b.kind == BuildingKind::Camp);
        let Some(camp) = camp else { continue };
        world.buildings[camp].at = at;
        world.buildings[camp].yaw = -0.5;
        let beside = at + Vec2::new(-4.5, 13.0);
        if let Some(kind) = clan.own_building() {
            let mut own = world.buildings[camp].clone();
            own.id = dustline_sim::BuildingId(world.buildings.len() as u32);
            (own.kind, own.at) = (kind, beside);
            own.health = kind.spec().toughness;
            world.buildings.push(own);
        }
        let vehicles = world.vehicles.iter_mut().filter(|v| v.tribe == tribe);
        for (n, vehicle) in vehicles.enumerate() {
            let show = clan.own_vehicle().filter(|_| n == 0);
            let to = if show.is_some() {
                beside
            } else {
                middle + Vec2::new(0.0, -400.0)
            };
            vehicle.kind = show.unwrap_or(vehicle.kind);
            vehicle.at = world.land.above(to, 0.0);
            vehicle.heading = bearing(Vec2::new(0.8, 0.6));
        }
        let folk = world
            .people
            .iter_mut()
            .filter(|p| p.tribe == tribe && p.is_outside());
        for (n, person) in folk.enumerate() {
            let (row, place) = ((n / 6) as f32, (n % 6) as f32);
            let to = if n < 12 {
                at + Vec2::new(1.5 + place * 1.7, 9.5 + row * 2.6)
            } else {
                middle + Vec2::new(0.0, -400.0)
            };
            person.at = world.land.above(to, 0.05);
            person.facing = bearing(Vec2::new(-0.3, 1.0));
        }
    }
    middle
}

impl Game {
    /// Shows the five peoples in a row; where that is.
    pub fn parade(&mut self) -> Vec2 {
        let middle = line_up(&mut self.play.world);
        self.motion.read(&self.play.world);
        self.motion.read(&self.play.world);
        self.bare = true;
        middle
    }
}
