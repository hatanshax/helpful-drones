//! The physical surroundings, none of which knows about vehicles or missions.

pub mod air;
pub mod fire;
mod lanes;
pub mod quake;
pub mod radio;
mod shallow;
pub mod smoke;
pub mod sound;
pub mod stream;
pub mod water;

pub use air::{Air, Plume, Weather};
pub use fire::Fires;
pub use quake::Quake;
pub use smoke::Smoke;
pub use water::{Here, Water};
