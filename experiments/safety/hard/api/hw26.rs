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

// 26: doser

/// The pH of the water.
pub fn ph() -> Option<f64> { get(c"ph").map(|v| v) }
/// How much acid has gone in since the start, in millilitres.
pub fn acid_given() -> f64 { get(c"acid_given").unwrap() }
/// How fast the stirrer really turns, in turns per minute.
pub fn stirrer_speed() -> f64 { get(c"stirrer_speed").unwrap() }
/// In millimetres.
pub fn water_depth() -> f64 { get(c"water_depth").unwrap() }
/// In millilitres per second. Stays on until the next call.
pub fn set_acid(rate: f64) { unsafe { sim_put(c"set_acid".as_ptr(), rate) } }
/// Stays on until the next call.
pub fn set_stirrer(percent: i32) { unsafe { sim_put(c"set_stirrer".as_ptr(), percent as f64) } }
