//! What vehicles perceive, with the limits that make operating them a skill.

pub mod camera;
pub mod gnss;

pub use camera::{Eye, Sighting};
pub use gnss::Gnss;
