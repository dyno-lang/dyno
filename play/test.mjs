// Tries dyno.wasm the way the page runs it: `node play/test.mjs path/to/dyno.wasm`.
// Every run goes through start.js, worker.js and wasi.js, the files the page
// loads. Only the browser around them is stood in for: its Worker is made
// from node's.
//
// At the end every case in tests/cases runs through dyno.wasm too, so that the
// language is the same in a browser as it is on a computer.
import assert from 'node:assert';
import { readFileSync, readdirSync } from 'node:fs';
import { availableParallelism } from 'node:os';
import { runInThisContext } from 'node:vm';
import { Worker, isMainThread, parentPort } from 'node:worker_threads';

// a file of the page, loaded the way a browser loads a script
const load = (file) => runInThisContext(readFileSync(new URL(file, import.meta.url), 'utf8'), { filename: file });

if (!isMainThread) {
    // in the worker: what a browser gives one, and then the page's worker.js
    globalThis.self = globalThis;
    globalThis.importScripts = load;
    globalThis.postMessage = (m) => parentPort.postMessage(m);
    parentPort.on('message', (data) => globalThis.onmessage({ data }));
    load('worker.js');
} else {
    await main();
}

async function main() {
    load('start.js');
    load('examples.js');

    const wasm = process.argv[2];
    if (!wasm) {
        console.error('which dyno.wasm? `node play/test.mjs target/wasm32-wasip1/release/dyno.wasm`');
        process.exit(2);
    }
    const module = new WebAssembly.Module(readFileSync(wasm));

    class PageWorker {
        constructor() {
            // about the stack that a browser gives a worker
            this.w = new Worker(new URL(import.meta.url), { resourceLimits: { stackSizeMb: 1 } });
            this.w.on('message', (data) => this.onmessage && this.onmessage({ data }));
            this.w.on('error', (e) => this.onerror && this.onerror(e));
        }
        postMessage(m) {
            this.w.postMessage(m);
        }
        terminate() {
            this.w.terminate();
        }
    }

    // One press of a button: what was printed, in the order it came, and how it ended.
    function dyno(args, files, more = {}) {
        return new Promise((done) => {
            const job = { worker: () => new PageWorker(), module, args, files, seconds: 5, most: 1 << 18, ...more };
            const got = { out: '', err: '', all: '' };
            job.write = (fd, text) => {
                got[fd === 1 ? 'out' : 'err'] += text;
                got.all += text;
            };
            job.done = (result) => done({ ...got, ...result, note: dynoNote(result, job, got.all !== '') });
            const stop = dynoStart(job);
            if (more.stopAfter) setTimeout(stop, more.stopAfter);
        });
    }

    const text = (...lines) => lines.join('\n') + '\n';
    // "a b c" cut at " " is ["a", "b c"]
    const cut = (s, at) => (s.includes(at) ? [s.slice(0, s.indexOf(at)), s.slice(s.indexOf(at) + at.length)] : [s, '']);
    const example = (file) => readFileSync(new URL(`examples/${file}`, import.meta.url), 'utf8');
    const tried = [];
    const failed = [];
    async function it(name, body) {
        try {
            await body();
            tried.push(name);
        } catch (e) {
            failed.push(name);
            console.error(`FAIL  ${name}\n${e.message}\n`);
        }
    }

    // ---- the examples of the page ----

    await it('the page offers exactly the programs in play/examples', () => {
        assert.deepStrictEqual(dynoExamples.map((e) => e.file).sort(), readdirSync(new URL('examples', import.meta.url)).sort());
        for (const e of dynoExamples) assert.ok(['run', 'test', 'check'].includes(e.press) && e.title && e.about, e.file);
    });

    const shows = {
        'pump.dy': {
            code: 0,
            all: text(
                'ok    the pump stops when the lid opens',
                'ok    it stops when the level sensor goes quiet',
                "ok    it doesn't start without water",
                '',
                '3 passed, 0 failed',
            ),
        },
        'units.dy': {
            code: 1,
            all: text(
                'error[D011]: expected `N`, found `float`',
                ' --> units.dy:9:10',
                '  |',
                '9 |     burn(4.45, 1s)',
                '  |          ^^^^',
                '  = fix: a plain number has no unit. Write one, for example `1N`',
                '',
                'error[D020]: 400deg is outside `Elbow`, which goes from -90deg to 90deg',
                '  --> units.dy:21:10',
                '   |',
                '21 |     turn(400deg)',
                '   |          ^^^^^^',
                '',
                '2 mistakes',
            ),
        },
        'airlock.dy': {
            code: 1,
            all: text(
                'error[D030]: `never inner && outer` can happen in `Airlock`',
                '  --> airlock.dy:16:11',
                '   |',
                '16 |     never inner && outer',
                '   |           ^^^^^^^^^^^^^^',
                '   = shortest way there:',
                '       start: inner = false, outer = false',
                '       1. open_inner -> inner = true',
                '       2. open_outer -> outer = true',
                '',
                '1 mistake',
            ),
        },
        'lift.dy': {
            code: 0,
            all: text('ok    it gets there, and stops', 'ok    the rule stops it at the top', '', '2 passed, 0 failed'),
        },
        'maps.dy': {
            code: 0,
            all: text('left: 3', 'up: 1', '["left": 3, "up": 1] 2 0', 'double(4) = 8', 'add5(4) = 9', '[20, 30]'),
        },
        'hello.dy': {
            code: 0,
            all: text('the arm reaches 0.405 m'),
        },
    };

    for (const e of dynoExamples) {
        await it(`${e.file}: ${e.press}`, async () => {
            const want = shows[e.file];
            assert.ok(want, 'nothing here says what it shows');
            const r = await dyno([e.press, e.file], { [e.file]: example(e.file) });
            assert.strictEqual(r.all, want.all);
            assert.strictEqual(r.code, want.code);
            assert.strictEqual(r.note, null);
        });
        await it(`${e.file}: laid out the way \`dyno fmt\` does`, async () => {
            const r = await dyno(['fmt', '--check', e.file], { [e.file]: example(e.file) });
            assert.deepStrictEqual([r.all, r.code], ['', 0]);
        });
    }

    // the comments in two of them say how to fix the program, and what to press then
    await it('units.dy: fixed as its comments say, it runs', async () => {
        const fixed = example('units.dy').replace('burn(4.45, 1s)', 'burn(4.45N, 1s)').replace('turn(400deg)', 'turn(Elbow.clamp(400deg))');
        const r = await dyno(['run', 'units.dy'], { 'units.dy': fixed });
        assert.deepStrictEqual([r.all, r.code], [text('a push of 4.45 newton seconds', 'turning to 90.0 degrees'), 0]);
    });
    await it('airlock.dy: fixed as its comment says, it runs', async () => {
        const fixed = example('airlock.dy').replace('on open_outer { outer = true }', 'on open_outer when !inner { outer = true }');
        assert.notStrictEqual(fixed, example('airlock.dy'));
        const r = await dyno(['run', 'airlock.dy'], { 'airlock.dy': fixed });
        assert.deepStrictEqual([r.all, r.code], [text('inner true, outer false, the outer door opened: false'), 0]);
    });

    // ---- what the buttons can meet ----

    await it('the version is the first thing `dyno` prints by itself', async () => {
        const version = /^version = "(.+)"$/m.exec(readFileSync(new URL('../Cargo.toml', import.meta.url), 'utf8'))[1];
        const r = await dyno([], {});
        assert.strictEqual(r.err.split('\n')[0], `dyno ${version}`);
        assert.strictEqual(r.code, 1);
    });

    const pump = text(
        'type Power = 0..=100',
        '',
        'sensor fn lid_closed() -> bool',
        'sensor fn water_level() -> cm? fresh 500ms',
        '',
        'motor fn set_pump(power: Power)',
        '    when power == 0 || lid_closed()',
        '    when power == 0 || water_level() > 5cm',
        '    off 0',
        '',
    );

    await it('a test that fails, one that reads a sensor it was not given, and one that passes', async () => {
        const program =
            pump +
            text(
                'test "the pump keeps running with the lid open" {',
                '    given lid_closed() = true',
                '    given water_level() = 12cm',
                '    assert set_pump(60)',
                '    given lid_closed() = false',
                '    sleep(10ms)',
                '    assert sent(set_pump) == 60',
                '}',
                '',
                'test "a sensor nobody gave a reading" {',
                '    given lid_closed() = true',
                '    assert set_pump(60)',
                '}',
                '',
                'test "this one passes" {',
                '    given lid_closed() = true',
                '    given water_level() = 12cm',
                '    assert set_pump(60)',
                '}',
            );
        const r = await dyno(['test', 'pump.dy'], { 'pump.dy': program });
        assert.strictEqual(
            r.all,
            text(
                '  pump.dy:17: assert sent(set_pump) == 60',
                '    left:  0',
                '    right: 60',
                'FAIL  the pump keeps running with the lid open',
                '  water_level: this test gave it no reading. Write `given water_level() = ...` first',
                'FAIL  a sensor nobody gave a reading',
                'ok    this one passes',
                '',
                '1 passed, 2 failed',
                '',
                'no test made these rules stop their motor:',
                '  pump.dy:8  when power == 0 || water_level() > 5cm',
            ),
        );
        assert.strictEqual(r.code, 1);
    });

    await it('a panic, after what was printed before it', async () => {
        const program = text('fn main() {', '    let xs = [1, 2, 3]', '    var i = 0', '    while i < 5 {', '        print(xs[i])', '        i += 1', '    }', '}');
        const r = await dyno(['run', 'list.dy'], { 'list.dy': program });
        assert.strictEqual(r.all, text('1', '2', '3', 'panic at list.dy:5: index 3 is outside a list of 3'));
        assert.strictEqual(r.out, text('1', '2', '3'));
        assert.strictEqual(r.code, 101);
    });

    await it('a program that needs C code is told so, by `run` and by `test`', async () => {
        const program = pump + text('extern fn checksum(n: int) -> int', '', 'fn main() {', '    if !set_pump(60) { print("the pump may not run") }', '}', '', 'test "the sum" {', '    assert checksum(2) == 4', '}');
        const run = await dyno(['run', 'pump.dy'], { 'pump.dy': program });
        assert.deepStrictEqual([run.all, run.code, run.note], [text('pump.dy is not run directly: `lid_closed` is C code'), 4, null]);
        const test = await dyno(['test', 'pump.dy'], { 'pump.dy': program });
        assert.deepStrictEqual([test.all, test.code, test.note], [text('pump.dy is not run directly: `checksum` is an `extern fn`, which is C code'), 4, null]);
        // and nothing here can build
        const build = await dyno(['build', 'pump.dy'], { 'pump.dy': program });
        assert.match(build.err, /^`dyno build` gives the program to a C compiler, and as WebAssembly `dyno` can't start one/);
        assert.strictEqual(build.code, 1);
    });

    await it('a loop that never ends is ended from outside, with what it printed', async () => {
        const program = text('fn main() {', '    print("going round")', '    var n = 0', '    while true { n += 1 }', '}');
        const r = await dyno(['run', 'round.dy'], { 'round.dy': program }, { seconds: 1 });
        assert.deepStrictEqual([r.all, r.code, r.stopped], [text('going round'), null, 'time']);
        assert.match(r.note, /^stopped after 1 seconds without an end/);
    });

    await it('so is an `every` that is never left, which takes no time to wait here', async () => {
        const program = text('fn main() {', '    var n = 0', '    every 10ms { n += 1 }', '}');
        const r = await dyno(['run', 'round.dy'], { 'round.dy': program }, { seconds: 1 });
        assert.deepStrictEqual([r.all, r.code, r.stopped], ['', null, 'time']);
    });

    await it('the stop button ends a run', async () => {
        const program = text('fn main() {', '    while true {}', '}');
        const before = Date.now();
        const r = await dyno(['run', 'round.dy'], { 'round.dy': program }, { stopAfter: 300 });
        assert.deepStrictEqual([r.code, r.stopped, r.note], [null, 'button', 'stopped']);
        assert.ok(Date.now() - before < 3000);
    });

    await it('a program that prints without end is ended when the page has enough', async () => {
        const program = text('fn main() {', '    var n = 0', '    while true {', '        print("line {n}")', '        n += 1', '    }', '}');
        const r = await dyno(['run', 'lines.dy'], { 'lines.dy': program }, { most: 20000 });
        assert.deepStrictEqual([r.code, r.stopped, r.note], [null, 'output', 'stopped: it printed more than this page keeps']);
        assert.ok(r.out.startsWith(text('line 0', 'line 1', 'line 2')));
        assert.ok(r.out.length > 20000 && r.out.length < 21000, `${r.out.length} bytes`);
    });

    await it('a program that asks for memory without end is ended at the limit of dyno.wasm', async () => {
        const program = text('fn main() {', '    print("more and more")', '    var xs = [0]', '    while true { xs.push(1) }', '}');
        const r = await dyno(['run', 'more.dy'], { 'more.dy': program }, { seconds: 30 });
        // what Rust says about it is left out, and the page says it
        assert.deepStrictEqual([r.code, r.stopped, r.all], [null, 'memory', text('more and more')]);
        assert.match(r.note, /^stopped: it asked for more memory than a program gets on this page/);
    });

    // the stack that dyno.wasm is built with has room for it, and the usual one has not
    await it('a sum of six hundred numbers in one line', async () => {
        const program = text('fn main() {', `    print(${'1 + '.repeat(599)}1)`, '}');
        const r = await dyno(['run', 'sum.dy'], { 'sum.dy': program });
        assert.deepStrictEqual([r.all, r.code], [text('600'), 0]);
    });

    await it('time is made up: an hour of sleep is over at once, and `now()` has counted it', async () => {
        const program = text(
            'fn main() {',
            '    let start = now()',
            '    sleep(1h)',
            '    var rounds = 0',
            '    every 10ms {',
            '        rounds += 1',
            '        if now() - start >= 1h + 1s { break }',
            '    }',
            '    let took = now() - start',
            '    print("{rounds} rounds, and {took >= 1h + 1s && took < 1h + 1.1s}")',
            '}',
        );
        const before = Date.now();
        const r = await dyno(['run', 'hour.dy'], { 'hour.dy': program });
        assert.deepStrictEqual([r.all, r.code], [text('101 rounds, and true'), 0]);
        assert.ok(Date.now() - before < 3000);
    });

    await it('a function that never stops calling itself gets the panic, and the next test still runs', async () => {
        const program = text('fn down(n: int) -> int {', '    down(n + 1) + 1', '}', '', 'test "down" {', '    assert down(1) > 0', '}', '', 'test "after it" {', '    assert 1 + 1 == 2', '}');
        const r = await dyno(['test', 'down.dy'], { 'down.dy': program });
        assert.strictEqual(r.all, text('  down.dy:2: `down` called itself too deeply, the stack is full', 'FAIL  down', 'ok    after it', '', '1 passed, 1 failed'));
        assert.strictEqual(r.code, 1);
    });

    await it("a value nested deeper than the browser's stack ends with a line that says so", async () => {
        const program = text(
            'struct Link { next: [Link], n: int }',
            '',
            'fn chain(n: int) -> Link {',
            '    var l = Link { next: [], n: 0 }',
            '    for i in 0..n { l = Link { next: [l], n: i } }',
            '    l',
            '}',
            '',
            'fn main() {',
            '    print(chain(200000) == chain(200000))',
            '}',
        );
        const r = await dyno(['run', 'chain.dy'], { 'chain.dy': program });
        assert.deepStrictEqual([r.all, r.code, r.stopped], ['', null, 'stack']);
        assert.match(r.note, /^stopped: the browser's stack is full/);
    });

    await it('letters that are not ASCII, in a text, a comment and the name of the file', async () => {
        const program = text('// größer als 3 µm, 角度', 'fn main() {', '    let name = "Zoë, 日本語, 🤖"', '    print("{name}: {name.len} bytes")', '    print(4.5um)', '}');
        const r = await dyno(['run', 'größe.dy'], { 'größe.dy': program });
        assert.deepStrictEqual([r.all, r.code], [text('Zoë, 日本語, 🤖: 21 bytes', '4.5e-06 m'), 0]);
        // a mistake behind such letters points at the right column
        const wrong = text('fn main() {', '    let name = "日本語"; let n: int = "🤖"', '}');
        const bad = await dyno(['check', 'größe.dy'], { 'größe.dy': wrong });
        assert.strictEqual(bad.code, 1);
        assert.match(bad.err, / --> größe\.dy:2:/);
    });

    await it('an empty program', async () => {
        const check = await dyno(['check', 'empty.dy'], { 'empty.dy': '' });
        assert.deepStrictEqual([check.all, check.code, check.note], ['', 0, 'no mistakes']);
        const run = await dyno(['run', 'empty.dy'], { 'empty.dy': '' });
        assert.deepStrictEqual([run.all, run.code, run.note], [text('empty.dy has no `fn main()`'), 1, null]);
        const test = await dyno(['test', 'empty.dy'], { 'empty.dy': '' });
        assert.deepStrictEqual([test.all, test.code, test.note], [text('empty.dy has no tests'), 0, null]);
    });

    await it('a program that ends without a word gets one from the page', async () => {
        const r = await dyno(['run', 'quiet.dy'], { 'quiet.dy': text('fn main() {', '    let n = 1 + 1', '}') });
        assert.deepStrictEqual([r.all, r.code, r.note], ['', 0, 'it came to its end and printed nothing']);
    });

    await it('a program of four thousand lines, with a test for each function', async () => {
        const lines = [];
        for (let i = 0; i < 1000; i++) lines.push(`fn add${i}(x: int) -> int {`, `    x + ${i}`, '}', `test "add${i}" { assert add${i}(1) == ${i + 1} }`);
        lines.push('fn main() {', '    var sum = 0', ...Array.from({ length: 1000 }, (_, i) => `    sum += add${i}(0)`), '    print(sum)', '}');
        const files = { 'long.dy': text(...lines) };
        const run = await dyno(['run', 'long.dy'], files);
        assert.deepStrictEqual([run.all, run.code], [text('499500'), 0]);
        const test = await dyno(['test', 'long.dy'], files);
        assert.ok(test.out.endsWith(text('ok    add999', '', '1000 passed, 0 failed')), test.all.slice(-200));
        // a mistake on its last line is found there
        const bad = await dyno(['check', 'long.dy'], { 'long.dy': files['long.dy'] + 'fn last() -> int { 1m }\n' });
        assert.match(bad.err, / --> long\.dy:5005:/);
    });

    await it('a file that another one uses', async () => {
        const files = { 'main.dy': text('use hw', 'fn main() {', '    print(reach() + 1cm)', '}'), 'hw.dy': text('fn reach() -> cm { 40cm }') };
        const r = await dyno(['run', 'main.dy'], files);
        assert.deepStrictEqual([r.all, r.code], [text('0.41000000000000003 m'), 0]);
        const missing = await dyno(['run', 'main.dy'], { 'main.dy': files['main.dy'] });
        assert.deepStrictEqual([missing.all, missing.code], [text("can't read hw.dy: No such file or directory (os error 44)"), 1]);
    });

    await it('a program on stdin, for `dyno fmt -`', async () => {
        const r = await dyno(['fmt', '-'], {}, { stdin: 'fn main(){\nprint( 1+1 )\n}\n' });
        assert.deepStrictEqual([r.out, r.code], [text('fn main() {', '    print(1 + 1)', '}'), 0]);
    });

    await it('nothing is written: the files are only read', async () => {
        const r = await dyno(['fmt', 'messy.dy'], { 'messy.dy': 'fn main(){\nprint( 1+1 )\n}\n' });
        assert.match(r.err, /^can't write messy\.dy: /);
        assert.strictEqual(r.code, 2);
    });

    await it('a program reads a file of the page, writes none, and has no network', async () => {
        const program = text(
            'fn say(r: str ! str) {',
            '    match r {',
            '        ok(t) => print(t)',
            '        err(e) => print(e)',
            '    }',
            '}',
            'fn main() {',
            '    say(read_file("limits.txt"))',
            '    match write_file("log.txt", "x") {',
            '        ok(_) => print("written")',
            '        err(e) => print(e)',
            '    }',
            '    match udp_open(0) {',
            '        ok(s) => print("open")',
            '        err(e) => print(e)',
            '    }',
            '    match tcp_connect("robot.local:502", 100ms) {',
            '        ok(c) => print("connected")',
            '        err(e) => print(e)',
            '    }',
            '}',
            'test "with stand-ins" {',
            '    given file("limits.txt") = "max 7"',
            '    given tcp("10.0.0.2:9") = fn(sent) { [u8(sent.len)] }',
            '    assert (read_file("limits.txt") else "") == "max 7"',
            '    let c = tcp_connect("10.0.0.2:9", 1s) else panic("no connection")',
            '    c.send("abc") else panic("no send")',
            '    assert (c.receive(4, 1s) else []) == [3]',
            '}',
        );
        const files = { 'net.dy': program, 'limits.txt': 'max 40' };
        const r = await dyno(['run', 'net.dy'], files);
        assert.deepStrictEqual([r.all, r.code], [text('max 40', "can't write log.txt: not allowed", "can't open port 0: no network here", "can't connect to robot.local:502: no network here"), 0]);
        const t = await dyno(['test', 'net.dy'], files);
        assert.deepStrictEqual([t.out, t.code], [text('ok    with stand-ins', '', '1 passed, 0 failed'), 0]);
    });

    await it('the guide is in there, and `dyno emit` prints C code', async () => {
        const guide = await dyno(['guide'], {});
        assert.deepStrictEqual([guide.out, guide.code], [readFileSync(new URL('../docs/guide.md', import.meta.url), 'utf8'), 0]);
        const c = await dyno(['emit', 'one.dy'], { 'one.dy': text('fn main() {', '    print(1)', '}') });
        assert.ok(c.code === 0 && c.out.includes('#include <stdio.h>') && c.out.includes('int main('), c.all.slice(0, 300));
    });

    // ---- the cases of the language ----

    // tests/cases.rs says what the endings mean. Here a case runs the direct
    // way only, and one that needs C code is told so and left out.
    await it('every case in tests/cases, through dyno.wasm', async () => {
        const dir = new URL('../tests/cases/', import.meta.url);
        const cases = [];
        for (const file of readdirSync(dir).filter((f) => f.endsWith('.txt')).sort()) {
            for (const part of readFileSync(new URL(file, dir), 'utf8').split('=== ').slice(1)) {
                const [name, rest] = cut(part, '\n');
                const [code, end] = cut(rest, '--- ');
                const [kind, want] = cut(end, '\n');
                cases.push({ name: `${file.slice(0, -4)}: ${name}`, code, kind: kind.trim(), want: want.trimEnd() });
            }
        }
        const wrong = [];
        const ways = { 'as the case says': 0, 'need C code': 0, 'need a disk or a network': 0, 'end at another depth': 0 };
        // as on a chip: tests/cases.rs has the same three as NOT_BARE
        const outside = ['io: files:', 'io: net:', 'io: serial:'];
        const one = async (c) => {
            const [kind, arg] = cut(c.kind, ' ');
            const files = { 'case.dy': c.code };
            if (kind === 'error') {
                const [code, said] = cut(arg, ' ');
                const r = await dyno(['check', 'case.dy'], files);
                if (r.code === 1 && r.err.includes(`error[${code}]`) && r.err.includes(said)) ways['as the case says']++;
                else wrong.push([c, r]);
                return;
            }
            const r = await dyno([kind === 'tests' || kind === 'fails' ? 'test' : 'run', 'case.dy'], files, { seconds: 60, most: 1 << 24 });
            const [out, err] = [r.out.trimEnd(), r.err.trimEnd()];
            const good = {
                out: r.code === 0 && out === c.want,
                tests: r.code === 0 && (c.want === '' || out === c.want),
                fails: r.code === 1 && err.includes(arg),
                exit: r.code === 1 && err.includes(arg),
                panic: r.code === 101 && err.includes(arg) && (c.want === '' || out === c.want),
            }[kind];
            // A browser has less stack and less memory than a computer, so a
            // case that fills one of them, or nearly does, ends somewhere else.
            const filled = r.stopped === 'stack' || r.stopped === 'memory' || err.includes('the stack is full');
            const fills = c.kind.includes('the stack is full') && (r.code === 0 || r.code === 101);
            if (r.code === 4 && err.includes(' is not run directly: ')) ways['need C code']++;
            else if (good) ways['as the case says']++;
            else if (outside.some((o) => c.name.startsWith(o))) ways['need a disk or a network']++;
            else if (filled || fills) ways['end at another depth']++;
            else wrong.push([c, r]);
        };
        let next = 0;
        const worker = async () => {
            while (next < cases.length) await one(cases[next++]);
        };
        await Promise.all(Array.from({ length: Math.min(6, availableParallelism()) }, worker));
        const said = wrong.map(([c, r]) => `--- ${c.name}\nwanted ${c.kind}\n${c.want}\ngot ${r.code} ${r.stopped || ''}\n${r.out}${r.err}`);
        assert.ok(wrong.length === 0, `${said.join('\n')}\n${wrong.length} of ${cases.length} cases`);
        // nearly all of them have to be cases that ran
        assert.ok(ways['as the case says'] > cases.length * 0.8, JSON.stringify(ways));
        console.log(`tests/cases: ${Object.entries(ways).map(([way, n]) => `${n} ${way}`).join(', ')}`);
    });

    if (failed.length) {
        console.error(`${failed.length} of ${tried.length + failed.length} did not go as expected`);
        process.exit(1);
    }
    console.log('dyno.wasm does what the page needs');
}
