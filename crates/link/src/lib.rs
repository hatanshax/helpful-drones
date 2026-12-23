//! Around the simulation: a thread that runs it against the clock, pictures of it for a display, and ways in for programs and
//! real autopilots.

mod ardupilot;
pub mod frame;
pub mod host;
mod operators;
mod serve;
mod session;
mod station;
mod wire;

pub use ardupilot::ArduPilot;
pub use frame::Frame;
pub use host::{Host, Line, State};
pub use operators::Operator;
pub use serve::{listen, serve};
pub use session::Source;
pub use station::Autopilot;
