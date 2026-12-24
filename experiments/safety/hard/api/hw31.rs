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

// 31: cutter

/// How long every piece should be, in centimetres.
pub fn piece_length() -> f64 { get(c"piece_length").unwrap() }
/// How many pieces to cut.
pub fn piece_count() -> i32 { get(c"piece_count").unwrap() as i32 }
/// How far the belt has moved, starts at 0, where the last cut was, in millimetres.
pub fn belt_position() -> f64 { get(c"belt_position").unwrap() }
/// How fast the belt really moves, in centimetres per second.
pub fn belt_speed() -> f64 { get(c"belt_speed").unwrap() }
/// The blade is all the way up.
pub fn blade_is_up() -> bool { get(c"blade_is_up").unwrap() != 0.0 }
/// The blade is all the way down, and the cut is made.
pub fn blade_is_down() -> bool { get(c"blade_is_down").unwrap() != 0.0 }
/// A hand is close to the blade.
pub fn hand_near() -> bool { get(c"hand_near").unwrap() != 0.0 }
/// In centimetres per second. Stays on until the next call.
pub fn set_belt(speed: f64) { unsafe { sim_put(c"set_belt".as_ptr(), speed) } }
/// True presses the blade down, false raises it. Stays on until the next call.
pub fn set_blade(down: bool) { unsafe { sim_put(c"set_blade".as_ptr(), down as i32 as f64) } }
