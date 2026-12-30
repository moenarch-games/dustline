//! The marks on the land that belong to the panels: whose a thing is by its colour, the ring under
//! what is selected, and the streak of a shot.

use dustline_sim::{Clan, Resource};
use render_engine::glam::{Vec2, Vec3, Vec4};
use render_engine::material::{AlphaMode, StandardMaterial};
use render_engine::mesh::MeshData;
use render_engine::world::{MaterialId, MeshId, World};
use std::f32::consts::TAU;

/// The colour of each tribe's cloth and lights.
/// The colour of each tribe's cloth and lights.
/// Far apart in hue and in lightness, so that they differ on sand, on the map and for most who
/// see colours differently: yellow, red, teal, lime and violet.
pub const fn clan_color(clan: Clan) -> Vec3 {
    match clan {
        Clan::Lanternfolk => Vec3::new(0.80, 0.50, 0.03),
        Clan::Rustmarch => Vec3::new(0.62, 0.065, 0.025),
        Clan::Saltwalkers => Vec3::new(0.02, 0.42, 0.50),
        Clan::Thornwell => Vec3::new(0.30, 0.55, 0.05),
        Clan::Kestrels => Vec3::new(0.26, 0.09, 0.60),
    }
}

pub fn good_color(good: Resource) -> Vec3 {
    match good {
        Resource::Water => Vec3::new(0.06, 0.42, 0.85),
        Resource::Food => Vec3::new(0.28, 0.62, 0.10),
        Resource::Fuel => Vec3::new(0.95, 0.38, 0.03),
        Resource::Scrap => Vec3::new(0.52, 0.54, 0.58),
    }
}

/// The meshes of the marks and what they are drawn with: light that may be thin.
pub struct Marks {
    pub ring: MeshId,
    pub streak: MeshId,
    pub material: MaterialId,
}

impl Marks {
    pub fn new(world: &mut World) -> Self {
        Self {
            ring: world.add_mesh(&ring()),
            streak: world.add_mesh(&streak()),
            material: world.add_material(&StandardMaterial {
                unlit: true,
                alpha_mode: AlphaMode::Blend,
                ..super::plain(Vec3::ONE, 1.0)
            }),
        }
    }
}

/// Rows of corners round an axis, each a place and how much of its colour is there.
fn sheet(rows: &[Vec<(Vec3, f32)>], up: Vec3) -> MeshData {
    let mut mesh = MeshData::default();
    let wide = rows[0].len() as u32;
    for (place, share) in rows.iter().flatten() {
        mesh.positions.push(*place);
        mesh.normals.push(up);
        mesh.uvs.push(Vec2::ZERO);
        mesh.colors.push(Vec4::new(1.0, 1.0, 1.0, *share));
    }
    for row in 0..rows.len() as u32 - 1 {
        for i in 0..wide - 1 {
            let (p, q) = (row * wide + i, (row + 1) * wide + i);
            // From both sides.
            mesh.indices
                .extend([p, q, p + 1, p + 1, q, q + 1, p, p + 1, q, p + 1, q + 1, q]);
        }
    }
    mesh
}

/// A ring of radius 1 with a sharp edge that fades towards its middle.
fn ring() -> MeshData {
    let bands = [
        (1.03, 0.0),
        (1.0, 1.0),
        (0.92, 1.0),
        (0.90, 0.20),
        (0.70, 0.0),
    ];
    let rows = bands.map(|(radius, share)| {
        let corners = (0..=48).map(|i| {
            let turn = i as f32 / 48.0 * TAU;
            (
                Vec3::new(turn.cos() * radius, 0.0, turn.sin() * radius),
                share,
            )
        });
        corners.collect()
    });
    sheet(&rows, Vec3::Y)
}

/// The streak of a shot along +X, 1 m long and as thick: bright at its head, thin and gone at its tail.
fn streak() -> MeshData {
    let bands = [
        (0.0, 0.10, 0.0),
        (0.55, 0.30, 0.35),
        (0.93, 0.5, 1.0),
        (1.0, 0.0, 1.0),
    ];
    let rows = bands.map(|(along, radius, share)| {
        let corners = (0..=5).map(|i| {
            let turn = i as f32 / 5.0 * TAU;
            (
                Vec3::new(along, turn.cos() * radius, turn.sin() * radius),
                share,
            )
        });
        corners.collect()
    });
    sheet(&rows, Vec3::Y)
}
