//! What stands in the wasteland, as render-engine instances: the land and the haze over it, and with
//! the kits' models everything on it ([`cast`]). It only reads the simulation.

mod cast;
mod field;
mod folk;
mod ground;
mod growth;
mod haze;
mod kit;
mod library;
mod marks;
mod moves;
mod recoil;
mod wear;
mod wildlife;

use cast::{Cast, Scene};
use dustline_sim::{BuildingKind, Clan, Known, Target, TribeId, Unit, World as Sim};
use render_engine::glam::{Mat4, Vec2, Vec3, Vec4};
use render_engine::material::StandardMaterial;
use render_engine::world::{Appearance, Instance, MaterialId, MeshId, ShadowCasting, World};

pub use field::Field;
pub use kit::Kit;
#[cfg(target_arch = "wasm32")]
pub use kit::untar;
pub use marks::{clan_color, good_color};

fn plain(color: Vec3, roughness: f32) -> StandardMaterial {
    StandardMaterial {
        base_color: color.extend(1.0),
        perceptual_roughness: roughness,
        reflectance: 0.3,
        ..StandardMaterial::default()
    }
}

fn instance(mesh: MeshId, material: MaterialId, place: Mat4) -> Instance {
    Instance {
        mesh,
        material,
        world_from_local: place,
        skin: None,
        shadow: ShadowCasting::ALL,
        appearance: Appearance::DEFAULT,
        previous_world_from_local: None,
    }
}

/// Where everybody was a tick ago and is now, to be drawn in between.
#[derive(Default)]
pub struct Motion {
    people: Vec<Moved>,
    vehicles: Vec<Moved>,
}

#[derive(Clone, Copy)]
struct Moved {
    before: (Vec3, f32),
    now: (Vec3, f32),
    /// Metres gone in all.
    gone: f32,
}

/// Farther than this in a tick somebody was put somewhere else.
const JUMP: f32 = 2.5;

impl Moved {
    fn at(place: (Vec3, f32)) -> Self {
        Self {
            before: place,
            now: place,
            gone: 0.0,
        }
    }

    fn step(&mut self, place: (Vec3, f32)) {
        self.before = self.now;
        self.now = place;
        let gone = self.before.0.distance(place.0);
        if gone > JUMP {
            self.before = place;
        } else {
            self.gone += gone;
        }
    }

    fn between(&self, share: f32) -> (Vec3, f32) {
        let turn = dustline_sim::land::half_turn(self.now.1 - self.before.1);
        (
            self.before.0.lerp(self.now.0, share),
            self.before.1 + turn * share,
        )
    }
}

fn follow(moved: &mut Vec<Moved>, places: impl Iterator<Item = (Vec3, f32)>) {
    for (i, place) in places.enumerate() {
        if let Some(known) = moved.get_mut(i) {
            known.step(place);
        } else {
            moved.push(Moved::at(place));
        }
    }
}

impl Motion {
    /// Reads the match after a tick.
    pub fn read(&mut self, sim: &Sim) {
        follow(
            &mut self.people,
            sim.people.iter().map(|p| (p.at, p.facing)),
        );
        follow(
            &mut self.vehicles,
            sim.vehicles.iter().map(|v| (v.at, v.heading)),
        );
    }

    /// Where the feet of `unit` are drawn.
    pub fn place(&self, unit: Unit, share: f32) -> Option<Vec3> {
        let moved = match unit {
            Unit::Person(id) => self.people.get(id.index()),
            Unit::Vehicle(id) => self.vehicles.get(id.index()),
        };
        moved.map(|m| m.between(share).0)
    }
}

/// A building about to be placed.
#[derive(Clone, Copy, Debug)]
pub struct Ghost {
    pub kind: BuildingKind,
    pub at: Vec2,
    pub yaw: f32,
    pub fits: bool,
}

/// A ring on the ground.
#[derive(Clone, Copy, Debug)]
pub struct Mark {
    pub at: Vec3,
    pub radius: f32,
    pub color: Vec3,
}

/// See the module.
pub struct Stage {
    /// The land's mesh and material, which has its layers when the kits have come.
    land: (MeshId, MaterialId),
    haze: haze::Haze,
    cast: Option<Cast>,
    eyes: Eyes,
    pub recoil: recoil::Recoil,
}

impl Stage {
    /// Shows the bare land until [`Self::stock`].
    pub fn new(world: &mut World, sim: &Sim) -> Self {
        let land = world.add_mesh(&ground::mesh(&sim.land));
        let sand = world.add_material(&plain(ground::SAND, 0.98));
        world.add_instance(Instance {
            shadow: ShadowCasting::NONE,
            ..instance(land, sand, Mat4::IDENTITY)
        });
        Self {
            land: (land, sand),
            haze: haze::Haze::new(world, &sim.land),
            cast: None,
            eyes: Eyes(None),
            recoil: recoil::Recoil::default(),
        }
    }

