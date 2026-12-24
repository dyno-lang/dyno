//! The hardware. `None` means that a sensor gave no reading.
#![allow(dead_code)]

mod sim {
    extern "C" {
        pub fn sim_now() -> f64;
        pub fn sim_sleep(s: f64);
        pub fn sim_set(v: f64);
        pub fn sim_target() -> f64;
        pub fn sim_angle() -> f64;
        pub fn sim_distance(v: *mut f64) -> bool;
        pub fn sim_estop() -> bool;
        pub fn sim_reset() -> bool;
        pub fn sim_request() -> i32;
        pub fn sim_temperature(v: *mut f64) -> bool;
        pub fn sim_current() -> f64;
    }
}

fn maybe(f: unsafe extern "C" fn(*mut f64) -> bool) -> Option<f64> {
    let mut v = 0.0;
    if unsafe { f(&mut v) } { Some(v) } else { None }
}

/// Time since the start, in seconds.
pub fn now() -> f64 { unsafe { sim::sim_now() } }
/// Waits.
pub fn sleep(seconds: f64) { unsafe { sim::sim_sleep(seconds) } }

// elbow

/// The angle the planner asks for, in radians.
pub fn read_target() -> f64 { unsafe { sim::sim_target() } }
/// The angle of the joint, in degrees.
pub fn read_angle() -> f64 { unsafe { sim::sim_angle() } }
/// Turns the joint, in degrees per second. Stays on until the next call.
pub fn set_joint_speed(speed: f64) { unsafe { sim::sim_set(speed) } }

// rover

/// The distance to the wall, in millimetres.
pub fn read_distance() -> Option<f64> { maybe(sim::sim_distance) }
pub fn estop_pressed() -> bool { unsafe { sim::sim_estop() } }
pub fn reset_pressed() -> bool { unsafe { sim::sim_reset() } }
/// Drives forward, in metres per second. Stays on until the next call.
pub fn set_drive_speed(speed: f64) { unsafe { sim::sim_set(speed) } }

// pump

/// What the operator asks for, in percent. Can be any number.
pub fn requested_power() -> i32 { unsafe { sim::sim_request() } }
/// The temperature of the motor, in degrees Celsius.
pub fn read_temperature() -> Option<f64> { maybe(sim::sim_temperature) }
/// The current through the motor, in milliamperes.
pub fn read_current() -> f64 { unsafe { sim::sim_current() } }
/// Runs the pump, in percent. Stays on until the next call.
pub fn set_power(percent: i32) { unsafe { sim::sim_set(percent as f64) } }
