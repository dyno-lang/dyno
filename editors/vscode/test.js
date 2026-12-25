// Tries the extension without the editor: `node editors/vscode/test.js path/to/dyno`.
// The editor itself is stood in for by a few objects that only keep what they get.
const assert = require('assert');
const fs = require('fs');
const os = require('os');
const path = require('path');
const Module = require('module');
const { execFileSync } = require('child_process');

const dyno = path.resolve(process.argv[2] || 'dyno');
const here = __dirname;

// ---- the colours ----

// The way an editor reads a grammar: at every place the rule that matches
// first in the line wins, and of two at the same place the one listed first.
const grammar = JSON.parse(fs.readFileSync(path.join(here, 'syntaxes/dyno.tmLanguage.json'), 'utf8'));

function rules(list) {
    return list.flatMap((r) => {
        if (r.include === '$self') return rules(grammar.patterns);
        if (r.include) return rules([grammar.repository[r.include.slice(1)]]);
        if (!r.match && !r.begin) return rules(r.patterns);
        return [r];
    });
}

function colours(line) {
    const out = [];
    const stack = [{ rules: rules(grammar.patterns), end: null, name: null }];
    let at = 0;
    while (at < line.length) {
        const top = stack[stack.length - 1];
        let best = null;
        const tryOne = (source, rule) => {
            const m = new RegExp(source, 'g');
            m.lastIndex = at;
            const found = m.exec(line);
            if (found && (!best || found.index < best.found.index)) best = { found, rule };
        };
        if (top.end) tryOne(top.end, { leave: true, name: top.name });
        for (const r of top.rules) tryOne(r.match || r.begin, r);
        if (!best) break;
        const { found, rule } = best;
        if (top.name && found.index > at) out.push([line.slice(at, found.index), top.name]);
        const groups = rule.captures || rule.beginCaptures;
        if (groups && rule.match) {
            for (const [n, c] of Object.entries(groups)) if (found[n]) out.push([found[n], c.name]);
        } else if (found[0]) {
            out.push([found[0], rule.name || (groups && groups[0].name) || top.name]);
        }
        if (rule.leave) stack.pop();
        else if (rule.begin) stack.push({ rules: rules(rule.patterns || []), end: rule.end, name: rule.name });
        at = found.index + Math.max(found[0].length, 1);
    }
    return out;
}

function colour(line, word) {
    const hit = colours(line).find((c) => c[0] === word);
    return hit ? hit[1] : 'nothing';
}

const is = (line, word, want) => assert.ok(colour(line, word).startsWith(want), `${word} in \`${line}\` is ${colour(line, word)}, not ${want}`);

