# 2. Battery

A rover has a battery and a drive motor.

Declare

- `enum Charge` with the cases `Full`, `Ok`, `Low` and `Unknown`
- a sensor `voltage` that gives volts, or nothing. A reading is good for 1 s
- a type `Speed` from -1 m/s to 1 m/s, and a motor `drive` that takes a
  `Speed`. It may only run while the battery has more than 10.5 V, and not
  without a reading. Its safe value is 0 m/s

Write

- `charge() -> Charge`: `Full` from 12.4 V up, `Ok` from 11 V up, `Low` below
  that, and `Unknown` without a reading
- `go(v: Speed) -> bool`: drives at `v` when the charge is `Full` or `Ok`, and
  at half of `v` when it is `Low`. It gives back whether the motor took it
