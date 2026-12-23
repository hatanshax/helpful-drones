//! The physical surroundings, none of which knows about vehicles or missions.

pub mod air;
pub mod water;

pub use air::{Air, Plume, Weather};
pub use water::Water;
