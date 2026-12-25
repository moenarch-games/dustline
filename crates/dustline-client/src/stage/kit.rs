//! The wasteland kit: a pinned release of moritzbrantner/asset-tooling (`assets/wasteland-kit.pin.json`,
//! `scripts/fetch-kit.sh`), read into meshes. Its models are trees of rigid nodes in up to three
//! layers and levels of detail; a survivor's clips turn the limbs. A pose of one is baked into a
//! mesh here, so that everybody in the same pose is one instanced draw without skinning.

use render_engine::glam::{Mat4, Quat, Vec2, Vec3, Vec4};
use render_engine::material::{Sampler, StandardMaterial, TextureData};
use render_engine::mesh::MeshData;
use render_engine_kits::texture::Encoding;
use render_engine_kits::{Files, Kit as Bundle, scene};
use serde_json::Value as Json;
use std::collections::HashMap;

/// Every key of the kit begins with it.
const PREFIX: &str = "wasteland.";
const LEVELS: [&str; 3] = ["default", "lod1", "lod2"];

/// What a part of a model is drawn as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    /// In the kit's own colours.
    Body,
    /// Near white, to be multiplied by a tribe's colour.
    Tribe,
    /// A lamp.
    Glow,
}

/// A model's meshes by layer; a layer without triangles is missing.
#[derive(Default)]
pub struct Layers {
    pub body: Option<MeshData>,
    pub tribe: Option<MeshData>,
    pub glow: Option<MeshData>,
}

impl Layers {
    fn of(&mut self, layer: Layer) -> &mut Option<MeshData> {
        match layer {
            Layer::Body => &mut self.body,
            Layer::Tribe => &mut self.tribe,
            Layer::Glow => &mut self.glow,
        }
    }
}

struct Node {
    name: String,
    parent: Option<usize>,
    at: Vec3,
    turn: Quat,
    size: Vec3,
    mesh: Option<(Layer, MeshData)>,
}

/// What a clip does to one node, at these seconds.
enum Track {
    At(Vec<Vec3>),
    Turn(Vec<Quat>),
}

struct Channel {
    node: String,
    times: Vec<f32>,
    track: Track,
}

struct Clip {
    seconds: f32,
    channels: Vec<Channel>,
}

struct Level {
    nodes: Vec<Node>,
    /// The metres it is seen up to, at the descriptor's field of view.
    until: f32,
}

struct Piece {
    levels: Vec<Level>,
    clips: HashMap<String, Clip>,
}

pub struct Kit {
    pieces: HashMap<String, Piece>,
    pub material: StandardMaterial,
    pub color: TextureData,
    /// Roughness and metal.
    pub packed: TextureData,
    descriptor: HashMap<String, Json>,
}

/// Which nodes of a model to take.
#[derive(Clone, Copy)]
pub enum Take<'a> {
    All,
    /// This node and what hangs on it, about its own origin.
    Only(&'a str),
    /// Everything but these nodes and what hangs on them.
    Without(&'a [&'a str]),
}

fn sample<T: Copy>(times: &[f32], values: &[T], now: f32, mix: impl Fn(T, T, f32) -> T) -> T {
    let next = times.partition_point(|time| *time <= now);
    if next == 0 {
        return values[0];
    }
    if next >= times.len() {
        return values[times.len() - 1];
    }
    let (a, b) = (times[next - 1], times[next]);
    mix(
        values[next - 1],
        values[next],
        (now - a) / (b - a).max(1e-6),
    )
}

