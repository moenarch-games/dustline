//! Dustline's simulation: tribes of people in a wasteland that cannot feed them all. It draws
//! nothing and reads no input.
//!
//! A [`World`] changes through [`World::apply`] and [`World::tick`] alone, the same way for the
//! player and for a tribe led by a [`rival::Mind`]. [`replay::Match`] keeps the commands beside it.

pub mod body;
pub mod building;
mod capture;
pub mod clan;
pub mod combat;
pub mod command;
pub mod conquest;
pub mod custody;
mod drive;
pub mod family;
pub mod goods;
pub mod hash;
pub mod ids;
pub mod knob;
pub mod land;
pub mod nav;
mod outpost;
pub mod people;
mod physics;
pub mod replay;
pub mod rival;
pub mod save;
pub mod setup;
pub mod sight;
pub mod vehicle;
mod work;
pub mod world;

pub use body::{Attribute, Attributes, Gift, Sex};
pub use building::{Base, Building, BuildingKind};
pub use clan::{Clan, Lore, Ways};
pub use command::{Command, Order, Refusal, Route, Source};
pub use goods::{Resource, Stock};
pub use ids::{BaseId, BuildingId, DepositId, PersonId, Target, TribeId, Unit, VehicleId};
pub use land::{Land, LandSize, SiteKind};
pub use people::{Person, Profession, Task};
pub use setup::{Difficulty, Rival, Setup};
pub use sight::{FogOfWar, Known};
pub use vehicle::{Vehicle, VehicleKind};
pub use world::{Deposit, Event, TICK, TICKS_PER_SECOND, World};
