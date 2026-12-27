# Does a loop keep its time?

`every 5ms steady` checks what is written in a round. It doesn't measure it.
This does.

`loop.dy` is a loop with a motor on and a rule that asks a sensor, as on a
robot. Its C side, `hw.c`, writes down when every round began, on a clock of
its own. `plain.c` is the same loop by hand in C: sleep until the next round is
due. What that loop is late by is what the computer does to any program, and
the rest is Dyno.

```
experiments/timing/run.py [rounds] [dyno]
```

## Result

On a Mac (M4 Pro, macOS 26.6), 4,000 rounds each, three times over. How late a
round began, in microseconds after it was due, counted from the first round:

| period | loop | half of the rounds | 99% | 99.9% | worst |
|---|---|---|---|---|---|
| 5 ms | Dyno | 1,673 | 2,245 to 2,371 | 2,478 to 2,511 | 2,508 to 3,537 |
| 5 ms | C | 1,663 to 1,673 | 2,183 to 2,433 | 2,476 to 2,520 | 2,505 to 4,358 |
| 1 ms | Dyno | 338 | 343 | 372 to 382 | 506 to 509 |
| 1 ms | C | 337 to 338 | 343 | 360 to 387 | 504 to 505 |

The two loops are late by the same time. This Mac wakes a sleeping program
about a third of the sleep late, and next to that nothing shows of what Dyno
does in a round: the look at the rule, the sensor, the motor.

So a 5 ms loop on a Mac is a loop whose rounds begin 1.7 ms late, and 3.5 ms
late at worst in these runs. That is a desk computer, and no robot was in the
loop. Another program was using one of the 14 cores while this ran.

Not measured: a Raspberry Pi, any Linux, a microcontroller. The numbers will be
others there. `run.py` needs the compiler, a C compiler and Python, and
nothing else.
