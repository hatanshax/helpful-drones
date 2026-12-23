//! Rescue operations with unmanned vehicles, simulated.
//!
//! World axes are east, north, up; body axes forward, left, up. SI units and radians throughout.

pub mod env;
pub mod rng;
pub mod sense;
pub mod site;
pub mod surface;
pub mod vehicle;

pub use hd_physics as physics;
pub use rng::Rng;
pub use surface::Surface;

/// Collision and visibility layers.
pub mod layer {
    pub const SCENERY: u32 = 1;
    pub const DEBRIS: u32 = 1 << 1;
    pub const CRAFT: u32 = 1 << 2;
    /// Stops rays (sight, wind) but not vehicles.
    pub const FOLIAGE: u32 = 1 << 3;
    pub const PERSON: u32 = 1 << 4;
    /// Too thin for proximity sensors, solid enough to bring an aircraft down.
    pub const WIRE: u32 = 1 << 5;
    pub const SOLID: u32 = SCENERY | DEBRIS;
}

/// Main step and the number of physics sub-steps in it: control and contacts run at 400 Hz.
pub const DT: f64 = 0.01;
pub const SUBSTEPS: usize = 4;
