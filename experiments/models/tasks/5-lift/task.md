# 5. Lift door

Write a `machine Lift` for a goods lift with one door. It has two fields,
`door_open` and `moving`, both `false` at the start, and four actions:

- `open_door`, only while the lift is not moving
- `close_door`
- `start`, only while the door is closed
- `stop`

The lift is never moving with its door open, and the machine says so itself.

Then write `fn trip(mut lift: Lift) -> bool`. It closes the door, starts,
stops and opens the door again, and gives `true` when the door is open at the
end.
