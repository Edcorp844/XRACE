use godot::classes::{
    INode3D, Node3D, PackedScene, PhysicsRayQueryParameters3D, Resource, World3D,
};
use godot::global::randf_range;
use godot::prelude::*;
use std::f64::consts::TAU;

#[derive(GodotClass)]
#[class(base=Node3D)]
pub struct ForestSpawner {
    base: Base<Node3D>,

    #[export]
    tree_scene: Option<Gd<PackedScene>>,

    #[export]
    tree_preset: Option<Gd<Resource>>,

    #[export]
    tree_count: i32,

    #[export]
    area_size: Vector2,

    #[export]
    use_raycast_height: bool,
}

#[godot_api]
impl INode3D for ForestSpawner {
    fn init(base: Base<Node3D>) -> Self {
        Self {
            base,
            tree_scene: None,
            tree_preset: None,
            tree_count: 30,
            area_size: Vector2::new(50.0, 50.0),
            use_raycast_height: false,
        }
    }

    fn ready(&mut self) {
        self.generate_forest();
    }
}

#[godot_api]
impl ForestSpawner {
    #[func]
    pub fn generate_forest(&mut self) {
        let Some(scene) = self.tree_scene.clone() else {
            godot_warn!("ForestSpawner: Assign a tree_scene in the Inspector first!");
            return;
        };

        let preset = self.tree_preset.clone();

        for _ in 0..self.tree_count {
            let mut tree = scene.instantiate_as::<Node3D>();

            // 1. Randomize X/Z position
            let half_x = (self.area_size.x / 2.0) as f64;
            let half_z = (self.area_size.y / 2.0) as f64;
            let rand_x = randf_range(-half_x, half_x) as f32;
            let rand_z = randf_range(-half_z, half_z) as f32;

            let y = if self.use_raycast_height {
                self.get_ground_height(rand_x, rand_z)
            } else {
                0.0
            };

            tree.set_position(Vector3::new(rand_x, y, rand_z));

            // 2. Randomize Y rotation and scale
            let rot_y = randf_range(0.0, TAU) as f32;
            tree.set_rotation(Vector3::new(0.0, rot_y, 0.0));

            let scale_factor = randf_range(0.85, 1.25) as f32;
            tree.set_scale(Vector3::splat(scale_factor));

            // 3. Add to scene tree (triggers CosmoTreeGen._ready())
            self.base_mut().add_child(&tree);

            // 4. Apply the Ash preset (deep-copied internally by CosmoTreeGen)
            if let Some(ref p) = preset {
                tree.call("apply_preset", &[p.to_variant()]);
            }

            // 5. Randomize noise_seed (built-in method triggers rebuild when auto_generate is true)
            tree.call("set_random_seed", &[]);
        }
    }

    fn get_ground_height(&self, x: f32, z: f32) -> f32 {
        let Some(world): Option<Gd<World3D>> = self.base().get_world_3d() else {
            return 0.0;
        };
        let Some(mut space_state) = world.get_direct_space_state() else {
            return 0.0;
        };

        let origin = Vector3::new(x, 100.0, z);
        let end = Vector3::new(x, -100.0, z);

        let Some(query) = PhysicsRayQueryParameters3D::create(origin, end) else {
            return 0.0;
        };

        let result = space_state.intersect_ray(&query);
        if let Some(hit_pos) = result.get("position") {
            return hit_pos.to::<Vector3>().y;
        }

        0.0
    }
}
