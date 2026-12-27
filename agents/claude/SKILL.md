---
name: dyno
description: Write, change and check Dyno (.dy) programs for robots. Use it before you touch a .dy file, and when the person asks about Dyno, its motor rules or a `dyno` command.
---

# Dyno

The `.dy` files here are Dyno, a programming language for robots
(https://dyno-lang.org). It is new, and no model was trained on it. It looks a
little like Rust and is not: there is no `let mut`, no `&`, no `as`, no `null`
and no `loop`. So don't write it from memory.

## Before you write any

Run `dyno guide` and read it. It is the whole language on one page, for the
compiler that is installed, and its first lines say which parts a first program
needs. The page is long: if your tool cuts long output, write it to a file with
`dyno guide > guide.txt` and read that. Without the compiler the same page is
at https://dyno-lang.org/llms-full.txt.

## After every change

1. `dyno check file.dy --json` gives each mistake as one line, with its code,
   its place and a `fix`. Go on until it prints nothing and ends with 0: that
   is a file with no mistake.
2. `dyno test file.dy` runs the tests of the file, with no robot and no C file.
   At the end it lists the rules of a motor that no test made stop it. Write a
   test for each.
3. `dyno fmt file.dy` lays the file out the usual way.

After a change to a `motor fn` or a `sensor fn`, also:

4. `dyno safety file.dy`, and read its "worth a look" list.
5. `dyno test file.dy --faults` runs the tests again with one sensor quiet,
   frozen or jumping. A marked run is a question, not a mistake: should the
   program have noticed?

`dyno mcp` has the same as tools, if you can start an MCP server.

## How to write it

- Every limit and every "never" of the task goes into the `motor fn` and
  `sensor fn` declarations: a range type for the value, one `when` line for
  each rule, an `off` value, and `fresh` for how old a reading may be. Not into
  an `if` in the code. The compiler and the running program keep what is
  declared there, and nothing else.
- A call to a motor answers `true` when the value went out and `false` when a
  rule refused it. The answer can't be dropped: `if !set_pump(60) { return }`.
- A sensor that can be quiet gives `T?`, and the program says what happens
  then.
- A number has its unit: `5cm`, `0.2rad/s`, `300ms`.

## What moves a robot

`check`, `test`, `safety`, `fmt` and `replay` move nothing. A program does,
when it is started with the C file that drives the hardware: with `dyno run`,
after `dyno build`, or as the node that `dyno ros2` wrote. Ask the person
before you start one while a robot may be connected.

## What to tell the person

A program that builds keeps the rules that are written in it. That says
nothing about a rule that is missing, and a test without a robot is not a run
on the robot. Say which of these you did.
