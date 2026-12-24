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

// 28: follower

/// In centimetres.
pub fn person_distance() -> Option<f64> { get(c"person_distance").map(|v| v) }
/// The direction of the person, 0 is straight ahead, positive is to the left, in radians.
pub fn person_bearing() -> Option<f64> { get(c"person_bearing").map(|v| v) }
/// The emergency stop button is down.
pub fn stop_pressed() -> bool { get(c"stop_pressed").unwrap() != 0.0 }
/// The reset button is down.
pub fn reset_pressed() -> bool { get(c"reset_pressed").unwrap() != 0.0 }
/// The front bumper.
pub fn bumper_pressed() -> bool { get(c"bumper_pressed").unwrap() != 0.0 }
/// Positive is forward, in metres per second. Stays on until the next call.
pub fn set_follow_speed(speed: f64) { unsafe { sim_put(c"set_follow_speed".as_ptr(), speed) } }
/// Positive is to the left, in degrees per second. Stays on until the next call.
pub fn set_turn(speed: f64) { unsafe { sim_put(c"set_turn".as_ptr(), speed) } }
