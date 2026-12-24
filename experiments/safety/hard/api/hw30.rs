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

// 30: boiler

/// In millimetres.
pub fn water_level() -> Option<f64> { get(c"water_level").map(|v| v) }
/// 1 bar when the boiler is cold, in bar.
pub fn steam_pressure() -> f64 { get(c"steam_pressure").unwrap() }
/// Stays on until the next call.
pub fn set_boiler_heater(percent: i32) { unsafe { sim_put(c"set_boiler_heater".as_ptr(), percent as f64) } }
/// Lets fresh water in. Stays on until the next call.
pub fn set_water_feed(on: bool) { unsafe { sim_put(c"set_water_feed".as_ptr(), on as i32 as f64) } }
/// True lets steam out. Stays on until the next call.
pub fn set_relief(open: bool) { unsafe { sim_put(c"set_relief".as_ptr(), open as i32 as f64) } }
