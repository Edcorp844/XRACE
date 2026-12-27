use godot::prelude::*;

mod basic_vehicle;
mod forest_spawner;

struct XRaceRustLogic;

#[gdextension]
unsafe impl ExtensionLibrary for XRaceRustLogic {}
