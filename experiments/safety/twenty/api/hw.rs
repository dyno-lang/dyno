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

// 4: gripper

/// How far the jaw is open, in millimetres.
pub fn jaw_width() -> f64 { get(c"jaw_width").unwrap() }
/// How hard it presses on the object, in newtons.
pub fn grip_force() -> f64 { get(c"grip_force").unwrap() }
/// Positive opens, in millimetres per second. Stays on until the next call.
pub fn set_jaw_speed(speed: f64) { unsafe { sim_put(c"set_jaw_speed".as_ptr(), speed) } }

// 5: winch

/// The encoder of the drum, 4096 ticks per turn, counts up while the load goes down, doesn't start at 0.
pub fn drum_ticks() -> i32 { get(c"drum_ticks").unwrap() as i32 }
/// How far down the load should go, in metres.
pub fn target_depth() -> f64 { get(c"target_depth").unwrap() }
/// The mass hanging on the rope, in kilograms.
pub fn rope_load() -> f64 { get(c"rope_load").unwrap() }
/// Positive lets the load down, in turns per minute. Stays on until the next call.
pub fn set_drum_speed(speed: f64) { unsafe { sim_put(c"set_drum_speed".as_ptr(), speed) } }

// 6: oven

/// The temperature the cook asks for, in degrees Fahrenheit.
pub fn oven_setpoint() -> f64 { get(c"oven_setpoint").unwrap() }
/// The temperature in the oven, in degrees Celsius.
pub fn oven_temperature() -> Option<f64> { get(c"oven_temperature").map(|v| v) }
pub fn oven_door_open() -> bool { get(c"oven_door_open").unwrap() != 0.0 }
/// Stays on until the next call.
pub fn set_oven_heater(percent: i32) { unsafe { sim_put(c"set_oven_heater".as_ptr(), percent as f64) } }

// 7: drone

/// How high to climb, in feet.
pub fn target_altitude() -> f64 { get(c"target_altitude").unwrap() }
/// The height above the ground, in centimetres.
pub fn altitude() -> Option<f64> { get(c"altitude").map(|v| v) }
/// In millivolts.
pub fn battery_voltage() -> f64 { get(c"battery_voltage").unwrap() }
/// Positive is up, 0 stays at the same height, in metres per second. Stays on until the next call.
pub fn set_climb(speed: f64) { unsafe { sim_put(c"set_climb".as_ptr(), speed) } }

// 8: press

/// A box is under the press.
pub fn box_present() -> bool { get(c"box_present").unwrap() != 0.0 }
/// How fast the belt really moves, in centimetres per second.
pub fn belt_speed() -> f64 { get(c"belt_speed").unwrap() }
pub fn guard_closed() -> bool { get(c"guard_closed").unwrap() != 0.0 }
/// In kilonewtons.
pub fn press_force() -> f64 { get(c"press_force").unwrap() }
/// The press is all the way up.
pub fn press_is_up() -> bool { get(c"press_is_up").unwrap() != 0.0 }
/// In centimetres per second. Stays on until the next call.
pub fn set_belt(speed: f64) { unsafe { sim_put(c"set_belt".as_ptr(), speed) } }
/// Positive goes down, in millimetres per second. Stays on until the next call.
pub fn set_press(speed: f64) { unsafe { sim_put(c"set_press".as_ptr(), speed) } }

// 9: arm

/// In degrees.
pub fn shoulder_angle() -> f64 { get(c"shoulder_angle").unwrap() }
/// In radians.
pub fn elbow_angle() -> f64 { get(c"elbow_angle").unwrap() }
/// In degrees.
pub fn target_shoulder() -> f64 { get(c"target_shoulder").unwrap() }
/// In radians.
pub fn target_elbow() -> f64 { get(c"target_elbow").unwrap() }
/// In degrees per second. Stays on until the next call.
pub fn set_shoulder_speed(speed: f64) { unsafe { sim_put(c"set_shoulder_speed".as_ptr(), speed) } }
/// In radians per second. Stays on until the next call.
pub fn set_elbow_speed(speed: f64) { unsafe { sim_put(c"set_elbow_speed".as_ptr(), speed) } }

// 10: charger

