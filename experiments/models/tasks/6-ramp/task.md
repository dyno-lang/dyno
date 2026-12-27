# 6. Ramp

A belt must not jerk.

Declare a type `Speed` from 0 m/s to 2 m/s, and a motor `belt` that takes a
`Speed`, with no rule and the safe value 0 m/s.

Write `ramp_to(target: Speed, accel: m/s^2)`. It brings the belt from the
speed it has now to `target`, with a new value every 10 ms. No value differs
from the one before it by more than `accel` times 10 ms. The last value is
`target` exactly, and the function comes back as soon as the belt has it.
`accel` is more than zero.