    /// Takes the models of everything from the kits from now on; `reduced` for a slow renderer.
    pub fn stock(
        &mut self,
        world: &mut World,
        sim: &Sim,
        kits: Kits,
        reduced: bool,
    ) -> Result<(), String> {
        let layers = ground::layers(world, &kits.field, reduced);
        let cast = Cast::new(world, sim, kits.models, kits.field, reduced)?;
        world.set_material(self.land.1, &ground::material(layers, &cast.wear));
        self.cast = Some(cast);
        Ok(())
    }

    /// Shows another match from now on.
    pub fn restart(&mut self, world: &mut World, sim: &Sim) {
        self.recoil = recoil::Recoil::default();
        world.set_mesh(self.land.0, &ground::mesh(&sim.land));
        self.haze.restart(world, &sim.land);
        if let Some(cast) = &mut self.cast {
            cast.restart(world, sim);
        }
    }

    pub fn shot(&mut self, from: Vec3, to: Vec3, heavy: bool) {
        if let Some(cast) = &mut self.cast {
            cast.shot(from, to, heavy);
        }
    }

    /// Something burnt out at `at`: the ground keeps it.
    pub fn char(&mut self, world: &mut World, at: Vec2, reach: f32) {
        if let Some(cast) = &mut self.cast {
            cast.wear.char(world, at, reach);
        }
    }

    /// Whether the kits' models are shown. Without them there is nothing to play with.
    pub fn has_kit(&self) -> bool {
        self.cast.is_some()
    }

    /// Where the camera is and through whose eyes it looks.
    pub fn look_from(&mut self, eye: Vec3, eyes: Eyes) {
        self.eyes = eyes;
        if let Some(cast) = &mut self.cast {
            cast.look_from(eye);
        }
    }

    /// Brings the instances to where the match is, `share` of a tick after the last but one.
    pub fn show(
        &mut self,
        world: &mut World,
        sim: &Sim,
        motion: &Motion,
        share: f32,
        marks: &[Mark],
        ghost: Option<Ghost>,
    ) {
        self.haze.show(world, sim, self.eyes);
        if let Some(cast) = &mut self.cast {
            let scene = Scene {
                sim,
                motion,
                share,
                eyes: self.eyes,
                recoil: &self.recoil,
            };
            cast.show(world, scene, marks, ghost);
        }
    }

    /// Lets shots fly on, and the haze settle.
    pub fn pass(&mut self, seconds: f32) {
        self.haze.pass(seconds);
        if let Some(cast) = &mut self.cast {
            cast.pass(seconds);
        }
    }
}

/// The two releases of models the game is played with.
pub struct Kits {
    /// People, vehicles, buildings and sites.
    pub models: Kit,
    /// The ground, what grows on it, and how everything moves.
    pub field: Field,
}

/// Through whose eyes the match is shown; `None` shows everything.
#[derive(Clone, Copy, Debug)]
pub struct Eyes(pub Option<TribeId>);

impl Eyes {
    /// How much light the place `at` gets: all where somebody looks, less where somebody was, and
    /// none, `None`, where nobody was yet.
    fn clear(self, sim: &Sim, at: Vec2) -> Option<f32> {
        match self.0.map_or(Known::Now, |tribe| sim.known(tribe, at)) {
            Known::Now => Some(1.0),
            Known::Before => Some(0.42),
            Known::No => None,
        }
    }

    fn see(self, sim: &Sim, target: Target) -> bool {
        self.0.is_none_or(|tribe| sim.sees(tribe, target))
    }

    /// How far built a building was that is out of sight now.
    fn memory(self, sim: &Sim, building: dustline_sim::BuildingId) -> Option<f32> {
        let known = &sim.knowledge(self.0?).buildings;
        known.iter().find(|m| m.id == building).map(|m| m.built)
    }

    fn left(self, sim: &Sim, deposit: &dustline_sim::Deposit) -> f32 {
        self.0
            .map_or(deposit.amount, |tribe| sim.view(tribe).left_of(deposit.id))
    }
}

/// The ground's normal from its gradient.
fn normal(slope: Vec2) -> Vec3 {
    Vec3::new(-slope.x, 1.0, -slope.y).normalize()
}

/// A clan's colour on the panels.
pub fn banner(clan: Clan) -> Vec4 {
    (clan_color(clan) * 1.7).min(Vec3::ONE).extend(1.0)
}
