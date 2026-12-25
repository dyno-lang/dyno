# Dyno in a browser

`dyno` builds as WebAssembly. This folder has what it needs around it in a
browser, so that a page can check a program, run it and run its tests with
nothing installed and no server behind it.

```sh
rustup target add wasm32-wasip1
cargo build --release --target wasm32-wasip1
node play/test.mjs target/wasm32-wasip1/release/dyno.wasm
```

The tests on GitHub do this after every push, and keep the file as `dyno-wasm`.

## What is different in there

- No C compiler can be called. So `dyno run` and `dyno test` always take the
  direct way that "Tests" in the [guide](../docs/guide.md) describes. A file
  that needs C code is told why and ends with 4, and nothing is built instead.
  `dyno build` and `dyno lib` hand the program to a C compiler, and say that
  they can't. `check`, `emit`, `fmt -` and `guide` work as everywhere.
- The files are the ones the page gives it, in memory. Nothing is written, so
  `dyno fmt file.dy`, `dyno mcu` and `dyno ros2` end with "can't write". A
  program is told the same: `write_file` gives the error `not allowed`.
- There is no network and no serial port. `udp_open`, `tcp_listen` and
  `tcp_connect` give the error `no network here`. A test whose files, addresses
  and ports are stand-ins runs as everywhere.
- The clock is made up, by `wasi.js`. It only moves when the program looks at
  it or sleeps, and a `sleep` is over at once. `every 10ms` runs as fast as it
  can, and `now()` still counts the time the program asked for. The same
  program prints the same times in every run.
- There is less room. `.cargo/config.toml` gives it 8 MB of stack and at most
  512 MB of memory. A function that never stops calling itself gets the usual
  panic 165 calls deep. Run directly on a Mac it was 342,281. A value that is
  nested many thousand deep can fill the browser's own stack first, which no
  program can look at. Then the run ends there, and `dynoRun` says `stack`.
  A program that asks for more than the 512 MB ends with `memory`.

`node play/test.mjs` also runs every case in [tests/cases](../tests/cases)
through `dyno.wasm`. A case that needs C code is left out, and so is one that
needs a disk or a network. One that fills the stack or the memory may end at
another depth. Every other case has to give what it gives on a computer.

It has run in node, and as a page in one browser, which is built on Chromium.
Firefox, Safari and a phone are not tried.

## The files

- `wasi.js` is the part of WASI that `dyno` calls, written out by hand: its
  arguments, the files, stdin, what it prints, the clock, `sleep`, random
  numbers and the exit code. `dynoRun(module, options)` runs `dyno` once and
  gives back how it ended. The comment above it lists the options.
- `worker.js` is a worker that does this for each message it gets, so that a
  page can stop a run.
- `start.js` starts a run in a new worker, and ends it when it is done, when it
  is stopped, or when it has run for too long. It also has the few lines that
  a page says itself, such as why a run was stopped.
- `play.js` is a page with an editor, the buttons Run, Test and Check, and what
  `dyno` prints. `examples.js` and `examples` are the programs it offers. The
  HTML and the CSS of that page belong to the site, and are not here.
- `test.mjs` tries all of it in node. Only the browser's `Worker` is stood in
  for.

A page needs `wasi.js`, `worker.js`, `start.js`, `examples.js`, `play.js`, the
folder `examples` and `dyno.wasm` next to its HTML. Any server that gives out
files will do. `dyno.wasm` is not in the repository: it comes from a build.
