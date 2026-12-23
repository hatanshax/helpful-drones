//! The game's way into the simulation. Godot draws and listens; everything that decides anything lives behind this.
//!
//! Godot's world is x east, y up, z south. Models are authored x forward, y left, z up and exported y-up,
//! so one and the same change of axes serves positions, vehicles and building parts.

mod axes;
mod convert;
mod detail;
mod layout;
mod rubble;
mod simulation;

use godot::prelude::*;

struct HelpfulDrones;

#[gdextension]
unsafe impl ExtensionLibrary for HelpfulDrones {}
