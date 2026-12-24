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

// 24: arm

/// Where to put the part down, in centimetres.
pub fn drop_position() -> f64 { get(c"drop_position").unwrap() }
/// How far the arm is to the side, starts at 0, in millimetres.
pub fn arm_position() -> f64 { get(c"arm_position").unwrap() }
/// Starts at 0, on the part. The ground is at 0 everywhere, in millimetres.
pub fn arm_height() -> f64 { get(c"arm_height").unwrap() }
/// How hard the cup sucks, 0 is not at all, in kilopascals.
pub fn vacuum() -> Option<f64> { get(c"vacuum").map(|v| v) }
/// Stays on until the next call.
pub fn set_vacuum_pump(on: bool) { unsafe { sim_put(c"set_vacuum_pump".as_ptr(), on as i32 as f64) } }
/// True lets air into the cup, so that it lets go fast. Stays on until the next call.
pub fn set_vent(open: bool) { unsafe { sim_put(c"set_vent".as_ptr(), open as i32 as f64) } }
/// Positive is up, in millimetres per second. Stays on until the next call.
pub fn set_arm_lift(speed: f64) { unsafe { sim_put(c"set_arm_lift".as_ptr(), speed) } }
/// Positive is towards the drop position, in millimetres per second. Stays on until the next call.
pub fn set_arm_slide(speed: f64) { unsafe { sim_put(c"set_arm_slide".as_ptr(), speed) } }