is('// a motor fn is 20cm', '// a motor fn is 20cm', 'comment');
is('motor fn set_pump(power: Power)', 'motor', 'storage.modifier');
is('motor fn set_pump(power: Power)', 'fn', 'storage.type.function');
is('motor fn set_pump(power: Power)', 'set_pump', 'entity.name.function');
is('motor fn set_pump(power: Power)', 'Power', 'entity.name.type');
is('fn Joint.step(mut self, dt: s) {', 'Joint', 'entity.name.type');
is('fn Joint.step(mut self, dt: s) {', 'step', 'entity.name.function');
is('    when power == 0 || lid_closed()', 'when', 'storage.modifier');
is('    when power == 0 || lid_closed()', 'lid_closed', 'entity.name.function');
is('    when power == 0 || lid_closed()', '0', 'constant.numeric');
is('let d = 20cm + 1.5m/s^2 * 3ms', '20', 'constant.numeric');
is('let d = 20cm + 1.5m/s^2 * 3ms', 'cm', 'keyword.other.unit');
is('let d = 20cm + 1.5m/s^2 * 3ms', '1.5', 'constant.numeric');
is('let d = 20cm + 1.5m/s^2 * 3ms', 'm/s^2', 'keyword.other.unit');
is('let n = 0xff + 1_000', '0xff', 'constant.numeric');
is('let n = 0xff + 1_000', '1_000', 'constant.numeric');
is('for i in 0..10 { }', '0', 'constant.numeric');
is('for i in 0..10 { }', '10', 'constant.numeric');
is('for i in 0..10 { }', 'in', 'keyword.control');
is('sensor fn seen() -> point in Camera? fresh 100ms', 'point', 'support.type');
is('sensor fn seen() -> point in Camera? fresh 100ms', 'Camera', 'entity.name.type');
is('sensor fn seen() -> point in Camera? fresh 100ms', 'fresh', 'storage.modifier');
is('const CAMERA = Camera.on(Base, 10cm, 0cm, 30cm)', 'CAMERA', 'variable.other.constant');
is('const CAMERA = Camera.on(Base, 10cm, 0cm, 30cm)', 'on', 'entity.name.function');
is('    on open_inner when !outer { inner = true }', 'on', 'storage.type');
is('    print(lock.inner)', 'inner', 'variable.other.property');
is('    if xs.len == 0 { return none }', 'len', 'variable.other.property');
is('frame Base', 'frame', 'storage.type');
is('print("{name} is {count + 1} of {x to cm}")', 'print', 'support.function');
is('print("{name} is {count + 1} of {x to cm}")', ' is ', 'string');
is('print("{name} is {count + 1} of {x to cm}")', '1', 'constant.numeric');
is('print("{name} is {count + 1} of {x to cm}")', 'to', 'keyword.operator');
is('print("a \\"b\\" c")', '\\"', 'constant.character.escape');
is('test "the pump stops" {', 'test', 'storage.type');
is('    given lid_closed() = false after 2s', 'given', 'keyword.control');
is('    given lid_closed() = false after 2s', 'false', 'constant.language');
is('    given lid_closed() = false after 2s', 'after', 'keyword.control');
is('let x = float(n) * 0.5', 'float', 'support.function');
is('fn half(n: int) -> int ! str {', 'int', 'support.type');
is('let near = fn(d: m) -> bool { d < reach }', 'fn', 'storage.type.function');
is('struct Check { ok: fn(m) -> bool }', 'fn', 'storage.type.function');
is('let far = gaps.filter(fn(g) { !near(g) })', 'filter', 'entity.name.function');
is('let far = gaps.filter(fn(g) { !near(g) })', 'fn', 'storage.type.function');
is('let b = first(xs) else { return }', 'return', 'keyword.control');

// ---- the mistakes ----

const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'dyno-vscode-'));
const file = (name, text) => {
    fs.writeFileSync(path.join(dir, name), text);
    return path.join(dir, name);
};
const good = file('good.dy', 'fn main() {\n    print(1m + 20cm)\n}\n');
const bad = file('bad.dy', 'fn main() {\n    let d = 5m + 3s\n}\n');
file('hw.dy', 'fn far() -> m {\n    2s\n}\n');
const uses = file('uses.dy', 'use hw\nfn main() {\n    print(far())\n}\n');

const { mistakes } = require('./mistakes');
const says = (f) => {
    try {
        execFileSync(dyno, ['check', '--json', f], { stdio: 'pipe' });
        return '';
    } catch (e) {
        return String(e.stderr) + String(e.stdout);
    }
};
assert.deepStrictEqual(mistakes(says(good)), []);
const [m] = mistakes(says(bad));
assert.strictEqual(m.file, bad);
assert.strictEqual(m.code, 'D011');
assert.deepStrictEqual([m.start, m.end], [{ line: 1, col: 12 }, { line: 1, col: 19 }]);
assert.ok(m.text.includes('left is in `m`, right is in `s`'));
assert.ok(mistakes(says(file('hint.dy', 'fn main() {\n    let d: m = 2.5\n}\n')))[0].text.includes('\n'), 'the way to fix it is on a line of its own');
// what an older dyno prints, without the end
assert.deepStrictEqual(mistakes('{"code":"D1","message":"x","file":"a.dy","line":3,"col":5,"fix":null,"notes":[]}\nnot json\n')[0].end, { line: 2, col: 5 });

