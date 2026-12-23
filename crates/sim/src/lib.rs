//! Rescue operations with unmanned vehicles, simulated.
//!
//! World axes are east, north, up; body axes forward, left, up. SI units and radians throughout.
//! Start at [`Sim`]: open a scenario, give it [`Order`]s, step it, read its [`view`].

pub mod command;
pub mod env;
pub mod exam;
pub mod log;
pub mod ops;
pub mod order;
pub mod people;
pub mod rng;
pub mod scenario;
pub mod sense;
pub mod sim;
pub mod site;
pub mod surface;
pub mod twin;
pub mod unit;
pub mod vehicle;
pub mod view;

pub use hd_physics as physics;
pub use order::{Order, Refusal};
pub use rng::Rng;
pub use scenario::Scenario;
pub use sim::Sim;
pub use surface::Surface;
pub use unit::{Craft, Item, Model, Unit};

/// Collision and visibility layers.
pub mod layer {
    pub const SCENERY: u32 = 1;
    pub const DEBRIS: u32 = 1 << 1;
    pub const CRAFT: u32 = 1 << 2;
    /// Stops rays (sight, wind) and aircraft, but not ground vehicles.
    pub const FOLIAGE: u32 = 1 << 3;
    pub const PERSON: u32 = 1 << 4;
    /// Too thin for proximity sensors, solid enough to bring an aircraft down.
    pub const WIRE: u32 = 1 << 5;
    /// Window panes: a wall to everything but light and voices. Thermal cameras see only the pane.
    pub const GLASS: u32 = 1 << 6;
    pub const OPAQUE: u32 = SCENERY | DEBRIS;
    pub const SOLID: u32 = OPAQUE | GLASS;
}

/// Main step and the number of physics sub-steps in it: control and contacts run at 400 Hz.
pub const DT: f64 = 0.01;
pub const SUBSTEPS: usize = 4;
