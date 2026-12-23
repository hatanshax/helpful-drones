//! Unmanned vehicles: aircraft, ground vehicle and boat, each on top of the rigid-body engine.

pub mod battery;
pub mod boat;
pub mod crawler;
pub mod pilot;
pub mod rotor;
pub mod rotorcraft;

pub use battery::{Battery, Rating};
pub use boat::Boat;
pub use crawler::Crawler;
pub use pilot::{Fix, Mode, Nav, Pilot, Sticks, Waypoint};
pub use rotorcraft::{Airframe, Around, Rotorcraft};
