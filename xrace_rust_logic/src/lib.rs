use godot::prelude::*;

mod autoloads;
mod basic_vehicle;
mod bullet;
mod canvas;
mod forest_spawner;
mod gun;
mod hit_effect;
mod weapon_controller;

struct XRaceRustLogic;

#[gdextension]
unsafe impl ExtensionLibrary for XRaceRustLogic {}
