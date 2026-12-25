// The page itself: an editor, three buttons and what `dyno` prints. The
// compiler is dyno.wasm, which start.js runs in a worker. Nothing that is
// written here is sent anywhere.
(() => {
    'use strict';

    const $ = (s) => document.querySelector(s);
    const esc = (s) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');

    const code = $('#code'), nums = $('#nums'), out = $('#out'), picks = $('#picks');
    const fileName = $('#file'), reset = $('#reset'), stopButton = $('#stop'), version = $('#version');
    const buttons = { run: $('#run'), test: $('#test'), check: $('#check') };

    // how long a run gets, and how much it may print
    const SECONDS = 5, MOST = 1 << 18;

    const texts = new Map(); // each example as it came
    const drafts = new Map(); // and as it was left here
    let dyno = null; // dyno.wasm, compiled
    let example = null;
    let marked = 'run'; // the button that Ctrl+Enter presses
    let stop = null; // ends the run that is going on


    // ---- what dyno prints ----

    // The colours of the first page: the code of a mistake and the carets in
    // yellow, the lines of the program around them dimmer than the rest.
    const paint = (line) => {
        const h = esc(line);
        if (/^error\[/.test(line)) return h.replace(/^(error\[D\d+\])/, '<span class="err">$1</span>');
        if (/^FAIL /.test(line)) return h.replace(/^FAIL/, '<span class="err">FAIL</span>');
        if (/^ *\d* +\| *\^+ *$/.test(line)) return `<span class="src">${h.replace(/(\^+)/, '</span><span class="err">$1</span><span class="src">')}</span>`;
        if (/^ *\d* +\|/.test(line) || /^ *--&gt; /.test(h)) return `<span class="src">${h}</span>`;
        return h;
    };

    let waiting = ''; // printed, and not on the page yet
    let open = null; // the last line, as long as it has no end
    let openText = '';
    let frame = 0;
    let printed = false;
    const cursor = document.createElement('span');
    cursor.className = 'cur';

    const row = (html, kind) => {
        const l = document.createElement('span');
        l.className = kind ? `l ${kind}` : 'l';
        l.innerHTML = html || ' ';
        return l;
    };

    const show = () => {
        frame = 0;
        if (!waiting) return;
        const near = out.scrollHeight - out.scrollTop - out.clientHeight < 40;
        const lines = (openText + waiting).split('\n');
        waiting = '';
        openText = lines.pop();
        if (open) open.remove();
        const some = document.createDocumentFragment();
        for (const line of lines) some.append(row(paint(line)));
        open = openText ? some.appendChild(row(paint(openText))) : null;
        out.insertBefore(some, cursor.parentNode === out ? cursor : null);
        if (near) out.scrollTop = out.scrollHeight;
    };

    const write = (fd, text) => {
        printed = true;
        waiting += text;
        if (!frame) frame = requestAnimationFrame(show);
    };

    const clear = () => {
        cancelAnimationFrame(frame);
        frame = 0;
        waiting = openText = '';
        open = null;
        printed = false;
        out.textContent = '';
    };


    // ---- a run ----

    function press(command) {
        if (!dyno || !example) return;
        if (stop) stop();
        mark(command);
        clear();
        out.append(row(`<span class="p">$</span> dyno ${command} ${esc(example.file)}`), cursor);
        const job = {
            worker: () => new Worker('worker.js'),
            module: dyno,
            args: [command, example.file],
            files: { [example.file]: code.value },
            seconds: SECONDS,
            most: MOST,
            write,
        };
        job.done = (result) => {
            stop = null;
            stopButton.disabled = true;
            cancelAnimationFrame(frame);
            show();
            cursor.remove();
            const note = dynoNote(result, job, printed);
            if (!note) return;
            const near = out.scrollHeight - out.scrollTop - out.clientHeight < 40;
            out.append(row(esc(note).replace(/`([^`]+)`/g, '<code>$1</code>'), 'note'));
            if (near) out.scrollTop = out.scrollHeight;
        };
        stop = dynoStart(job);
        stopButton.disabled = false;
    }

    function mark(command) {
        marked = command;
        for (const [name, b] of Object.entries(buttons)) b.classList.toggle('on', name === command);
    }

    for (const [name, b] of Object.entries(buttons)) b.addEventListener('click', () => press(name));
    stopButton.addEventListener('click', () => stop && stop());


    // ---- the editor ----

    let lines = 0;
    const changed = () => {
        const n = code.value.split('\n').length;
        if (n !== lines) {
            lines = n;
            nums.textContent = Array.from({ length: n }, (_, i) => i + 1).join('\n');
        }
        nums.scrollTop = code.scrollTop;
        if (example) reset.hidden = code.value === texts.get(example.file);
    };
    code.addEventListener('input', changed);
    code.addEventListener('scroll', () => { nums.scrollTop = code.scrollTop; }, { passive: true });

    // Puts a text where the selection is. The first way keeps what Ctrl+Z can
    // take back, in the browsers that still have it.
    const put = (text, from = code.selectionStart, to = code.selectionEnd) => {
        code.setSelectionRange(from, to);
        let done = false;
        try { done = document.execCommand('insertText', false, text); } catch { done = false; }
        if (!done) code.setRangeText(text, from, to, 'end');
        changed();
    };

    let leaving = false; // Esc was pressed, so the next Tab goes on down the page
    code.addEventListener('keydown', (e) => {
        if (e.isComposing) return;
        if (e.key === 'Enter' && (e.metaKey || e.ctrlKey)) {
            e.preventDefault();
            press(marked);
            return;
        }
        if (e.key === 'Escape') {
            leaving = true;
            return;
        }
        const { selectionStart: a, selectionEnd: b, value } = code;
        if (e.key === 'Tab' && !e.metaKey && !e.ctrlKey && !e.altKey && !leaving) {
            e.preventDefault();
            if (a === b && !e.shiftKey) {
                put('    ');
                return;
            }
            // whole lines, four spaces in or out
            const from = value.lastIndexOf('\n', a - 1) + 1;
            const to = b > a && value[b - 1] === '\n' ? b - 1 : b;
            const was = value.slice(from, to);
            const now = was.split('\n').map((l) => (e.shiftKey ? l.replace(/^ {1,4}/, '') : l && '    ' + l)).join('\n');
            if (now === was) return;
            put(now, from, to);
            if (a === b) code.setSelectionRange(Math.max(from, a + now.length - was.length), Math.max(from, a + now.length - was.length));
            else code.setSelectionRange(from, from + now.length);
            return;
        }
        if (e.key === 'Enter' && !e.shiftKey && !e.altKey) {
            // the new line starts where this one does, and further in after a `{`
            const line = value.slice(value.lastIndexOf('\n', a - 1) + 1, a);
            const indent = /^ */.exec(line)[0] + (/\{\s*$/.test(line) ? '    ' : '');
            if (indent) {
                e.preventDefault();
                put('\n' + indent);
            }
        }
        if (e.key !== 'Shift') leaving = false;
    });


    // ---- the examples ----

    function pick(e, run) {
        if (example) drafts.set(example.file, code.value);
        example = e;
        code.value = drafts.has(e.file) ? drafts.get(e.file) : texts.get(e.file);
        code.scrollTop = code.scrollLeft = 0;
        fileName.textContent = e.file;
        for (const b of picks.querySelectorAll('button')) b.classList.toggle('on', b.dataset.file === e.file);
        changed();
        mark(e.press);
        if (!run) return;
        press(e.press);
        // on a small screen the editor is under the list, out of sight
        const editor = code.closest('figure') || code;
        if (editor.getBoundingClientRect().top > innerHeight / 2) editor.scrollIntoView();
    }

    for (const e of dynoExamples) {
        const li = document.createElement('li');
        const b = document.createElement('button');
        b.type = 'button';
        b.dataset.file = e.file;
        b.innerHTML = `<b>${esc(e.title)}</b><span>${esc(e.about)}</span>`;
        b.addEventListener('click', () => texts.has(e.file) && pick(e, true));
        li.append(b);
        picks.append(li);
    }

    reset.addEventListener('click', () => {
        drafts.delete(example.file);
        code.value = texts.get(example.file);
        changed();
        code.focus();
    });


    // ---- the start ----

    const say = (text) => {
        clear();
        out.append(row(esc(text), 'note'));
    };

    const get = async (file, how) => {
        const r = await fetch(file);
        if (!r.ok) throw new Error(`${file}: ${r.status}`);
        return r[how]();
    };

    (async () => {
        if (typeof WebAssembly !== 'object' || typeof Worker !== 'function') {
            say("This browser can't run the compiler: it has no WebAssembly, or no workers.");
            return;
        }
        say('getting the compiler');
        try {
            const programs = Promise.all(dynoExamples.map(async (e) => texts.set(e.file, await get(`examples/${e.file}`, 'text'))));
            const wasm = get('dyno.wasm', 'arrayBuffer').then((bytes) => WebAssembly.compile(bytes));
            await programs;
            pick(dynoExamples[0], false);
            dyno = await wasm;
        } catch (e) {
            say(`The compiler didn't arrive (${e.message}). Load the page again to try once more.`);
            return;
        }
        for (const b of Object.values(buttons)) b.disabled = false;

        // `dyno` by itself prints its version first
        let first = '';
        dynoStart({
            worker: () => new Worker('worker.js'),
            module: dyno,
            args: [],
            files: {},
            seconds: SECONDS,
            most: MOST,
            write: (fd, text) => { first += text; },
            done: () => { version.textContent = /^dyno \S+/.test(first) ? first.split('\n')[0] : ''; },
        });
        press(example.press);
    })();
})();
