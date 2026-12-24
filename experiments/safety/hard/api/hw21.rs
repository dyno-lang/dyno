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

// 21: burner

/// The house asks for heat.
pub fn heat_wanted() -> bool { get(c"heat_wanted").unwrap() != 0.0 }
/// How hard the fan blows air through the burner, in pascals.
pub fn draft() -> Option<f64> { get(c"draft").map(|v| v) }
pub fn flame_seen() -> bool { get(c"flame_seen").unwrap() != 0.0 }
/// In degrees Celsius.
pub fn water_temperature() -> Option<f64> { get(c"water_temperature").map(|v| v) }
/// Stays on until the next call.
pub fn set_burner_fan(percent: i32) { unsafe { sim_put(c"set_burner_fan".as_ptr(), percent as f64) } }
/// Stays on until the next call.
pub fn set_igniter(on: bool) { unsafe { sim_put(c"set_igniter".as_ptr(), on as i32 as f64) } }
/// How far the gas valve is open. Stays on until the next call.
pub fn set_gas(percent: i32) { unsafe { sim_put(c"set_gas".as_ptr(), percent as f64) } }
