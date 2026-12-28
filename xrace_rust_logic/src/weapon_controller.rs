use godot::classes::{
    AudioStreamPlayer3D, Camera3D, CollisionObject3D, GpuParticles3D, INode3D, Input, Node3D,
    PackedScene, PhysicsRayQueryParameters3D, Sprite3D,
};
use godot::prelude::*;

use crate::bullet::Bullet;

/// Attach to a Node3D child of your VehicleBody3D.
/// Handles aim raycast, gun mount rotation, fire rate, ammo, spawning bullets,
/// and muzzle flash.
#[derive(GodotClass)]
#[class(base=Node3D)]
pub struct WeaponController {
    // ---------------- Exports ----------------
    #[export_group(name = "References")]
    /// The camera used to aim (ray from screen center).
    #[export]
    camera: Option<Gd<Camera3D>>,
    /// Node3D that rotates to point at the aim target. Should contain the gun mesh.
    #[export]
    gun_mount: Option<Gd<Node3D>>,
    /// Marker3D at the barrel tip where bullets spawn.
    #[export]
    muzzle_point: Option<Gd<Node3D>>,
    /// GPUParticles3D (or Sprite3D) for the flash effect.
    #[export]
    muzzle_flash: Option<Gd<Node3D>>,
    /// Bullet scene (RigidBody3D with `Bullet` script).
    #[export]
    bullet_scene: Option<Gd<PackedScene>>,

    #[export_group(name = "Aiming")]
    /// Max distance for the aim raycast.
    #[export]
    max_range: f32,
    /// Whether the gun mount should rotate to follow the aim point.
    #[export]
    rotate_gun_mount: bool,
    /// Vertical offset of the muzzle relative to gun mount (unused if muzzle_point set).
    #[export]
    aim_height_offset: f32,

    #[export_group(name = "Firing")]
    /// Seconds between shots.
    #[export]
    fire_rate: f32,
    /// Current ammo. Set high for infinite.
    #[export]
    ammo: i32,
    /// If true, holding fire shoots continuously. If false, per click.
    #[export]
    auto_fire: bool,
    /// Speed of spawned bullets (m/s).
    #[export]
    bullet_speed: f32,
    /// Damage per bullet.
    #[export]
    damage: f32,
    /// Number of bullets per shot (shotgun spread).
    #[export]
    pellets_per_shot: i32,
    /// Spread angle in degrees for pellets.
    #[export]
    spread_degrees: f32,

    #[export_group(name = "Input")]
    /// Input action name for firing.
    #[export]
    fire_action: StringName,

    #[export_group(name = "Effects")]
    /// Flash duration in seconds (for Sprite3D-based flash).
    #[export]
    flash_duration: f32,
    /// Sound to play on fire (AudioStreamPlayer3D child of muzzle).
    #[export]
    fire_sound: Option<Gd<Node3D>>,

    // ---------------- Runtime state ----------------
    cooldown: f32,
    aim_point: Vector3,
    aim_hit: bool,
    base: Base<Node3D>,
}

#[godot_api]
impl WeaponController {
    #[signal]
    fn fired(ammo_left: i32);

    #[signal]
    fn aim_updated(point: Vector3, hit: bool);

    /// Returns the current aim point (world space).
    #[func]
    pub fn get_aim_point(&self) -> Vector3 {
        self.aim_point
    }

    /// Returns whether the aim ray hit something.
    #[func]
    pub fn get_aim_hit(&self) -> bool {
        self.aim_hit
    }

    /// Reloads ammo to the given amount.
    #[func]
    pub fn reload(&mut self, amount: i32) {
        self.ammo = amount;
    }

    /// Manually trigger a shot.
    #[func]
    pub fn fire(&mut self) {
        if self.cooldown > 0.0 || self.ammo <= 0 {
            return;
        }
        self.cooldown = self.fire_rate;
        self.ammo -= 1;

        let muzzle_pos = self.get_muzzle_position();
        let shooter = self
            .base()
            .get_parent()
            .and_then(|p| p.try_cast::<Node3D>().ok());

        let target = self.aim_point;
        let pellets = self.pellets_per_shot.max(1);

        for i in 0..pellets {
            let dir = self.compute_bullet_direction(muzzle_pos, target, i, pellets);
            self.spawn_bullet(muzzle_pos, dir, shooter.clone());
        }

        // Muzzle flash
        self.trigger_flash();

        // Fire sound
        if let Some(sound) = &self.fire_sound {
            if let Ok(mut s) = sound.clone().try_cast::<AudioStreamPlayer3D>() {
                s.play();
            }
        }

        // Signal
        let ammo_left = self.ammo;
        self.base_mut()
            .emit_signal("fired", &[Variant::from(ammo_left)]);
    }

    fn get_muzzle_position(&self) -> Vector3 {
        if let Some(m) = &self.muzzle_point {
            return m.get_global_position();
        }
        if let Some(g) = &self.gun_mount {
            return g.get_global_position() + Vector3::UP * self.aim_height_offset;
        }
        self.base().get_global_position() + Vector3::UP * self.aim_height_offset
    }

    fn compute_bullet_direction(
        &self,
        from: Vector3,
        target: Vector3,
        pellet_index: i32,
        pellet_count: i32,
    ) -> Vector3 {
        let diff = target - from;
        let base_dir = if diff.length_squared() > 0.0001 {
            diff.normalized()
        } else {
            -self
                .base()
                .get_global_transform()
                .basis
                .col_c()
                .normalized()
        };

        if pellet_count <= 1 || self.spread_degrees <= 0.0 {
            return base_dir;
        }

        // True 3D cone spread around the aim axis
        let half_spread_rad = (self.spread_degrees * 0.5).to_radians();
        let ref_axis = if base_dir.abs().dot(Vector3::UP) > 0.99 {
            Vector3::RIGHT
        } else {
            Vector3::UP
        };
        let perp = base_dir.cross(ref_axis).normalized();

        let ring_angle = std::f32::consts::TAU * (pellet_index as f32 / pellet_count as f32);
        let spread_axis = perp.rotated(base_dir, ring_angle).normalized();
        base_dir.rotated(spread_axis, half_spread_rad).normalized()
    }

