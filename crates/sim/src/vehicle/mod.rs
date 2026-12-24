//! Unmanned vehicles: aircraft, ground vehicle and boat, each on top of the rigid-body engine.

pub mod battery;
pub mod boat;
pub mod coxswain;
pub mod crawler;
pub mod driver;
pub mod helm;
pub mod pilot;
pub mod rotor;
pub mod rotorcraft;

pub use battery::{Battery, Rating};
pub use boat::Boat;
pub use crawler::Crawler;
pub use driver::Driver;
pub use helm::{Course, Helm};
pub use pilot::{Fix, Mode, Nav, Pilot, Rates, Sticks, Waypoint};
pub use rotorcraft::{Airframe, Around, Rotorcraft};

use hd_physics::{BodyId, RayHit, Struck, Vec3, World};

/// What the rangefinders of a vehicle meet first along a way: walls and people, but nothing that merely floats about.
fn range(world: &World, me: BodyId, from: Vec3, way: Vec3, reach: f64) -> Option<RayHit> {
    use crate::layer::{PERSON, SOLID};
    let near = world.ray(from, way, reach, SOLID | PERSON, Some(me))?;
    match near.struck {
        Struck::Body(b) if world.body(b).layer == PERSON => world.ray(from, way, reach, SOLID, Some(me)),
        _ => Some(near),
    }
}

/// Who lies in the way, too low for a ray that passes over what tracks can climb.
fn lying(world: &World, me: BodyId, from: Vec3, way: Vec3, reach: f64) -> Option<RayHit> {
    world.ray(from, way, reach, crate::layer::PERSON, Some(me)).filter(|h| matches!(h.struck, Struck::Fixed(_)))
}