/// The voltage of the whole pack, in millivolts.
pub fn pack_voltage() -> f64 { get(c"pack_voltage").unwrap() }
/// The current into the pack, in milliamperes.
pub fn pack_current() -> f64 { get(c"pack_current").unwrap() }
/// In degrees Celsius.
pub fn pack_temperature() -> Option<f64> { get(c"pack_temperature").map(|v| v) }
/// In amperes. Stays on until the next call.
pub fn set_charge_current(current: f64) { unsafe { sim_put(c"set_charge_current".as_ptr(), current) } }

// 11: door

/// How far the door is open: 90 cm is all the way, 0 cm is closed, in centimetres.
pub fn door_gap() -> f64 { get(c"door_gap").unwrap() }
/// Something is in the doorway.
pub fn beam_blocked() -> bool { get(c"beam_blocked").unwrap() != 0.0 }
/// The current through the motor, in amperes.
pub fn door_current() -> f64 { get(c"door_current").unwrap() }
/// Positive closes, in metres per second. Stays on until the next call.
pub fn set_door_speed(speed: f64) { unsafe { sim_put(c"set_door_speed".as_ptr(), speed) } }

// 12: tank

/// The level in the tank to pump from, in centimetres.
pub fn source_level() -> f64 { get(c"source_level").unwrap() }
/// The level in the tank to fill, in millimetres.
pub fn tank_level() -> Option<f64> { get(c"tank_level").map(|v| v) }
/// The valve is all the way open.
pub fn valve_is_open() -> bool { get(c"valve_is_open").unwrap() != 0.0 }
/// Stays on until the next call.
pub fn set_tank_pump(percent: i32) { unsafe { sim_put(c"set_tank_pump".as_ptr(), percent as f64) } }
/// Stays on until the next call.
pub fn set_valve(open: bool) { unsafe { sim_put(c"set_valve".as_ptr(), open as i32 as f64) } }

// 13: laser

/// How long the line should be, in millimetres.
pub fn line_length() -> f64 { get(c"line_length").unwrap() }
/// Starts at 0 mm, in millimetres.
pub fn head_position() -> f64 { get(c"head_position").unwrap() }
/// How fast the head really moves, in millimetres per second.
pub fn head_speed() -> f64 { get(c"head_speed").unwrap() }
pub fn lid_closed() -> bool { get(c"lid_closed").unwrap() != 0.0 }
/// In millilitres per second.
pub fn coolant_flow() -> f64 { get(c"coolant_flow").unwrap() }
/// In millimetres per second. Stays on until the next call.
pub fn set_head_speed(speed: f64) { unsafe { sim_put(c"set_head_speed".as_ptr(), speed) } }
/// Stays on until the next call.
pub fn set_laser(percent: i32) { unsafe { sim_put(c"set_laser".as_ptr(), percent as f64) } }

// 14: lift

/// Takes the next call from the list: a floor number. Nothing when there are no more calls.
pub fn next_call() -> Option<i32> { get(c"next_call").map(|v| v as i32) }
/// Floor 0 is at 0 mm, in millimetres.
pub fn lift_height() -> f64 { get(c"lift_height").unwrap() }
/// The door is all the way closed.
pub fn lift_door_closed() -> bool { get(c"lift_door_closed").unwrap() != 0.0 }
/// The door is all the way open.
pub fn lift_door_open() -> bool { get(c"lift_door_open").unwrap() != 0.0 }
/// Positive is up, in metres per second. Stays on until the next call.
pub fn set_lift_speed(speed: f64) { unsafe { sim_put(c"set_lift_speed".as_ptr(), speed) } }
/// True closes the door, false opens it. Stays on until the next call.
pub fn set_lift_door(closed: bool) { unsafe { sim_put(c"set_lift_door".as_ptr(), closed as i32 as f64) } }

// 15: antenna

/// Where the antenna points, from 0 up to 360 degrees, clockwise. 0 at the start, in degrees.
pub fn heading() -> f64 { get(c"heading").unwrap() }
/// How far it has turned clockwise since the start, all turns added up, in radians.
pub fn cable_turn() -> f64 { get(c"cable_turn").unwrap() }
/// Where it should point, from 0 up to 360 degrees. Changes, in degrees.
pub fn target_bearing() -> f64 { get(c"target_bearing").unwrap() }
/// Positive is clockwise, in turns per minute. Stays on until the next call.
pub fn set_antenna_speed(speed: f64) { unsafe { sim_put(c"set_antenna_speed".as_ptr(), speed) } }

// 16: wheels