impl Kit {
    pub fn read(files: impl Files, encoding: Encoding) -> Result<Self, String> {
        let bundle = Bundle::open(files).map_err(|error| error.to_string())?;
        let mut descriptor = HashMap::new();
        for asset in bundle
            .descriptor()
            .and_then(|all| all["assets"].as_array())
            .ok_or("the kit has no descriptor")?
        {
            let key = asset["key"].as_str().unwrap_or_default();
            descriptor.insert(short(key).to_owned(), asset.clone());
        }
        let mut pieces = HashMap::new();
        let mut surface = None;
        for key in bundle.keys() {
            let untils: HashMap<&str, f32> = descriptor
                .get(short(key))
                .and_then(|asset| asset["lods"]["levels"].as_array())
                .into_iter()
                .flatten()
                .filter_map(|level| {
                    let until = level["referenceMaxDistance"].as_f64();
                    let until = until.map_or(f32::INFINITY, |metres| metres as f32);
                    Some((level["variant"].as_str()?, until))
                })
                .collect();
            let mut piece = Piece {
                levels: Vec::new(),
                clips: HashMap::new(),
            };
            for variant in LEVELS {
                let Some(path) = bundle.scene_path(key, variant) else {
                    continue;
                };
                let (nodes, clips) = document(bundle.files(), path)
                    .map_err(|error| format!("{key} {variant}: {error}"))?;
                if piece.levels.is_empty() {
                    piece.clips = clips;
                    if surface.is_none() {
                        let read = scene::read_materials(bundle.files(), path);
                        surface = read.map_err(|error| error.to_string())?.into_iter().next();
                    }
                }
                let until = untils.get(variant).copied().unwrap_or(f32::INFINITY);
                piece.levels.push(Level { nodes, until });
            }
            pieces.insert(short(key).to_owned(), piece);
        }
        let surface = surface.ok_or("the kit has no material")?;
        let page = |texture: &Option<scene::TextureRef>| {
            let texture = texture.as_ref().ok_or("the kit's atlas is not whole")?;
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
        Ok(Self {
            color: page(&surface.base_color_texture)?,
            packed: page(&surface.metallic_roughness_texture)?,
            material: surface.material,
            pieces,
            descriptor,
        })
    }

    /// Which level of `piece` is seen from `distance` metres, where a view as tall as
    /// `tan` (half its field of view's tangent) looks at it enlarged by `size`.
    pub fn level(&self, piece: &str, distance: f32, tan: f32, size: f32) -> usize {
        // The descriptor speaks of a field of view of 60 degrees.
        let distance = distance * tan / (0.577_35 * size.max(0.01));
        self.pieces.get(piece).map_or(0, |piece| {
            let last = piece.levels.len().saturating_sub(1);
            let seen = piece.levels.iter().position(|level| distance < level.until);
            seen.unwrap_or(last)
        })
    }

    /// What the kit's descriptor says of `piece`.
    pub fn about(&self, piece: &str) -> &Json {
        self.descriptor.get(piece).unwrap_or(&Json::Null)
    }

    pub fn has(&self, piece: &str) -> bool {
        self.pieces.contains_key(piece)
    }

    /// The middle of the named node of `piece`, in the piece.
    pub fn origin(&self, piece: &str, node: &str) -> Option<Vec3> {
        let parts = self.about(piece)["parts"].as_array()?;
        let part = parts.iter().find(|part| part["node"] == node)?;
        point(&part["origin"])
    }

    /// The meshes of `garb` as `figure` wears it, caught at `share` of a clip: what is modelled on a
    /// node of the garb goes where the figure's node of the same name is.
    pub fn worn(
        &self,
        garb: &str,
        level: usize,
        figure: &str,
        (clip, share): (&str, f32),
    ) -> Option<Layers> {
        let figure = self.pieces.get(figure)?;
        let limbs = &figure.levels.first()?.nodes;
        let clip = figure.clips.get(clip).map(|clip| (clip, share));
        let limb_places = places(limbs, clip);
        let nodes = &self.pieces.get(garb)?.levels.get(level)?.nodes;
        let mut layers = Layers::default();
        let own = places(nodes, None);
        for (node, place) in nodes.iter().zip(&own) {
            let Some((layer, mesh)) = &node.mesh else {
                continue;
            };
            // It or a node above it names the limb.
            let mut worn = Some(node);
            let (limb, joint) = loop {
                let here = worn?;
                let named = limbs.iter().position(|limb| limb.name == here.name);
                if let Some(limb) = named {
                    break (limb, own[nodes.iter().position(|n| n.name == here.name)?]);
                }
                worn = here.parent.map(|parent| &nodes[parent]);
            };
            let place = limb_places[limb] * joint.inverse() * *place;
            join(layers.of(*layer).get_or_insert_default(), mesh, place);
        }
        Some(layers)
    }

    /// The meshes of `piece` at a level, caught at `share` of the clip `pose` names.
    pub fn layers(
        &self,
        piece: &str,
        level: usize,
        take: Take,
        pose: Option<(&str, f32)>,
    ) -> Option<Layers> {
        let piece = self.pieces.get(piece)?;
        let nodes = &piece.levels.get(level)?.nodes;
        let clip = pose.and_then(|(clip, share)| Some((piece.clips.get(clip)?, share)));
        let mut taken: Vec<bool> = Vec::with_capacity(nodes.len());
        let mut root = Mat4::IDENTITY;
        let mut layers = Layers::default();
        // Parents come before their children.
        for (node, place) in nodes.iter().zip(places(nodes, clip)) {
            let above = node.parent.map(|parent| taken[parent]);
            taken.push(match take {
                Take::All => true,
                Take::Only(name) => {
                    if node.name == name {
                        root = place.inverse();
                    }
                    above == Some(true) || node.name == name
                }
                Take::Without(names) => {
                    above != Some(false) && !names.contains(&node.name.as_str())
                }
            });
            if let (Some((layer, mesh)), Some(true)) = (&node.mesh, taken.last()) {
                join(
                    layers.of(*layer).get_or_insert_default(),
                    mesh,
                    root * place,
                );
            }
        }
        Some(layers)
    }
}

/// Where every node is, caught at a share of a clip. Parents come before their children.
fn places(nodes: &[Node], clip: Option<(&Clip, f32)>) -> Vec<Mat4> {
    let mut places: Vec<Mat4> = Vec::with_capacity(nodes.len());
    for node in nodes {
        let (mut at, mut turn) = (node.at, node.turn);
        if let Some((clip, share)) = clip {
            let now = share * clip.seconds;
            for channel in clip.channels.iter().filter(|c| c.node == node.name) {
                let times = &channel.times;
                match &channel.track {
                    Track::At(places) => at = sample(times, places, now, Vec3::lerp),
                    Track::Turn(turns) => {
                        turn = sample(times, turns, now, |a, b, t| a.slerp(b, t));
                    }
                }
            }
        }
        let above = node.parent.map_or(Mat4::IDENTITY, |parent| places[parent]);
        places.push(above * Mat4::from_scale_rotation_translation(node.size, turn, at));
    }
    places
}

fn short(key: &str) -> &str {
    key.strip_prefix(PREFIX).unwrap_or(key)
}

/// Three numbers of the descriptor.
pub fn point(value: &Json) -> Option<Vec3> {
    let part = |i: usize| Some(value.get(i)?.as_f64()? as f32);
    Some(Vec3::new(part(0)?, part(1)?, part(2)?))
}

fn join(into: &mut MeshData, mesh: &MeshData, place: Mat4) {
    let first = into.positions.len() as u32;
    let along = place.inverse().transpose();
    let spots = mesh.positions.iter().map(|p| place.transform_point3(*p));
    into.positions.extend(spots);
    let normals = mesh.normals.iter();
    let normals = normals.map(|n| along.transform_vector3(*n).normalize_or(Vec3::Y));
    into.normals.extend(normals);
    into.uvs.extend_from_slice(&mesh.uvs);
    into.colors.extend_from_slice(&mesh.colors);
    into.indices.extend(mesh.indices.iter().map(|i| first + i));
}

type Document = (Vec<Node>, HashMap<String, Clip>);

/// The nodes of a glTF scene, parents first, and its animations.
fn document(files: &impl Files, path: &str) -> Result<Document, String> {
    let text = files.read(path).map_err(|error| error.to_string())?;
    // The textures' KTX2 extension is unknown to the crate; render-engine-kits reads those.
    let gltf = gltf::Gltf::from_slice_without_validation(&text).map_err(|e| e.to_string())?;
    let mut buffers = Vec::new();
    for buffer in gltf.buffers() {
        let gltf::buffer::Source::Uri(uri) = buffer.source() else {
            return Err("a buffer inside the document".to_owned());
        };
        let file = beside(path, uri);
        let bytes = files.read(&file).map_err(|error| error.to_string())?;
        buffers.push(bytes.into_owned());
    }
    let data = |buffer: gltf::Buffer| buffers.get(buffer.index()).map(Vec::as_slice);
    let scene = gltf.default_scene().or_else(|| gltf.scenes().next());
    let mut waiting: Vec<(gltf::Node, Option<usize>)> = scene
        .ok_or("no scene")?
        .nodes()
        .map(|node| (node, None))
        .collect();
    let mut nodes: Vec<Node> = Vec::new();
    while let Some((node, parent)) = waiting.pop() {
        let name = node.name().unwrap_or_default().to_owned();
        let mut whole = MeshData::default();
        for primitive in node.mesh().iter().flat_map(gltf::Mesh::primitives) {
            let reader = primitive.reader(data);
            let mut mesh = MeshData {
                positions: reader
                    .read_positions()
                    .ok_or("a mesh without positions")?
                    .map(Vec3::from)
                    .collect(),
                ..MeshData::default()
            };
            let count = mesh.positions.len();
            mesh.normals = reader
                .read_normals()
                .map_or_else(Vec::new, |all| all.map(Vec3::from).collect());
            mesh.normals.resize(count, Vec3::Y);
            mesh.uvs = reader
                .read_tex_coords(0)
                .map_or_else(Vec::new, |all| all.into_f32().map(Vec2::from).collect());
            mesh.uvs.resize(count, Vec2::ZERO);
            mesh.colors = reader.read_colors(0).map_or_else(Vec::new, |all| {
                all.into_rgba_f32().map(Vec4::from).collect()
            });
            mesh.colors.resize(count, Vec4::ONE);
            mesh.indices = reader.read_indices().map_or_else(
                || (0..count as u32).collect(),
                |all| all.into_u32().collect(),
            );
            join(&mut whole, &mesh, Mat4::IDENTITY);
        }
        let layer = if name.ends_with(".tribe") {
            Layer::Tribe
        } else if name.ends_with(".glow") {
            Layer::Glow
        } else {
            Layer::Body
        };
        let (at, turn, size) = node.transform().decomposed();
        waiting.extend(node.children().map(|child| (child, Some(nodes.len()))));
        nodes.push(Node {
            name,
            parent,
            at: at.into(),
            turn: Quat::from_array(turn),
            size: size.into(),
            mesh: (!whole.positions.is_empty()).then_some((layer, whole)),
        });
    }
    let mut clips = HashMap::new();
    for animation in gltf.animations() {
        let mut clip = Clip {
            seconds: 0.0,
            channels: Vec::new(),
        };
        for channel in animation.channels() {
            use gltf::animation::util::ReadOutputs;
            let reader = channel.reader(data);
            let times: Vec<f32> = reader
                .read_inputs()
                .ok_or("a clip without times")?
                .collect();
            let track = match reader.read_outputs().ok_or("a clip without keys")? {
                ReadOutputs::Translations(all) => Track::At(all.map(Vec3::from).collect()),
                ReadOutputs::Rotations(all) => {
                    Track::Turn(all.into_f32().map(Quat::from_array).collect())
                }
                _ => continue,
            };
            let keys = match &track {
                Track::At(keys) => keys.len(),
                Track::Turn(keys) => keys.len(),
            };
            if times.is_empty() || keys != times.len() {
                return Err("a clip whose keys do not match its times".to_owned());
            }
            clip.seconds = clip.seconds.max(times[times.len() - 1]);
            clip.channels.push(Channel {
                node: channel
                    .target()
                    .node()
                    .name()
                    .unwrap_or_default()
                    .to_owned(),
                times,
                track,
            });
        }
        let name = animation.name().unwrap_or_default().to_owned();
        clips.insert(name, clip);
    }
    Ok((nodes, clips))
}

/// The file `uri` names in the document at `path`.
fn beside(path: &str, uri: &str) -> String {
    let mut parts: Vec<&str> = path.split('/').collect();
    parts.pop();
    for part in uri.split('/') {
        match part {
            ".." => {
                parts.pop();
            }
            "." | "" => {}
            part => parts.push(part),
        }
    }
    parts.join("/")
}

/// The files of a release's tar, by path.
#[cfg(any(target_arch = "wasm32", test))]
pub fn untar(tar: &[u8]) -> Result<HashMap<String, Vec<u8>>, String> {
    let mut files = HashMap::new();
    let mut at = 0;
    while let Some(header) = tar.get(at..at + 512) {
        if header.iter().all(|byte| *byte == 0) {
            break;
        }
        let text = |from: usize, long: usize| {
            let field = &header[from..from + long];
            let end = field.iter().position(|byte| *byte == 0).unwrap_or(long);
            std::str::from_utf8(&field[..end]).map_err(|_| "the kit's archive is damaged")
        };
        let size = usize::from_str_radix(text(124, 12)?.trim(), 8)
            .map_err(|_| "the kit's archive is damaged")?;
        let (name, folder) = (text(0, 100)?, text(345, 155)?);
        let name = if folder.is_empty() {
            name.to_owned()
        } else {
            format!("{folder}/{name}")
        };
        let start = at + 512;
        let bytes = tar.get(start..start + size);
        let bytes = bytes.ok_or("the kit's archive is cut off")?;
        if matches!(header[156], b'0' | 0) {
            files.insert(name.trim_start_matches("./").to_owned(), bytes.to_vec());
        }
        at = start + size.div_ceil(512) * 512;
    }
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(name: &str, bytes: &[u8]) -> Vec<u8> {
        let mut header = [0; 512];
        header[..name.len()].copy_from_slice(name.as_bytes());
        header[124..135].copy_from_slice(format!("{:011o}", bytes.len()).as_bytes());
        header[156] = b'0';
        header[257..262].copy_from_slice(b"ustar");
        let mut entry = header.to_vec();
        entry.extend_from_slice(bytes);
        entry.resize(512 + bytes.len().div_ceil(512) * 512, 0);
        entry
    }

    #[test]
    fn an_archive_gives_its_files_and_a_cut_one_an_error() {
        let long = vec![7; 700];
        let mut tar = entry("./manifest.json", b"{}");
        tar.extend(entry("resources/a.bin", &long));
        let cut = tar.len() - 600;
        tar.resize(tar.len() + 1024, 0);
        let files = untar(&tar).unwrap();
        assert_eq!(files["manifest.json"], b"{}");
        assert_eq!(files["resources/a.bin"], long);
        assert!(untar(&tar[..cut]).is_err());
    }

    #[test]
    fn a_track_holds_its_ends_and_blends_between() {
        let at = |now| sample(&[1.0, 2.0], &[0.0, 10.0], now, |a, b, t| a + (b - a) * t);
        assert_eq!([at(0.0), at(1.5), at(9.0)], [0.0, 5.0, 10.0]);
    }

    #[test]
    fn a_file_is_found_beside_the_one_that_names_it() {
        assert_eq!(
            beside("scenes/a/default.gltf", "../../resources/x.bin"),
            "resources/x.bin"
        );
    }
}
