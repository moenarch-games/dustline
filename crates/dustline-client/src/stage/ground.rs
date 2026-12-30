//! The land as a mesh: the simulation's height samples, and the dunes around the map, which are
//! only there to be seen, and the layers it is painted with.

use super::field::{Field, LAYERS};
use super::wear::Wear;
use dustline_sim::Land;
use dustline_sim::land::CELL;
use noise_kernels::{Permutation, simplex2};
use render_engine::glam::{Vec2, Vec3};
use render_engine::layered::{
    Cavity, Cover, LayerChannel, LayerLibrary, LayerMasks, LayerProjection, LayeredSurface,
    Overlay, SurfaceLayer,
};
use render_engine::material::{HexRotation, HexTiling, StandardMaterial, Stochastic};
use render_engine::mesh::MeshData;
use render_engine::world::World;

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

/// The ground's colour until its layers have come.
pub const SAND: Vec3 = Vec3::new(0.52, 0.355, 0.2);

/// The layers of the field's ground as two arrays of textures and how they cover each other. A
/// `reduced` ground lets them repeat as they are, for half the work.
pub fn layers(world: &mut World, field: &Field, reduced: bool) -> LayeredSurface {
    let colors: Vec<_> = field.ground.iter().map(|l| l.color.clone()).collect();
    let normals: Vec<_> = field.ground.iter().map(|l| l.normal.clone()).collect();
    let library = LayerLibrary {
        colors: world.add_texture_array(&colors),
        normals: Some(world.add_texture_array(&normals)),
    };
    let layer = |index: usize| {
        // The wind blew the ripples of the sand one way, and the cracks of a road are
        // long.
        let rotation = if matches!(LAYERS[index], "sand" | "asphalt") {
            HexRotation::None
        } else {
            HexRotation::Free
        };
        SurfaceLayer {
            normal: Some(index as u32),
            normal_strength: 1.35,
            perceptual_roughness: if LAYERS[index] == "asphalt" {
                0.86
            } else {
                0.97
            },
            stochastic: if reduced {
                Stochastic::None
            } else {
                Stochastic::Hex(HexTiling {
                    seed: index as u32 + 1,
                    rotation,
                    ..HexTiling::default()
                })
            },
            ..SurfaceLayer::new(index as u32, field.ground[index].metres)
        }
    };
    let sand = LayeredSurface {
        projection: LayerProjection::World,
        sharpness: 8.0,
        cavity: Some(Cavity {
            mask: LayerChannel::G1,
            strength: 0.8,
            color: Vec3::new(0.40, 0.34, 0.30),
        }),
        ..LayeredSurface::new(library, layer(0))
    };
    // See [`super::wear`] for what each channel holds.
    let paint = Overlay {
        layer: layer(0),
        cover: Cover::mask(LayerChannel::A1),
    };
    let covers = [
        LayerChannel::R,
        LayerChannel::G,
        LayerChannel::B,
        LayerChannel::A,
        LayerChannel::B1,
        LayerChannel::R1,
    ];
    let mut covers = covers.into_iter().enumerate().map(|(i, channel)| Overlay {
        layer: layer(i + 1),
        cover: Cover::mask(channel),
    });
    // What is left of the lines on a road is as pale as sand, and lies under what burnt there.
    let ground = covers.by_ref().take(5).fold(sand, LayeredSurface::with);
    covers.fold(ground.with(paint), LayeredSurface::with)
}

pub fn material(layers: LayeredSurface, wear: &Wear) -> StandardMaterial {
    StandardMaterial {
        layered: Some(LayeredSurface {
            masks: LayerMasks::Texture {
                second: Some(wear.marks),
            },
            ..layers
        }),
        surface_mask_texture: Some(wear.land),
        ..super::plain(Vec3::ONE, 1.0)
    }
}

/// How high the haze over what nobody sees lies above the ground.
const HAZE: f32 = 0.12;

/// The ground once more, a little higher, for the haze. Like the masks of the ground, its texture
/// covers the map once.
pub fn haze(land: &Land) -> MeshData {
    let mut haze = mesh(land);
    for at in &mut haze.positions {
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
    let cells = land.side() as u32 - 1 + 2 * SKIRT;
    // The same diagonal as the simulation's heightfield, so that feet stay on the ground.
    sheet(cells, |column, row| {
        let at = Vec2::new(line(land, column), line(land, row));
        // The layers of the ground have their own colours; this makes some of it paler or redder.
        let patch = 0.5 + 0.3 * noise(at, 90.0) + 0.2 * noise(at, 24.0);
        let warm = 0.5 + 0.5 * noise(at + 700.0, 130.0);
        let color = Vec3::new(0.90, 0.84, 0.80).lerp(Vec3::new(1.10, 1.08, 1.04), patch)
            * Vec3::new(1.0, 1.0, 1.06).lerp(Vec3::new(1.03, 0.96, 0.87), warm);
        let uv = at / land.size() + 0.5;
        (Vec3::new(at.x, height(at), at.y), uv, color)
    })
}

/// A square of `cells` by `cells` quads whose corners `at` places and colours (column, row).
fn sheet(cells: u32, at: impl Fn(u32, u32) -> (Vec3, Vec2, Vec3)) -> MeshData {
    let mut mesh = MeshData::default();
    for (row, column) in (0..=cells).flat_map(|row| (0..=cells).map(move |column| (row, column))) {
        let (position, uv, color) = at(column, row);
        mesh.positions.push(position);
        mesh.uvs.push(uv);
        mesh.colors.push(color.extend(1.0));
    }
    for (row, column) in (0..cells).flat_map(|row| (0..cells).map(move |column| (row, column))) {
        let p = row * (cells + 1) + column;
        let q = p + cells + 1;
        mesh.indices.extend([p, q, p + 1, p + 1, q, q + 1]);
    }
    mesh.normals = vec![Vec3::ZERO; mesh.positions.len()];
    for triangle in mesh.indices.chunks(3) {
        let [a, b, c] = [triangle[0], triangle[1], triangle[2]].map(|i| i as usize);
        let positions = &mesh.positions;
        let normal = (positions[b] - positions[a]).cross(positions[c] - positions[a]);
        for i in [a, b, c] {
            mesh.normals[i] += normal;
        }
    }
    for normal in &mut mesh.normals {
        *normal = normal.normalize_or(Vec3::Y);
    }
    mesh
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
