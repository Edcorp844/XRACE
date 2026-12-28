use godot::classes::{INode, Label, Node};
use godot::prelude::*;

use crate::autoloads::global_signals::GlobalSignals;

#[derive(GodotClass)]
#[class(base=Node)]
pub struct Canvas {
    magazine_ammo_label: OnReady<Gd<Label>>,
    total_ammo_label: OnReady<Gd<Label>>,
    global_signals: OnReady<Gd<GlobalSignals>>,
    base: Base<Node>,
}

impl Canvas {
    fn update_ammo_labels(&mut self, magazine_ammo_count: i32, total_ammo_count: i32) {
        godot_print!("{magazine_ammo_count}: {total_ammo_count}");
        self.magazine_ammo_label
            .set_text(&magazine_ammo_count.to_string());
        self.total_ammo_label
            .set_text(&total_ammo_count.to_string());
    }
}

#[godot_api]
impl INode for Canvas {
    fn init(base: Base<Node>) -> Self {
        Self {
            magazine_ammo_label: OnReady::from_node("MagazineAmmoLabel"),
            total_ammo_label: OnReady::from_node("TotalAmmoLabel"),
            global_signals: OnReady::from_node("/root/GlobalSignals"),
            base,
        }
    }

    fn ready(&mut self) {
        let global_signals = (*self.global_signals).clone();
        let canvas = self.to_gd();

        global_signals
            .signals()
            .ammo_updated()
            .connect_other(&canvas, Self::update_ammo_labels);
    }
}
