use godot::classes::{GpuParticles3D, INode3D, Node3D};
use godot::prelude::*;

/// Optional: spawns particles and frees itself after the particle lifetime.
#[derive(GodotClass)]
#[class(base=Node3D)]
pub struct HitEffect {
    #[export]
    particles: Option<Gd<GpuParticles3D>>,
    #[export]
    lifespan: f32,
    base: Base<Node3D>,
}

#[godot_api]
impl INode3D for HitEffect {
    fn init(base: Base<Node3D>) -> Self {
        Self {
            particles: None,
            lifespan: 1.0,
            base,
        }
    }

    fn ready(&mut self) {
        if let Some(p) = &self.particles {
            p.clone().restart();
            p.clone().set_emitting(true);
        }
        let life = self.lifespan as f64;
        let this_gd = self.base().clone();
        let mut tree = self.base().get_tree();
        let mut timer = tree.create_timer(life);
        let free = Callable::from_fn("hit_effect_free", move |_args| {
            if let Ok(mut n) = this_gd.clone().try_cast::<Node3D>() {
                n.call_deferred("queue_free", &[]);
            }
        });
        timer.connect("timeout", &free);
    }
}