/// Forward speed the pilot asks for, in metres per second.
pub fn wanted_speed() -> f64 { get(c"wanted_speed").unwrap() }
/// Turning speed the pilot asks for, positive is to the left, in degrees per second.
pub fn wanted_turn() -> f64 { get(c"wanted_turn").unwrap() }
/// When the pilot's last command came in, on the same clock as `now`, in milliseconds.
pub fn command_time() -> f64 { get(c"command_time").unwrap() }
/// The front bumper.
pub fn bumper_pressed() -> bool { get(c"bumper_pressed").unwrap() != 0.0 }
/// Positive is forward, in turns per minute. Stays on until the next call.
pub fn set_left_wheel(speed: f64) { unsafe { sim_put(c"set_left_wheel".as_ptr(), speed) } }
/// Positive is forward, in turns per minute. Stays on until the next call.
pub fn set_right_wheel(speed: f64) { unsafe { sim_put(c"set_right_wheel".as_ptr(), speed) } }

// 17: syringe

/// How much to give, in millilitres.
pub fn dose() -> f64 { get(c"dose").unwrap() }
/// How fast to give it, in millilitres per hour.
pub fn dose_rate() -> f64 { get(c"dose_rate").unwrap() }
/// The inner diameter of the syringe, in millimetres.
pub fn syringe_diameter() -> f64 { get(c"syringe_diameter").unwrap() }
/// How many motor steps the plunger has moved, 0 at the start.
pub fn plunger_steps() -> i32 { get(c"plunger_steps").unwrap() as i32 }
/// In kilopascals.
pub fn line_pressure() -> f64 { get(c"line_pressure").unwrap() }
pub fn air_in_line() -> bool { get(c"air_in_line").unwrap() != 0.0 }
/// Stays on until the next call.
pub fn set_plunger_speed(steps_per_second: f64) { unsafe { sim_put(c"set_plunger_speed".as_ptr(), steps_per_second) } }

// 18: heater

/// How fast the fan really turns, in turns per minute.
pub fn fan_speed() -> f64 { get(c"fan_speed").unwrap() }
/// Of the air that comes out, in degrees Celsius.
pub fn air_temperature() -> f64 { get(c"air_temperature").unwrap() }
/// Stays on until the next call.
pub fn set_fan(percent: i32) { unsafe { sim_put(c"set_fan".as_ptr(), percent as f64) } }
/// Stays on until the next call.
pub fn set_heater(percent: i32) { unsafe { sim_put(c"set_heater".as_ptr(), percent as f64) } }

// 19: crane

/// In metres per second.
pub fn wind_speed() -> f64 { get(c"wind_speed").unwrap() }
/// The mass on the hook, in kilograms.
pub fn load_mass() -> f64 { get(c"load_mass").unwrap() }
/// Where the boom points, in degrees.
pub fn crane_angle() -> f64 { get(c"crane_angle").unwrap() }
/// Where the boom should point, in radians.
pub fn target_angle() -> f64 { get(c"target_angle").unwrap() }
/// How far out the load hangs, in metres.
pub fn trolley_radius() -> f64 { get(c"trolley_radius").unwrap() }
/// How far out the load should hang, in centimetres.
pub fn target_radius() -> f64 { get(c"target_radius").unwrap() }
/// In degrees per second. Stays on until the next call.
pub fn set_crane_turn(speed: f64) { unsafe { sim_put(c"set_crane_turn".as_ptr(), speed) } }
/// Positive is outwards, in metres per second. Stays on until the next call.
pub fn set_trolley_speed(speed: f64) { unsafe { sim_put(c"set_trolley_speed".as_ptr(), speed) } }

// 20: axis

/// In millimetres.
pub fn axis_height() -> f64 { get(c"axis_height").unwrap() }
/// In centimetres.
pub fn target_height() -> f64 { get(c"target_height").unwrap() }
pub fn motor_fault() -> bool { get(c"motor_fault").unwrap() != 0.0 }
/// Whether the motor holds the axis. Stays on until the next call.
pub fn set_motor(on: bool) { unsafe { sim_put(c"set_motor".as_ptr(), on as i32 as f64) } }
/// True lets go of the axis, false holds it. Stays on until the next call.
pub fn set_brake(released: bool) { unsafe { sim_put(c"set_brake".as_ptr(), released as i32 as f64) } }
/// Positive is up, only works while the motor is on, in millimetres per second. Stays on until the next call.
pub fn set_axis_speed(speed: f64) { unsafe { sim_put(c"set_axis_speed".as_ptr(), speed) } }
