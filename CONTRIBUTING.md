# Working on Dyno

The compiler is Rust with no dependencies, and what it writes is C. You need
Rust and a C compiler (`cc`, or `gcc` from MinGW-w64 on Windows).

```sh
cargo build --release
cargo test --release
```

The tests take a few minutes. One group at a time is
`cargo test --release --test cases`.

## Where things are

- `src` is the compiler. `lexer.rs` and `parser.rs` read a file, `check.rs`
  finds the mistakes, `gen.rs` writes the C, and `run.rs` runs a program inside
  `dyno`, which is what `dyno test` does.
- `runtime/dyno.h` is what every built program carries: the rules of the
  motors, time, memory.
- `docs/guide.md` is the whole language on one page. `dyno guide` prints it,
  so build again after you change it.
- `tests/cases/*.txt` has most of the tests. A case is `=== name`, a program,
  and then `--- out` with what it prints, `--- error D021` with the mistake the
  compiler has to find, `--- panic` or `--- tests`. Every case runs twice,
  built as C and inside `dyno`, and both have to give the same.
- `tests/*.rs` has what needs more around it: a C file, a ROS 2 node, a
  signal, an editor.

## Before you send something

- A change to the language comes with a case and with a line in the guide.
- A new mistake has a code of its own, the next free `D` number, and says how
  to mend it.
- Nothing goes into the README or the guide that wasn't run. What was tried
  against a stand-in only says so.
- `dyno fmt` for the `.dy` files, `cargo fmt` is not used here.
- A commit says in a few words what changed: `guide: what a setting is`.

Questions go to
[Discussions](https://github.com/dyno-lang/dyno/discussions), and so does what
you built or tried. A mistake of the compiler is an
[issue](https://github.com/dyno-lang/dyno/issues), with the smallest program
that shows it.
