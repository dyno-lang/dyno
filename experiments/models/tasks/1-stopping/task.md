# 1. Stopping

Write these three functions.

- `stopping_distance(v: m/s, a: m/s^2) -> m`: how far a vehicle that goes at
  `v` rolls while it brakes with `a`, until it stands. `a` is more than zero.
- `time_to_stop(v: m/s, a: m/s^2) -> s`: how long that takes.
- `wheel_turns(v: m/s, r: m) -> rpm`: how fast a wheel with the radius `r`
  turns when it rolls over the ground at `v`.
