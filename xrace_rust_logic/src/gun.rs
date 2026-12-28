use godot::classes::tree::SignalsOfTree;
use godot::classes::{Camera3D, Input, PhysicsDirectSpaceState3D, PhysicsRayQueryParameters3D};
use godot::prelude::*;
use godot::register::GodotClass;

use crate::autoloads::global_signals::{self, GlobalSignals};

#[derive(GodotClass)]
#[class(base=Node3D)]
pub struct Gun {
    #[export_group(name = "Amunition")]
    #[export]
    magazine_size: i32,
    #[export]
    maximum_ammo: i32,
    #[export]
    reload_delay: i32,
    #[export]
    shooting_range: f32,
    #[export]
    shoot_delay: f32,

    magazine_ammo_count: i32,
    total_ammo_count: i32,
    is_reloading: bool,
    shoot_time_gone: f64,

    #[export]
    player_camera: Option<Gd<Camera3D>>,

    base: Base<Node3D>,
}

#[godot_api]
impl Gun {
    #[func]
    fn shoot(&mut self, delta: f64) {
        self.shoot_time_gone += delta;
        let Some(camera): Option<&Gd<Camera3D>> = self.player_camera.as_ref() else {
            return;
        };

        let Some(mut space_state): Option<Gd<PhysicsDirectSpaceState3D>> = camera
            .get_world_3d()
            .and_then(|world| world.get_direct_space_state())
        else {
            return;
        };

        let ray_start: Vector3 = camera.get_global_position();
        let ray_direction: Vector3 = camera.get_global_basis().col_c();

        let ray_end: Vector3 = ray_start + ray_direction.normalized() * self.shooting_range;

        let Some(mut query) = PhysicsRayQueryParameters3D::create(ray_start, ray_end) else {
            return;
        };

        query.set_collide_with_bodies(true);
        query.set_collide_with_areas(false);
        let result = space_state.intersect_ray(&query);
        godot_print!("{result}");
    }

    #[func]
    fn remove_bullet(&mut self) {
        self.magazine_ammo_count -= 1;
        self.total_ammo_count -= 1;

        // GlobalSignals::ammo_updated(self.magazine_ammo_count, self.total_ammo_count);
        GlobalSignals::emit_ammo_updated(
            &self.base(),
            self.magazine_ammo_count,
            self.total_ammo_count,
        );

        if self.magazine_ammo_count <= 0 && self.total_ammo_count <= 0 {
            self.reload();
        }
    }

    #[func]
    fn reload(&mut self) {
        self.is_reloading = true;

        self.magazine_ammo_count = if self.magazine_size < self.total_ammo_count {
            self.magazine_ammo_count
        } else {
            self.total_ammo_count
        };

        self.base()
            .get_tree()
            .create_timer(self.reload_delay as f64)
            .signals()
            .timeout();

        self.is_reloading = false
    }
}

#[godot_api]
impl INode3D for Gun {
    fn init(base: Base<Node3D>) -> Self {
        Self {
            shooting_range: 30.0,
            player_camera: None,
            base,
            magazine_size: 0,
            maximum_ammo: 0,
            reload_delay: 0,
            shoot_delay: 0.01,
            shoot_time_gone: 0.0,
            magazine_ammo_count: 0,
            total_ammo_count: 0,
            is_reloading: false,
        }
    }

    fn ready(&mut self) {
        self.magazine_ammo_count = self.magazine_size;
        self.total_ammo_count = self.maximum_ammo;
    }

    fn process(&mut self, delta: f64) {
        let input = Input::singleton();
        if input.is_action_pressed("fire") {
            self.shoot(delta);
            self.remove_bullet();
        }
    }
}
