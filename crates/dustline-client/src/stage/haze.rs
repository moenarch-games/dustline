//! The haze over the land nobody of the tribe sees now, thicker where nobody ever was: a sheet
//! just over the ground whose texture has a texel for each cell of [`dustline_sim::sight`].

use super::{Eyes, ground, instance};
use dustline_sim::{Known, Land, World as Sim};
use render_engine::glam::{Mat4, Vec4};
use render_engine::material::{AlphaMode, Sampler, StandardMaterial, TextureData};
use render_engine::wgpu;
use render_engine::world::{InstanceId, MaterialId, MeshId, ShadowCasting, TextureId, World};

/// How thick it is where somebody was, and where nobody was; dust at dusk.
const BEFORE: f32 = 0.55;
const UNKNOWN: f32 = 0.985;
const DUSK: [u8; 3] = [38, 30, 24];
/// Seconds in which it lifts and settles.
const LIFTS: f32 = 0.5;

pub struct Haze {
    mesh: MeshId,
    texture: TextureId,
    material: MaterialId,
    instance: InstanceId,
    side: usize,
    /// How thick it is over each cell, and is going to be.
    shown: Vec<f32>,
    wanted: Vec<f32>,
    /// Seconds not yet reckoned with.
    owed: f32,
    fresh: bool,
}

fn pixels(shown: &[f32]) -> Vec<u8> {
    let [r, g, b] = DUSK;
    let texel = |thick: &f32| [r, g, b, (thick * 255.0) as u8];
    shown.iter().flat_map(texel).collect()
}

/// A sheet of `side` by `side` cells that hides nothing yet.
fn sheet(world: &mut World, side: usize) -> (TextureId, MaterialId) {
    let texture = world.add_texture(&TextureData {
        width: side as u32,
        height: side as u32,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        levels: vec![pixels(&vec![0.0; side * side])],
        sampler: Sampler {
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            ..Sampler::default()
        },
    });
    let material = world.add_material(&StandardMaterial {
        base_color: Vec4::ONE,
        base_color_texture: Some(texture),
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        ..StandardMaterial::default()
    });
    (texture, material)
}

fn side(land: &Land) -> usize {
    (land.size() / dustline_sim::sight::CELL).ceil() as usize
}

impl Haze {
    pub fn new(world: &mut World, land: &Land) -> Self {
        let mesh = world.add_mesh(&ground::haze(land));
        let side = side(land);
        let (texture, material) = sheet(world, side);
        let id = world.add_instance(Self::placed(mesh, material));
        Self {
            mesh,
            texture,
            material,
            instance: id,
            side,
            shown: vec![0.0; side * side],
            wanted: vec![0.0; side * side],
            owed: 0.0,
            fresh: true,
        }
    }

    fn placed(mesh: MeshId, material: MaterialId) -> render_engine::world::Instance {
        render_engine::world::Instance {
            shadow: ShadowCasting::NONE,
            ..instance(mesh, material, Mat4::IDENTITY)
        }
    }

    /// Lies over another land from now on.
    pub fn restart(&mut self, world: &mut World, land: &Land) {
        world.set_mesh(self.mesh, &ground::haze(land));
        let side = side(land);
        if side != self.side {
            world.remove_instance(self.instance);
            world.remove_material(self.material);
            world.remove_texture(self.texture);
            (self.texture, self.material) = sheet(world, side);
            self.instance = world.add_instance(Self::placed(self.mesh, self.material));
            self.side = side;
        }
        self.shown = vec![0.0; side * side];
        self.wanted = self.shown.clone();
        self.fresh = true;
    }

    pub fn pass(&mut self, seconds: f32) {
        self.owed += seconds;
    }

    /// Brings it to what `eyes` see.
    pub fn show(&mut self, world: &mut World, sim: &Sim, eyes: Eyes) {
        let step = std::mem::take(&mut self.owed) / LIFTS;
        match eyes.0 {
            Some(tribe) => {
                let (side, chart) = sim.chart(tribe);
                debug_assert_eq!(side, self.side);
                self.wanted.clear();
                self.wanted
                    .extend(chart.into_iter().map(|known| match known {
                        Known::Now => 0.0,
                        Known::Before => BEFORE,
                        Known::No => UNKNOWN,
                    }));
            }
            None => self.wanted.fill(0.0),
        }
        let mut changed = self.fresh;
        for (shown, wanted) in self.shown.iter_mut().zip(&self.wanted) {
            if shown != wanted {
                changed = true;
                *shown = if self.fresh {
                    *wanted
                } else {
                    *shown + (wanted - *shown).clamp(-step, step)
                };
            }
        }
        if changed {
            self.fresh = false;
            let side = self.side as u32;
            world.write_texture(self.texture, (0, 0), (side, side), &pixels(&self.shown));
        }
    }
}
