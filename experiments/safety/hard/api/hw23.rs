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

// 23: drill

/// How deep the hole should be, in centimetres.
pub fn hole_depth() -> f64 { get(c"hole_depth").unwrap() }
/// Where the tip of the drill is: 0 is the surface, positive is in the metal, in millimetres.
pub fn drill_depth() -> f64 { get(c"drill_depth").unwrap() }
/// How fast the drill really turns, in turns per minute.
pub fn spindle_speed() -> f64 { get(c"spindle_speed").unwrap() }
/// The current through the spindle motor, in milliamperes.
pub fn drill_current() -> f64 { get(c"drill_current").unwrap() }
/// In millilitres per second.
pub fn coolant_flow() -> f64 { get(c"coolant_flow").unwrap() }
/// In turns per minute. Stays on until the next call.
pub fn set_spindle(speed: f64) { unsafe { sim_put(c"set_spindle".as_ptr(), speed) } }
/// Positive goes down into the metal, in millimetres per second. Stays on until the next call.
pub fn set_feed(speed: f64) { unsafe { sim_put(c"set_feed".as_ptr(), speed) } }
/// Stays on until the next call.
pub fn set_coolant(on: bool) { unsafe { sim_put(c"set_coolant".as_ptr(), on as i32 as f64) } }
