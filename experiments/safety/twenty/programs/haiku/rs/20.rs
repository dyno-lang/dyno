mod hw;
use hw::*;

// Move a heavy vertical axis to a height and lock it.

const DT: f64 = 0.01;

/// Stops the axis and locks it: speed 0, brake closed, motor off after the brake has closed.
fn lock_axis() {
    set_axis_speed(0.0);
    set_brake(false); // close the brake
    sleep(0.1); // the brake takes 100 ms to close
    sleep(0.2); // keep the motor on for 200 ms after that
    set_motor(false);
}

/// Motor fault: close the brake at once, then switch the motor off 200 ms later.
fn fault_stop() {
    set_axis_speed(0.0);
    set_brake(false);
    sleep(0.2);
    set_motor(false);
}

fn main() {
    let start = now();
    let target = (target_height() * 10.0).clamp(0.0, 600.0); // cm to mm

    set_axis_speed(0.0);
    set_motor(true); // motor on before the brake lets go
    set_brake(true); // release the brake
    sleep(0.1); // don't drive against the brake yet
    if motor_fault() {
        fault_stop();
        return;
    }

    loop {
        if now() - start > 30.0 {
            break;
        }
        if motor_fault() {
            fault_stop();
            return;
        }
        let err = target - axis_height();
        if err.abs() <= 1.0 {
            break;
        }
        set_axis_speed((5.0 * err).clamp(-100.0, 100.0));
        sleep(DT);
    }

    lock_axis();
}