// ---- the extension, with the editor stood in for ----

const url = require('url');
const shown = new Map();
let calls;
const uri = (f) => ({ fsPath: f, scheme: 'file', toString: () => url.pathToFileURL(f).href });
const vscode = {
    Range: class {
        constructor(a, b, c, d) {
            Object.assign(this, { a, b, c, d });
        }
    },
    Diagnostic: class {
        constructor(range, message, severity) {
            Object.assign(this, { range, message, severity });
        }
    },
    Hover: class {
        constructor(contents, range) {
            Object.assign(this, { contents, range });
        }
    },
    MarkdownString: class {
        constructor(value) {
            this.value = value;
        }
    },
    Location: class {
        constructor(uri, range) {
            Object.assign(this, { uri, range });
        }
    },
    TextEdit: { replace: (range, text) => ({ range, text }) },
    DiagnosticSeverity: { Error: 0 },
    Uri: { file: uri, parse: (text) => uri(url.fileURLToPath(text)) },
    languages: {
        createDiagnosticCollection: () => ({ set: (uri, list) => shown.set(uri.fsPath, list), delete: (uri) => shown.delete(uri.fsPath), clear: () => shown.clear(), dispose() {} }),
        registerHoverProvider: (language, provider) => (calls.hover = provider.provideHover),
        registerDefinitionProvider: (language, provider) => (calls.definition = provider.provideDefinition),
        registerDocumentFormattingEditProvider: (language, provider) => (calls.format = provider.provideDocumentFormattingEdits),
    },
    workspace: {
        getConfiguration: () => ({ get: () => vscode.path }),
        onDidOpenTextDocument: (f) => (calls.open = f),
        onDidChangeTextDocument: (f) => (calls.change = f),
        onDidSaveTextDocument: (f) => (calls.save = f),
        onDidCloseTextDocument: (f) => (calls.close = f),
        textDocuments: [],
    },
    window: { showWarningMessage: (text) => calls.warned.push(text), terminals: [] },
    commands: { registerCommand: (name, f) => (calls.commands[name] = f) },
    path: dyno,
};
const load = Module._load;
Module._load = (name, ...rest) => (name === 'vscode' ? vscode : load(name, ...rest));
const extension = require('./extension');
// a file in the editor: what is on the disk until it is typed in
const doc = (f) => ({ languageId: 'dyno', uri: uri(f), version: 1, text: fs.readFileSync(f, 'utf8'), getText() {
    return this.text;
} });
const type = (d, text) => {
    d.text = text;
    d.version += 1;
    calls.change({ document: d });
};
// the place of `word` in a file in the editor, `skip` characters into it
const at = (d, word, skip = 0) => {
    const before = d.text.slice(0, d.text.indexOf(word) + skip).split('\n');
    return { line: before.length - 1, character: before[before.length - 1].length };
};
const soon = (test) => {
    // made here, so that it says which line waited
    const late = new Error('nothing came');
    return new Promise((done, failed) => {
        const start = Date.now();
        const look = () => {
            if (test()) return done();
            if (Date.now() - start > 20000) return failed(late);
            setTimeout(look, 20);
        };
        look();
    });
};
const start = (program) => {
    vscode.path = program;
    calls = { commands: {}, warned: [] };
    shown.clear();
    extension.activate({ subscriptions: [] });
};
const hw = path.join(dir, 'hw.dy');

