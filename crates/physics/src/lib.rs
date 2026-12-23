//! A deterministic rigid-body engine written for unmanned vehicles, rubble and collapsing structures.
//!
//! It knows nothing about drones or games. SI units, `f64`, right-handed axes with Z up.

pub mod body;
pub mod bvh;
pub mod contact;
pub mod hull;
pub mod joint;
pub mod math;
pub mod terrain;
pub mod world;

/// Standard gravity, m/s2.
pub const G: f64 = 9.80665;

pub use body::{Belt, Body, BodyDef, BodyId, Collider, Fixed, Material};
pub use hull::{Hull, MassProps};
pub use joint::{Joint, Link, Servo};
pub use math::*;
pub use terrain::Terrain;
pub use world::{RayHit, Struck, Touch, World};
