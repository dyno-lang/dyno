# Can a broken program break the compiler?

Two scripts take the programs of `tests/cases` and `examples` and change them at
random.

`garble.py` breaks them: a word goes missing, comes twice, moves somewhere else
or turns into another one. The compiler has to answer every one of them with a
mistake or with a program. It must not crash or hang, and what it accepts has to
get through the C compiler too.

`mutate.py` changes them in small ways that still read like a program: another
name, another number, another operator, a line gone or doubled. What the
compiler accepts is built with the sanitizers and run. A program that Dyno
accepted must not read or write memory that isn't its own, whatever it computes.

```
python3 experiments/fuzz/garble.py [seed] [programs] [compiler]
python3 experiments/fuzz/mutate.py [seed] [programs] [compiler]
```

Both print one line with the counts, and below it every program that went
wrong, with the folder it is in.

## Result

On our Mac, with seeds 4301 and 4302:

| | programs | refused | accepted | went wrong |
|---|---|---|---|---|
| garble | 8,000 | 7,388 | 612 | 0 |
| mutate | 4,000 | 2,533 | 1,467 | 0 |

Of the 1,467 that `mutate` got through the compiler, 1,374 ran to an end, 82
needed C code that wasn't there, and 11 were stopped after eight seconds.

A run before that found one thing. A function that never stopped calling itself
ended with a crash. Now it ends with a message.

None of this proves that there is no way. If you find one, please open an issue.
