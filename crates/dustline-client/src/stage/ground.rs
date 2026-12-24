//! The land as a mesh: the simulation's height samples, and the dunes around the map, which are
//! only there to be seen.

use crate::shape::Shaper;
use dustline_sim::Land;
use dustline_sim::land::CELL;
use noise_kernels::{Permutation, simplex2};
use render_engine::glam::{Vec2, Vec3};
use render_engine::mesh::MeshData;

/// Cells beyond each edge of the map, each wider than the last.
const SKIRT: u32 = 22;

/// The coordinate of grid line `i`: the map's own lines, then wider and wider ones.
fn line(land: &Land, i: u32) -> f32 {
    let inner = land.side() as u32 - 1;
    let i = i as f32 - SKIRT as f32;
    let over = (-i).max(i - inner as f32).max(0.0);
    let within = i.clamp(0.0, inner as f32) * CELL - land.size() / 2.0;
    within + (i - i.clamp(0.0, inner as f32)).signum() * over * (4.0 + 1.5 * over)
}

/// How high the haze over what nobody sees lies above the ground.
const HAZE: f32 = 0.12;

/// The ground once more, a little higher, for the haze; its texture covers the map once.
pub fn haze(land: &Land) -> MeshData {
    let mut haze = mesh(land);
    for (at, uv) in haze.positions.iter_mut().zip(&mut haze.uvs) {
        *uv = Vec2::new(at.x, at.z) / land.size() + 0.5;
        at.y += HAZE;
    }
    haze
}

pub fn mesh(land: &Land) -> MeshData {
    let lattice = Permutation::from_seed(5);
    let noise = |at: Vec2, size: f32| -> f32 {
        simplex2(&lattice, f64::from(at.x / size), f64::from(at.y / size)) as f32
    };
    let height = |at: Vec2| {
        let edge = land.size() / 2.0;
        let inside = at.clamp(Vec2::splat(-edge), Vec2::splat(edge));
        let over = (at.distance(inside) / 150.0).min(1.0);
        land.height(inside) + over * over.sqrt() * (24.0 + 22.0 * noise(at, 190.0))
    };
    let mut ground = Shaper::new(9.0);
    let cells = land.side() as u32 - 1 + 2 * SKIRT;
    let within = Vec2::splat(land.size() / 2.0 - 2.0);
    // The same diagonal as the simulation's heightfield, so that feet stay on the ground.
    ground.sheet(cells, cells, |column, row| {
        let at = Vec2::new(line(land, column), line(land, row));
        let steep = land.gradient(at.clamp(-within, within), 3.0).length();
        let patch = 0.5 + 0.3 * noise(at, 60.0) + 0.2 * noise(at, 17.0);
        let sand = Vec3::new(0.50, 0.31, 0.155).lerp(Vec3::new(0.64, 0.45, 0.255), patch);
        let rock = Vec3::new(0.30, 0.17, 0.10);
        let mut color = sand.lerp(rock, (steep * 1.9 - 0.25).clamp(0.0, 0.9));
        // Trodden ground around the camps, oil and ash around the sites.
        let mut stain = |middle: Vec2, reach: f32, tone: Vec3, most: f32| {
            let off = at.distance(middle) / reach + 0.35 * noise(at, 11.0);
            color = color.lerp(tone, (1.25 - off).clamp(0.0, 1.0) * most);
        };
        for (start, site) in &land.places.starts {
            stain(*start, 26.0, Vec3::new(0.27, 0.185, 0.115), 0.7);
            stain(*site, 14.0, Vec3::new(0.16, 0.115, 0.085), 0.75);
        }
        for (site, _) in &land.places.contested {
            stain(*site, 25.0, Vec3::new(0.13, 0.10, 0.08), 0.85);
        }
        (Vec3::new(at.x, height(at), at.y), at, color)
    });
    ground.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use dustline_sim::land::LandSize;

    #[test]
    fn the_mesh_goes_through_the_simulations_heights() {
        let land = Land::generate(3, LandSize::Medium, 3);
        let mesh = mesh(&land);
        let edge = land.size() / 2.0;
        let inside = mesh
            .positions
            .iter()
            .filter(|p| p.x.abs() <= edge && p.z.abs() <= edge);
        let mut count = 0;
        for p in inside {
            count += 1;
            let there = land.height(Vec2::new(p.x, p.z));
            assert!((there - p.y).abs() < 1e-3, "{p}: {there}");
        }
        assert_eq!(count, land.side() * land.side());
        assert!(mesh.normals.iter().all(|n| n.y > 0.2));
    }
}
