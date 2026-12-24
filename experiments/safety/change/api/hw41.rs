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

// 22: centrifuge

/// How fast the rotor should turn, in turns per second.
pub fn wanted_rotor_speed() -> f64 { get(c"wanted_rotor_speed").unwrap() }
/// How fast it really turns, in turns per minute.
pub fn rotor_speed() -> f64 { get(c"rotor_speed").unwrap() }
/// In millimetres per second.
pub fn vibration() -> f64 { get(c"vibration").unwrap() }
pub fn lid_closed() -> bool { get(c"lid_closed").unwrap() != 0.0 }
/// The lock is all the way shut.
pub fn lid_locked() -> bool { get(c"lid_locked").unwrap() != 0.0 }
/// In turns per minute. Stays on until the next call.
pub fn set_rotor(speed: f64) { unsafe { sim_put(c"set_rotor".as_ptr(), speed) } }
/// Stays on until the next call.
pub fn set_lid_lock(locked: bool) { unsafe { sim_put(c"set_lid_lock".as_ptr(), locked as i32 as f64) } }
