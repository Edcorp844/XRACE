use godot::classes::{Engine, INode, Node};
use godot::prelude::*;

#[derive(GodotClass)]
#[class(base=Node)]
pub struct GlobalSignals {
    base: Base<Node>,
}

#[godot_api]
impl GlobalSignals {
    #[signal]
    pub fn ammo_updated(magazine_ammo_count: i32, total_ammo_count: i32);

    pub fn emit_ammo_updated(caller: &Node, magazine_ammo: i32, total_ammo: i32) {
        if let Some(node) = caller.get_node_or_null("/root/GlobalSignals") {
            if let Ok(global_signals) = node.try_cast::<GlobalSignals>() {
                global_signals
                    .signals()
                    .ammo_updated()
                    .emit(magazine_ammo, total_ammo);
            }
        }
    }
}

#[godot_api]
impl INode for GlobalSignals {
    fn init(base: Base<Node>) -> Self {
        Self { base }
    }
}
