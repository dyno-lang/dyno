# Dyno

A programming language for robots.

A bug in a normal program prints the wrong thing. A bug in a robot breaks the
robot, or hurts someone. Dyno is made to catch those bugs while you're still at
your desk, before a motor turns.

If you tell an arm to turn 400 degrees, most languages will happily do it. To
them it's just a number. Dyno knows it's an angle, knows how far your arm can
go, and refuses to build the program.

```
type Elbow = -90deg..=90deg

fn turn(angle: Elbow) { ... }

turn(45deg)        // fine
turn(400deg)       // error: 400deg is outside `Elbow`
turn(5m)           // error: expected `Elbow`, found `m`
let x = 5m + 3s    // error: left is in `m`, right is in `s`
```

Robots are the reason it exists, but you can write ordinary programs in it too.
It turns your code into C and lets the C compiler do the rest. There's no garbage
collector.

This is very early. Things will break and change.

## Try it

You need Rust and a C compiler. I've only run it on an Apple Silicon Mac so far.

```sh
git clone https://github.com/dyno-lang/dyno && cd dyno
cargo build --release
./target/release/dyno run examples/arm.dy
```

There's also `dyno test`, `dyno check` and `dyno build`.

## Things it does that others mostly don't

You can say how long something may take. You also have to say what happens when
it takes too long, otherwise it won't build:

```
within 2s {
    every 10ms {
        arm.step()
        if arm.done() { break }
    }
} else {
    arm.stop()
}
```

You can write down what must never happen. Before your program ever runs, Dyno
tries every order of events and tells you if one of them breaks the rule:

```
machine Airlock {
    inner: bool = false
    outer: bool = false

    on open_inner when !outer { inner = true }
    on open_outer { outer = true }        // forgot to check the inner door

    never inner && outer
}
```

```
error[D030]: `never inner && outer` can happen in `Airlock`
   = shortest way there:
       start: inner = false, outer = false
       1. open_inner -> inner = true
       2. open_outer -> outer = true
```

It only knows about the rules you wrote. It can't see a loose cable.

## A bit more code

```
struct Joint { angle: deg, speed: deg/s }

fn Joint.step(mut self, dt: s) {
    self.angle += self.speed * dt
}

fn first(xs: [int]) -> int? {       // `?` means there may be no answer
    if xs.len == 0 { return none }
    xs[0]
}

fn main() {
    let n = first([]) else 0
    var j = Joint { angle: 0deg, speed: 90deg/s }
    j.step(100ms)
    print("{n}, {j.angle to deg}")
}

test "one step" {
    var j = Joint { angle: 0deg, speed: 90deg/s }
    j.step(1s)
    assert j.angle == 90deg
}
```

The clock in tests is fake, so testing a one hour timeout is instant.

More in [examples](examples).

## Not there yet

No files, no network, no maps, no closures. It doesn't run on microcontrollers
yet, which is a big part of why it exists, so that's coming. Recursion that
never ends just crashes.

## License

MIT
