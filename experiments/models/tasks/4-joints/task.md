# 4. Two joints

A camera head has two joints, `Pan` and `Tilt`.

Declare

- `enum Joint` with the cases `Pan` and `Tilt`
- a sensor `angle` for each joint, `angle(j: Joint)`, that gives radians, or
  nothing. A reading is good for 200 ms
- a type `Rate` from -1 rad/s to 1 rad/s, and a motor `speed` for each joint,
  `speed(j: Joint, v: Rate)`. A joint may not turn further out once it is
  1.5 rad from the middle: at 1.5 rad and beyond only zero or a negative
  speed, at -1.5 rad and beyond only zero or a positive one. Without a reading
  only zero. Its safe value is 0 rad/s

Write `center(j: Joint) -> bool`. It turns the joint towards 0 rad at
0.5 rad/s and stops it when it is within 0.02 rad of it, with `true`. It gives
up with `false`, and the joint stopped, when there is no reading, when the
motor says no, and after 10 s.