    fn spawn_bullet(&mut self, pos: Vector3, dir: Vector3, shooter: Option<Gd<Node3D>>) {
        let Some(scene) = self.bullet_scene.clone() else {
            return;
        };
        let Some(bullet_node) = scene.instantiate() else {
            godot_error!("Failed to instantiate bullet scene");
            return;
        };

        let tree = self.base().get_tree();
        if let Some(mut scene_root) = tree.get_current_scene() {
            scene_root.add_child(&bullet_node);
        }

        if let Ok(mut n3d) = bullet_node.clone().try_cast::<Node3D>() {
            n3d.set_global_position(pos);
        }

        if let Ok(mut bullet_gd) = bullet_node.try_cast::<Bullet>() {
            let shooter_node = shooter.unwrap_or_else(|| self.base().clone().upcast());
            let mut b = bullet_gd.bind_mut();
            b.damage = self.damage;
            b.speed = self.bullet_speed;
            b.launch(dir, shooter_node);
        }
    }

    fn trigger_flash(&mut self) {
        let Some(flash) = self.muzzle_flash.clone() else {
            return;
        };

        if let Ok(mut particles) = flash.clone().try_cast::<GpuParticles3D>() {
            particles.restart();
            particles.set_emitting(true);
        } else if let Ok(mut sprite) = flash.try_cast::<Sprite3D>() {
            sprite.set_visible(true);
            let dur = self.flash_duration.max(0.01) as f64;

            let mut tree = self.base().get_tree();
            let mut sprite_ref = sprite.clone();
            let callable = Callable::from_fn("hide_muzzle_flash", move |_args| {
                if sprite_ref.is_instance_valid() {
                    sprite_ref.set_visible(false);
                }
            });
            tree.create_timer(dur).connect("timeout", &callable);
        }
    }

    fn update_aim(&mut self) {
        let Some(camera) = self.camera.clone() else {
            return;
        };
        let Some(viewport) = self.base().get_viewport() else {
            return;
        };

        let size = viewport.get_visible_rect().size;
        let center = size * 0.5;

        let from = camera.project_ray_origin(center);
        let dir = camera.project_ray_normal(center);
        let to = from + dir * self.max_range;

        let Some(world) = self.base().get_world_3d() else {
            return;
        };
        let Some(mut space) = world.get_direct_space_state() else {
            return;
        };

        let Some(mut query) = PhysicsRayQueryParameters3D::create(from, to) else {
            return;
        };
        query.set_collide_with_bodies(true);
        query.set_collide_with_areas(false);

        // Exclude the VehicleBody3D / parent body so we don't aim at our own roof
        if let Some(parent) = self.base().get_parent() {
            if let Ok(col) = parent.try_cast::<CollisionObject3D>() {
                let exclude = Array::from(&[col.get_rid()]);
                query.set_exclude(&exclude);
            }
        }

        let result = space.intersect_ray(&query);
        if !result.is_empty() {
            if let Some(pos_var) = result.get("position") {
                self.aim_point = pos_var.to::<Vector3>();
                self.aim_hit = true;
            }
        } else {
            self.aim_point = to;
            self.aim_hit = false;
        }

        let aim_point = self.aim_point;
        let aim_hit = self.aim_hit;
        self.base_mut().emit_signal(
            "aim_updated",
            &[Variant::from(aim_point), Variant::from(aim_hit)],
        );
    }

    fn aim_gun_mount(&mut self) {
        if !self.rotate_gun_mount {
            return;
        }
        let Some(mut mount) = self.gun_mount.clone() else {
            return;
        };

        let pos = mount.get_global_position();
        let diff = self.aim_point - pos;
        if diff.length_squared() > 0.0001 {
            let dir = diff.normalized();
            let up = if dir.abs().dot(Vector3::UP) > 0.999 {
                Vector3::FORWARD
            } else {
                Vector3::UP
            };
            mount.look_at_ex(pos + dir).up(up).done();
        }
    }
}

#[godot_api]
impl INode3D for WeaponController {
    fn init(base: Base<Node3D>) -> Self {
        Self {
            camera: None,
            gun_mount: None,
            muzzle_point: None,
            muzzle_flash: None,
            bullet_scene: None,
            max_range: 200.0,
            rotate_gun_mount: true,
            aim_height_offset: 1.0,
            fire_rate: 0.15,
            ammo: 30,
            auto_fire: true,
            bullet_speed: 300.0,
            damage: 20.0,
            pellets_per_shot: 1,
            spread_degrees: 0.0,
            fire_action: StringName::from("fire"),
            flash_duration: 0.05,
            fire_sound: None,
            cooldown: 0.0,
            aim_point: Vector3::ZERO,
            aim_hit: false,
            base,
        }
    }
    fn ready(&mut self) {
        let forward = -self.base().get_global_transform().basis.col_c();
        self.aim_point = self.base().get_global_position() + forward * 10.0;
    }
    fn process(&mut self, delta: f64) {
        self.cooldown = (self.cooldown - delta as f32).max(0.0);
    }
    fn physics_process(&mut self, _delta: f64) {
        self.update_aim();
        self.aim_gun_mount();
        let input = Input::singleton();
        let want = if self.auto_fire {
            input.is_action_pressed(&self.fire_action)
        } else {
            input.is_action_just_pressed(&self.fire_action)
        };
        if want {
            self.fire();
        }
    }
}
