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

// 32: welder

/// How long the seam should be, in centimetres.
pub fn seam_length() -> f64 { get(c"seam_length").unwrap() }
/// How far along the seam the torch is, starts at 0, in millimetres.
pub fn torch_position() -> f64 { get(c"torch_position").unwrap() }
/// How much shielding gas flows, in litres per minute.
pub fn gas_flow() -> f64 { get(c"gas_flow").unwrap() }
pub fn arc_burning() -> bool { get(c"arc_burning").unwrap() != 0.0 }
/// The curtain that protects people's eyes.
pub fn curtain_closed() -> bool { get(c"curtain_closed").unwrap() != 0.0 }
/// Stays on until the next call.
pub fn set_torch(on: bool) { unsafe { sim_put(c"set_torch".as_ptr(), on as i32 as f64) } }
/// Stays on until the next call.
pub fn set_gas_valve(open: bool) { unsafe { sim_put(c"set_gas_valve".as_ptr(), open as i32 as f64) } }
/// In millimetres per second. Stays on until the next call.
pub fn set_torch_speed(speed: f64) { unsafe { sim_put(c"set_torch_speed".as_ptr(), speed) } }
