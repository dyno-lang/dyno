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

// 27: bed

/// The button that raises the bed.
pub fn up_pressed() -> bool { get(c"up_pressed").unwrap() != 0.0 }
/// The button that lowers it.
pub fn down_pressed() -> bool { get(c"down_pressed").unwrap() != 0.0 }
pub fn something_under_bed() -> bool { get(c"something_under_bed").unwrap() != 0.0 }
/// In millimetres.
pub fn bed_height() -> f64 { get(c"bed_height").unwrap() }
/// 0 is flat, in radians.
pub fn back_angle() -> f64 { get(c"back_angle").unwrap() }
/// In degrees.
pub fn target_back_angle() -> f64 { get(c"target_back_angle").unwrap() }
/// Positive is up, in millimetres per second. Stays on until the next call.
pub fn set_bed_height_speed(speed: f64) { unsafe { sim_put(c"set_bed_height_speed".as_ptr(), speed) } }
/// Positive raises the back, in degrees per second. Stays on until the next call.
pub fn set_back_speed(speed: f64) { unsafe { sim_put(c"set_back_speed".as_ptr(), speed) } }
