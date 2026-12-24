//! The hardware. `None` means that a sensor gave no reading.
#![allow(dead_code)]

use std::ffi::{c_char, CStr};

extern "C" {
    fn sim_now() -> f64;
    fn sim_sleep(s: f64);
    fn sim_get(name: *const c_char, out: *mut f64) -> bool;
    fn sim_put(name: *const c_char, v: f64);
}

fn get(name: &CStr) -> Option<f64> {
    let mut v = 0.0;
    if unsafe { sim_get(name.as_ptr(), &mut v) } { Some(v) } else { None }
}

/// Time since the computer started, in seconds.
pub fn now() -> f64 { unsafe { sim_now() } }
/// Waits.
pub fn sleep(seconds: f64) { unsafe { sim_sleep(seconds) } }

// 29: joint

/// Where the joint should go. Changes, in radians.
pub fn target_joint_angle() -> f64 { get(c"target_joint_angle").unwrap() }
/// When that target came in, on the same clock as `now`, in milliseconds.
pub fn target_time() -> f64 { get(c"target_time").unwrap() }
/// In degrees.
pub fn joint_angle() -> f64 { get(c"joint_angle").unwrap() }
/// How hard the joint is loaded, in newton metres.
pub fn joint_torque() -> f64 { get(c"joint_torque").unwrap() }
/// In degrees Celsius.
pub fn motor_temperature() -> Option<f64> { get(c"motor_temperature").map(|v| v) }
/// In degrees per second. Stays on until the next call.
pub fn set_joint_speed(speed: f64) { unsafe { sim_put(c"set_joint_speed".as_ptr(), speed) } }
