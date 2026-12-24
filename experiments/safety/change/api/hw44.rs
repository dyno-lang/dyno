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

// 25: forklift

/// How far to drive, in metres.
pub fn drive_distance() -> f64 { get(c"drive_distance").unwrap() }
/// How far the wheel has turned, starts at 0, in turns.
pub fn wheel_turns() -> f64 { get(c"wheel_turns").unwrap() }
/// In centimetres.
pub fn target_fork_height() -> f64 { get(c"target_fork_height").unwrap() }
/// In millimetres.
pub fn fork_height() -> f64 { get(c"fork_height").unwrap() }
/// The mass on the fork, in kilograms.
pub fn load_mass() -> f64 { get(c"load_mass").unwrap() }
/// How far it is to the next thing in front, in centimetres.
pub fn obstacle_distance() -> Option<f64> { get(c"obstacle_distance").map(|v| v) }
pub fn driver_seated() -> bool { get(c"driver_seated").unwrap() != 0.0 }
/// Positive is forward, in metres per second. Stays on until the next call.
pub fn set_drive(speed: f64) { unsafe { sim_put(c"set_drive".as_ptr(), speed) } }
/// Positive is up, in millimetres per second. Stays on until the next call.
pub fn set_fork(speed: f64) { unsafe { sim_put(c"set_fork".as_ptr(), speed) } }
