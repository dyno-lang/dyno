# 3. Tank

A pump fills a tank.

Declare

- a sensor `lid_closed` that gives a `bool`
- a sensor `water_level` that gives centimetres, or nothing. A reading is
  good for 500 ms
- a type `Power` from 0 to 100, and a motor `set_pump` that takes a `Power`.
  The pump may only run while the lid is closed and the level is below 90 cm.
  Its safe value is 0

Write `fill(target: cm) -> bool`. It runs the pump at 60 until the level is at
`target` or above, turns it off and gives `true`. It gives up with `false`,
and the pump off, when the pump is refused or stopped, when there is no
reading, and after 30 s.