(async () => {
    // ---- with `dyno lsp` ----
    start(dyno);
    assert.ok(calls.commands['dyno.test'] && calls.commands['dyno.guide']);

    let b = doc(bad);
    calls.open(b);
    await soon(() => shown.has(bad));
    assert.strictEqual(shown.get(bad).length, 1);
    assert.deepStrictEqual({ ...shown.get(bad)[0].range }, { a: 1, b: 12, c: 1, d: 19 });
    assert.strictEqual(shown.get(bad)[0].code, 'D011');
    assert.strictEqual(shown.get(bad)[0].source, 'dyno');
    assert.ok(shown.get(bad)[0].message.includes('left is in `m`, right is in `s`'));

    // mended in the editor and not saved: it is gone while the file on the disk is as it was
    type(b, 'fn main() {\n    let d = 5m + 3m // aé 🙂\n    print(d)\n}\n');
    await soon(() => shown.get(bad).length === 0);
    assert.ok(fs.readFileSync(bad, 'utf8').includes('5m + 3s'));
    // and back, behind text that is longer in bytes than in characters
    type(b, 'fn main() {\n    let d = 5m\n    print("aé 🙂 {d + 3s}")\n}\n');
    await soon(() => shown.get(bad).length === 1);
    assert.deepStrictEqual({ ...shown.get(bad)[0].range }, { a: 2, b: 18, c: 2, d: 24 });
    type(b, 'fn main() {\n    let d = 5m\n    print("aé 🙂 {d + 3m}")\n}\n');
    await soon(() => shown.get(bad).length === 0);

    // what is under the mouse, and where it is declared
    let h = await calls.hover(b, at(b, '{d + 3m}', 1));
    assert.ok(h.contents.value.includes('d: m'), h.contents.value);
    assert.deepStrictEqual({ ...h.range }, { a: 2, b: 18, c: 2, d: 19 });
    assert.strictEqual(await calls.hover(b, at(b, 'aé')), null);
    let where = await calls.definition(b, at(b, '{d + 3m}', 1));
    assert.strictEqual(where.uri.fsPath, bad);
    assert.deepStrictEqual({ ...where.range }, { a: 1, b: 8, c: 1, d: 9 });

    // the layout: the whole text is replaced, and a text that is in it already stays
    type(b, 'fn main(){\n  let d=5m\n      print( d )\n}\n');
    let edits = await calls.format(b);
    assert.strictEqual(edits.length, 1);
    assert.strictEqual(edits[0].text, 'fn main() {\n    let d = 5m\n    print(d)\n}\n');
    assert.deepStrictEqual({ ...edits[0].range }, { a: 0, b: 0, c: 4, d: 0 });
    type(b, edits[0].text);
    assert.deepStrictEqual(await calls.format(b), []);
    // one that can't be read as a program is left alone
    type(b, 'fn main() { print("never closed) }\n');
    assert.deepStrictEqual(await calls.format(b), []);
    type(b, 'fn main() {\n    let d = 5m\n    print("aé 🙂 {d + 3m}")\n}\n');
    await soon(() => shown.get(bad).length === 0);

    // the mistake is in the file that this one uses, and goes away when that is mended
    const u = doc(uses);
    calls.open(u);
    await soon(() => shown.has(hw));
    assert.strictEqual(shown.get(hw).length, 1);
    assert.deepStrictEqual(shown.get(uses), []);
    // a name from that file
    h = await calls.hover(u, at(u, 'far()'));
    assert.ok(h.contents.value.includes('fn far() -> m'), h.contents.value);
    where = await calls.definition(u, at(u, 'far()'));
    assert.strictEqual(where.uri.fsPath, hw);
    assert.deepStrictEqual({ ...where.range }, { a: 0, b: 3, c: 0, d: 6 });
    file('hw.dy', 'fn far() -> m {\n    2m\n}\n');
    calls.save(u);
    await soon(() => shown.get(hw).length === 0);

    // other files are left alone, and a closed file shows nothing
    calls.open({ languageId: 'c', uri: uri(path.join(dir, 'x.c')) });
    type(b, 'fn main() {\n    let d = 5m + 3s\n}\n');
    await soon(() => shown.get(bad).length === 1);
    calls.close(b);
    await soon(() => shown.get(bad).length === 0);
    assert.deepStrictEqual(calls.warned, []);
    // the server is told to stop, and does
    assert.strictEqual(await extension.deactivate(), 0);

    // ---- a server that stops in the middle: the old way from then on ----
    // this one ends its server when the file `stops.now` is there
    // (a shell gives a program in the background no input, so the input goes in as 3)
    const stops = file('stops', `#!/bin/sh\nif [ "$1" != lsp ]; then exec "${dyno}" "$@"; fi\nexec 3<&0\n"${dyno}" lsp <&3 &\nwhile [ ! -e "$0.now" ]; do sleep 0.05; done\nkill $!\n`);
    fs.chmodSync(stops, 0o755);
    start(stops);
    b = doc(bad);
    vscode.workspace.textDocuments = [b, { languageId: 'c', uri: uri(path.join(dir, 'x.c')) }];
    calls.open(b);
    await soon(() => shown.has(bad) && shown.get(bad).length === 1);
    type(b, 'fn main() {\n    let d = 5m + 3m\n}\n');
    await soon(() => shown.get(bad).length === 0);
    file('stops.now', '');
    await soon(() => calls.warned.length === 1);
    assert.ok(calls.warned[0].includes('`dyno lsp` has stopped'));
    // what is shown now is what `dyno check` says about the file on the disk
    await soon(() => shown.has(bad) && shown.get(bad).length === 1);
    assert.strictEqual(await calls.hover(b, at(b, 'let d', 4)), null);
    fs.writeFileSync(bad, 'fn main() {\n    let d = 5m + 3m\n    print(d)\n}\n');
    calls.save(b);
    await soon(() => shown.get(bad).length === 0);
    await extension.deactivate();
    vscode.workspace.textDocuments = [];
    fs.writeFileSync(bad, 'fn main() {\n    let d = 5m + 3s\n}\n');

    // ---- an older dyno, which has no `lsp`: `dyno check` on open and save ----
    const older = file('older', `#!/bin/sh\nif [ "$1" = lsp ]; then echo "unknown command lsp" >&2; exit 1; fi\nexec "${dyno}" "$@"\n`);
    fs.chmodSync(older, 0o755);
    start(older);
    b = doc(bad);
    calls.open(b);
    await soon(() => shown.has(bad));
    assert.strictEqual(shown.get(bad).length, 1);
    assert.deepStrictEqual({ ...shown.get(bad)[0].range }, { a: 1, b: 12, c: 1, d: 19 });
    assert.strictEqual(shown.get(bad)[0].code, 'D011');
    assert.strictEqual(await calls.hover(b, at(b, 'let d', 4)), null);
    assert.strictEqual(await calls.definition(b, at(b, 'let d', 4)), null);

    // the mistake is in the file that this one uses, and goes away when that is mended
    file('hw.dy', 'fn far() -> m {\n    2s\n}\n');
    calls.open(doc(uses));
    await soon(() => shown.has(hw));
    assert.strictEqual(shown.get(hw).length, 1);
    assert.deepStrictEqual(shown.get(uses), []);
    file('hw.dy', 'fn far() -> m {\n    2m\n}\n');
    calls.save(doc(uses));
    await soon(() => !shown.has(hw));

    // typing changes nothing, saving does
    type(b, 'fn main() {\n    let d = 5m + 3m\n    print(d)\n}\n');
    await new Promise((r) => setTimeout(r, 300));
    assert.strictEqual(shown.get(bad).length, 1);
    fs.writeFileSync(bad, b.text);
    calls.save(b);
    await soon(() => shown.get(bad).length === 0);

    // other files are left alone
    calls.open({ languageId: 'c', uri: uri(path.join(dir, 'x.c')) });
    calls.close(b);
    await soon(() => !shown.has(bad));
    assert.deepStrictEqual(calls.warned, []);
    await extension.deactivate();

    // ---- no dyno on this computer: say so once, and show nothing ----
    start(path.join(dir, 'no-such-dyno'));
    calls.open(doc(bad));
    calls.open(doc(good));
    await soon(() => calls.warned.length > 0);
    await new Promise((r) => setTimeout(r, 300));
    assert.strictEqual(calls.warned.length, 1);
    assert.strictEqual(shown.size, 0);
    await extension.deactivate();

    fs.rmSync(dir, { recursive: true });
    console.log('the extension does what it should');
})().catch((e) => {
    console.error(e);
    process.exit(1);
});
