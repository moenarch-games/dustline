//! The wasteland field: a pinned release of moritzbrantner/asset-tooling
//! (`assets/wasteland-field.pin.json`, `scripts/fetch-kit.sh`) with the layers of the ground, what
//! grows and lies on it, how the people of the wasteland kit move, a crow and a dog.

use super::kit::{Clip, document};
use render_engine::material::{Sampler, TextureData};
use render_engine::mesh::MeshData;
use render_engine_kits::skeleton::Skeleton;
use render_engine_kits::texture::Encoding;
use render_engine_kits::{Files, Kit as Bundle};
use serde_json::Value as Json;
use std::collections::HashMap;

/// Every key of the release begins with it.
const PREFIX: &str = "wasteland-field.";

/// The layers of the ground, in the order they cover each other.
pub const LAYERS: [&str; 7] = [
    "sand", "cracked", "gravel", "rock", "trodden", "asphalt", "burnt",
];

/// A layer: its colours, its normals and the metres one repeat of them covers.
pub struct Layer {
    pub color: TextureData,
    pub normal: TextureData,
    pub metres: f32,
}

/// A movement of people and what the release says of it.
pub struct Motion {
    pub clip: Clip,
    pub loops: bool,
    /// Metres the feet go in one loop; 0 for who stays.
    pub stride: f32,
}

pub struct Animal {
    pub mesh: MeshData,
    pub skeleton: Skeleton,
    pub color: TextureData,
    pub clips: HashMap<String, Clip>,
    /// What the release says of the clips.
    pub about: Json,
}

pub struct Field {
    /// In the order of [`LAYERS`].
    pub ground: Vec<Layer>,
    /// What grows and lies about.
    pub pieces: HashMap<String, MeshData>,
    /// By whose they are (`man`, `woman`, `youth`, `child`) and by name.
    pub motions: HashMap<String, HashMap<String, Motion>>,
    pub animals: HashMap<String, Animal>,
}

impl Field {
    pub fn read(files: impl Files, encoding: Encoding) -> Result<Self, String> {
        let bundle = Bundle::open(files).map_err(|error| error.to_string())?;
        let about = bundle.descriptor().ok_or("the field has no descriptor")?;
        let path = |piece: &str| {
            let path = bundle.scene_path(&format!("{PREFIX}{piece}"), "default");
            path.ok_or_else(|| format!("the field has no {piece}"))
        };
        let scene = |piece: &str| {
            let scene = bundle.scene(&format!("{PREFIX}{piece}"), "default");
            scene.map_err(|error| format!("{piece}: {error}"))
        };
        let texture = |texture: &Option<render_engine_kits::scene::TextureRef>| {
            let texture = texture.as_ref().ok_or("a material without its texture")?;
            let data = bundle.texture_data(texture, encoding);
            let data = data.map_err(|error| error.to_string())?;
            Ok::<_, String>(TextureData {
                sampler: Sampler {
                    anisotropy_clamp: Some(8),
                    ..data.sampler
                },
                ..data
            })
        };
        let mut ground = Vec::new();
        for layer in LAYERS {
            let scene = scene(&format!("ground.{layer}"))?;
            let material = &scene.parts.first().ok_or("an empty layer")?.material;
            let mut all = about["ground"].as_array().into_iter().flatten();
            let metres = all.find(|l| l["layer"] == layer);
            let metres = metres.and_then(|l| l["metresPerTile"].as_f64());
            ground.push(Layer {
                color: texture(&material.base_color_texture)?,
                normal: texture(&material.normal_map_texture)?,
                metres: metres.unwrap_or(4.0) as f32,
            });
        }
        let (nodes, _) = document(bundle.files(), path("pieces")?)?;
        let pieces = nodes
            .into_iter()
            .filter_map(|node| Some((node.name, node.mesh?.1)));
        let mut motions = HashMap::new();
        for (whose, about) in about["motions"].as_object().into_iter().flatten() {
            let (_, clips) = document(bundle.files(), path(&format!("motion.{whose}"))?)?;
            let clips = clips.into_iter().map(|(name, clip)| {
                let about = &about["clips"][&name];
                let motion = Motion {
                    clip,
                    loops: about["loop"].as_bool().unwrap_or(true),
                    stride: about["metresPerLoop"].as_f64().unwrap_or(0.0) as f32,
                };
                (name, motion)
            });
            motions.insert(whose.clone(), clips.collect());
        }
        let mut animals = HashMap::new();
        for (name, about) in about["animals"].as_object().into_iter().flatten() {
            let piece = format!("animal.{name}");
            let mut scene = scene(&piece)?;
            let (_, clips) = document(bundle.files(), path(&piece)?)?;
            let part = scene.parts.pop().ok_or("an animal without a body")?;
            animals.insert(
                name.clone(),
                Animal {
                    color: texture(&part.material.base_color_texture)?,
                    mesh: part.mesh,
                    skeleton: scene.skins.pop().ok_or("an animal without joints")?,
                    clips,
                    about: about["clips"].clone(),
                },
            );
        }
        Ok(Self {
            ground,
            pieces: pieces.collect(),
            motions,
            animals,
        })
    }
}
