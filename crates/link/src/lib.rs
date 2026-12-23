//! Around the simulation: a thread that runs it against the clock, and pictures of it for a display.

pub mod frame;
pub mod host;

pub use frame::Frame;
pub use host::{Host, Operator, State};
