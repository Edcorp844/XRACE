use godot::classes::{IVehicleBody3D, Input, VehicleBody3D, VehicleWheel3D};
use godot::global::move_toward;
use godot::prelude::*;

#[derive(GodotClass)]
#[class(base=VehicleBody3D)]
pub struct BasicVehicle {
    // Input
    throttle: f32,
    steering_input: f32,
    handbrake: bool,

    #[export_group(name = "Focus")]
    #[export]
    player_focus: bool,

    // Speed
    #[export_group(name = "Speed")]
    #[export]
    maximum_speed: f32,
    #[export]
    acceleration: f32,
    vehicle_linear_velocity: f32,

    // Steering & Brake
    #[export_group(name = "Steering & Brake")]
    #[export]
    steering_speed: f32,
    #[export]
    maximum_steering_angle: f32,
    #[export]
    handbrake_force: f32,

    // Wheels
    #[export_group(name = "Wheel")]
    #[export]
    front_left_wheel: Option<Gd<VehicleWheel3D>>,
    #[export]
    front_right_wheel: Option<Gd<VehicleWheel3D>>,
    #[export]
    rear_left_wheel: Option<Gd<VehicleWheel3D>>,
    #[export]
    rear_right_wheel: Option<Gd<VehicleWheel3D>>,

    // Suspension
    #[export_group(name = "Suspension Setting")]
    #[export]
    wheel_friction: f32,
    #[export]
    suspension_stiff_value: f32,

    // Stability
    #[export_group(name = "Stability Control")]
    #[export]
    roll_influence: f32,
    #[export]
    anti_roll_force: f32, // used for both damping + bar
    #[export]
    downforce_factor: f32,
    #[export]
    center_of_mass_offset: f32, // how much to lower COM (negative Y)

    base: Base<VehicleBody3D>,
}

#[godot_api]
impl BasicVehicle {
    fn get_wheels(&self) -> [Option<Gd<VehicleWheel3D>>; 4] {
        [
            self.front_left_wheel.clone(),
            self.front_right_wheel.clone(),
            self.rear_left_wheel.clone(),
            self.rear_right_wheel.clone(),
        ]
    }

    fn handle_anti_roll(&mut self) {
        // Extract everything we need *before* taking a mutable borrow
        let center_of_mass_offset = self.center_of_mass_offset;
        let anti_roll_force = self.anti_roll_force;
        let downforce_factor = self.downforce_factor;
        let roll_influence = self.roll_influence;

        let (basis, angular_velocity, linear_velocity) = {
            let base = self.base();
            (
                base.get_global_transform().basis,
                base.get_angular_velocity(),
                base.get_linear_velocity(),
            )
        };

        let forward = -basis.col_c();
        let up = basis.col_b();

        // -------------------------------------------------
        // 1. Angular velocity damping (roll axis)
        // -------------------------------------------------
        let roll_velocity = angular_velocity.dot(forward);
        let damping_torque = -forward * roll_velocity * anti_roll_force * 1.8;

        // -------------------------------------------------
        // 2. Classic anti-roll bar (left vs right travel)
        // -------------------------------------------------
        let mut left_travel = 0.0;
        let mut right_travel = 0.0;
        let mut axle_count = 0;

        if let (Some(fl), Some(fr)) = (&self.front_left_wheel, &self.front_right_wheel) {
            left_travel += fl.get_suspension_travel();
            right_travel += fr.get_suspension_travel();
            axle_count += 1;
        }
        if let (Some(rl), Some(rr)) = (&self.rear_left_wheel, &self.rear_right_wheel) {
            left_travel += rl.get_suspension_travel();
            right_travel += rr.get_suspension_travel();
            axle_count += 1;
        }

        let mut bar_torque = Vector3::ZERO;
        if axle_count > 0 {
            let avg_left = left_travel / axle_count as f32;
            let avg_right = right_travel / axle_count as f32;
            let difference = avg_left - avg_right;

            let force = difference * anti_roll_force * 12.0;
            bar_torque = forward * force;
        }

        // -------------------------------------------------
        // 3. Downforce
        // -------------------------------------------------
        let downforce = -up * linear_velocity.length() * downforce_factor;

        // Apply everything
        {
            let mut base = self.base_mut();
            base.apply_torque(damping_torque + bar_torque);
            base.apply_central_force(downforce);

            // Lower the center of mass
            if center_of_mass_offset != 0.0 {
                base.set_center_of_mass_mode(
                    godot::classes::rigid_body_3d::CenterOfMassMode::CUSTOM,
                );
                base.set_center_of_mass(Vector3::new(0.0, center_of_mass_offset, 0.0));
            }
        }

        // Roll influence on wheels
        for mut wheel in self.get_wheels() {
            if let Some(w) = wheel.as_mut() {
                w.set_roll_influence(roll_influence);
            }
        }
    }
}

#[godot_api]
impl IVehicleBody3D for BasicVehicle {
    fn init(base: Base<VehicleBody3D>) -> Self {
        Self {
            throttle: 0.0,
            steering_input: 0.0,
            handbrake: false,

            player_focus: false,

            maximum_speed: 50.0,
            acceleration: 500.0,
            vehicle_linear_velocity: 0.0,

            steering_speed: 1.5,
            maximum_steering_angle: 0.65,
            handbrake_force: 5.0,

            front_left_wheel: None,
            front_right_wheel: None,
            rear_left_wheel: None,
            rear_right_wheel: None,

            wheel_friction: 11.0,
            suspension_stiff_value: 55.0,

            // Stronger defaults against tilting
            roll_influence: 0.08, // lower = less body roll
            anti_roll_force: 12.0,
            downforce_factor: 30.0,
            center_of_mass_offset: -0.35, // lower the COM (try -0.25 to -0.5)

            base,
        }
    }

    fn process(&mut self, _delta: f64) {
        let friction = self.wheel_friction;
        let stiffness = self.suspension_stiff_value;

        for mut wheel in self.get_wheels() {
            if let Some(w) = wheel.as_mut() {
                w.set_friction_slip(friction);
                w.set_suspension_stiffness(stiffness);
            }
        }
    }

    fn physics_process(&mut self, delta: f64) {
        let input = Input::singleton();

        self.throttle =
            input.get_action_strength("accelerate") - input.get_action_strength("brake");
        self.steering_input =
            input.get_action_strength("steer_right") - input.get_action_strength("steer_left");
        self.handbrake = input.is_action_pressed("handbrake");

        if self.player_focus {
            // Steering
            let current_steering = self.base().get_steering();
            let target_steering = -self.steering_input * self.maximum_steering_angle;
            let new_steering = move_toward(
                current_steering as f64,
                target_steering as f64,
                delta * self.steering_speed as f64,
            ) as f32;

            // Engine force
            self.vehicle_linear_velocity = self.base().get_linear_velocity().length();
            let speed_factor = 1.0 - (self.vehicle_linear_velocity / self.maximum_speed).min(1.0);
            let engine_force = self.throttle * self.acceleration * speed_factor;

            let brake = if self.handbrake {
                self.handbrake_force
            } else {
                0.0
            };

            {
                let mut base = self.base_mut();
                base.set_engine_force(engine_force);
                base.set_steering(new_steering);
                base.set_brake(brake);
            }
        }
        self.handle_anti_roll();
    }
}
