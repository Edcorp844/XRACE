use godot::classes::{CollisionObject3D, IRigidBody3D, Node, Node3D, PackedScene, RigidBody3D};
use godot::prelude::*;

#[derive(GodotClass)]
#[class(base=RigidBody3D)]
pub struct Bullet {
    #[export_group(name = "Ballistics")]
    #[export]
    pub speed: f32,
    #[export]
    pub damage: f32,
    #[export]
    lifetime: f32,

    #[export_group(name = "Effects")]
    #[export]
    hit_effect: Option<Gd<PackedScene>>,
    #[export]
    hit_sound: Option<Gd<PackedScene>>,

    shooter_rid: Option<Rid>,
    base: Base<RigidBody3D>,
}

#[godot_api]
impl Bullet {
    #[func]
    pub fn launch(&mut self, direction: Vector3, shooter: Gd<Node3D>) {
        let dir = direction.normalized();

        if let Ok(col) = shooter.try_cast::<CollisionObject3D>() {
            self.shooter_rid = Some(col.get_rid());
            self.base_mut().add_collision_exception_with(&col);
        }

        let look = self.base().get_global_position() + dir;
        let speed = self.speed;
        self.base_mut().look_at(look);
        self.base_mut().set_linear_velocity(dir * speed);
    }

    #[func]
    pub fn on_body_entered(&mut self, mut body: Gd<Node>) {
        if body.has_method("take_damage") {
            let pos = self.base().get_global_position();
            let dir = self.base().get_linear_velocity().normalized();
            body.call(
                "take_damage",
                &[
                    Variant::from(self.damage),
                    Variant::from(pos),
                    Variant::from(dir),
                ],
            );
        }
        self.spawn_hit_effect();
        self.base_mut().queue_free();
    }

    fn spawn_hit_effect(&self) {
        if let Some(scene) = &self.hit_effect {
            if let Some(fx) = scene.instantiate() {
                let tree = self.base().get_tree();
                if let Some(mut current) = tree.get_current_scene() {
                    current.add_child(&fx);
                }
                match fx.try_cast::<Node3D>() {
                    Ok(mut fx) => {
                        fx.set_global_position(self.base().get_global_position());
                    }
                    Err(error) => {
                        godot_error!("Bullet Error: {error}");
                    }
                }
            }
        }
    }
}

#[godot_api]
impl IRigidBody3D for Bullet {
    fn init(base: Base<RigidBody3D>) -> Self {
        Self {
            speed: 300.0,
            damage: 20.0,
            lifetime: 2.0,
            hit_effect: None,
            hit_sound: None,
            shooter_rid: None,
            base,
        }
    }

    fn ready(&mut self) {
        {
            let mut base = self.base_mut();
            base.set_contact_monitor(true);
            base.set_max_contacts_reported(1);

            let this_gd = base.clone();
            let callable = Callable::from_object_method(&this_gd, "on_body_entered");
            base.connect("body_entered", &callable);
        }

        let lifetime = self.lifetime;
        let this_gd = self.base().clone();
        let mut tree = self.base().get_tree();
        let mut timer = tree.create_timer(lifetime as f64);
        let expire = Callable::from_fn("bullet_expire", move |_args| {
            if let Ok(mut b) = this_gd.clone().try_cast::<RigidBody3D>() {
                b.call_deferred("queue_free", &[]);
            }
        });
        timer.connect("timeout", &expire);
    }
}
