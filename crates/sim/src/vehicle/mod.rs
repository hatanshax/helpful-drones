//! Unmanned vehicles: aircraft, ground vehicle and boat, each on top of the rigid-body engine.

pub mod battery;
pub mod boat;
pub mod coxswain;
pub mod crawler;
pub mod helm;
pub mod pilot;
pub mod rotor;
pub mod rotorcraft;

pub use battery::{Battery, Rating};
pub use boat::Boat;
pub use crawler::Crawler;
pub use helm::{Course, Helm};
pub use pilot::{Fix, Mode, Nav, Pilot, Rates, Sticks, Waypoint};
pub use rotorcraft::{Airframe, Around, Rotorcraft};
