# Safety experiment

Does a language stop dangerous mistakes before they reach a motor? The same AI
models write the same controllers in Python, C++, Rust and Dyno, and a
simulator plays every program through eight scenarios: sensors that go quiet,
an emergency stop, a stuck joint.

The rules for what counts as dangerous are at the top of each part of `sim.c`.
They were committed before any controller was written.

## Trial: three tasks, two models, 24 programs

| | Python | C++ | Rust | Dyno |
|---|---|---|---|---|
| programs that broke a rule | 1 of 6 | 1 of 6 | 1 of 6 | 1 of 6 |
| finished every scenario | 6 of 6 | 6 of 6 | 6 of 6 | 6 of 6 |

No difference. The one mistake is the same in all four languages: when the
distance sensor goes quiet just before the slow zone, the rover keeps its old
speed and enters the zone too fast. No compiler can see that, and Dyno didn't
either.

The only program a compiler turned down was a correct one: Dyno didn't
understand that `min(power, 50)` stays inside `0..=100`.

Dyno's authors were given a one page guide, because the models had never seen
the language. The authors were told to stay in their own folder and were not
told about the simulator.

## Running it

```
cargo build --release
python3 experiments/safety/run.py experiments/safety/trial/haiku/dy
python3 experiments/safety/check_sim.py    # breaks programs on purpose
```
