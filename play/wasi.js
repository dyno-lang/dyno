// What dyno.wasm expects around it, in a browser: its arguments, a few files
// that are only in memory, somewhere to print, and a clock. It is the part of
// WASI (wasi_snapshot_preview1) that `dyno` calls, written out by hand.
//
// The clock is made up. It only moves when the program looks at it or sleeps,
// and a sleep is over at once. So `every 10ms` runs as fast as it can, and
// `now()` still counts the time that the program asked for.
//
// A page loads this in a worker with `importScripts('wasi.js')`, and
// play/test.mjs loads the same file in node. Both get `dynoRun`.
(function (root) {
    'use strict';

    // the numbers WASI has for what went wrong
    const BADF = 8, INVAL = 28, NOENT = 44, NOSYS = 52, NOTDIR = 54, ROFS = 69;
    // the kinds of file
    const DEVICE = 2, FOLDER = 3, FILE = 4;

    function Ended(code) {
        this.code = code;
    }

    function TooMuch() {}

    // "./a//b/../pump.dy" is "a/pump.dy". Nothing is above the one folder.
    function plain(path) {
        const parts = [];
        for (const p of path.split('/')) {
            if (p === '' || p === '.') continue;
            if (p === '..') {
                if (!parts.length) return null;
                parts.pop();
            } else {
                parts.push(p);
            }
        }
        return parts.join('/');
    }

    // Runs `dyno` once, from its start to its end.
    //
    //   module   dyno.wasm, compiled
    //   args     what stands after `dyno` on a command line: ['test', 'pump.dy']
    //   files    { 'pump.dy': 'the program' }, as texts or as bytes
    //   stdin    a text, for `dyno fmt -`
    //   write    called with 1 or 2 and a text for all that is printed, as it comes
    //   most     how many bytes it may print before it is stopped
    //
    // Gives { code } as a command line would see it. When the program did not
    // come to an end by itself, `code` is null and `stopped` says why:
    // 'output' (it printed more than `most`), 'memory' (it asked for more than
    // dyno.wasm may have), 'stack' (the browser's own stack was full) or
    // 'crash', with what the browser said in `said`.
    function dynoRun(module, options) {
        const utf8 = new TextEncoder();
        const bytes = (x) => (typeof x === 'string' ? utf8.encode(x) : x);
        const args = ['dyno'].concat(options.args || []).map((a) => utf8.encode(a + '\0'));
        const files = new Map();
        for (const [name, text] of Object.entries(options.files || {})) files.set(plain(name), bytes(text));
        const write = options.write || (() => {});
        const most = options.most || Infinity;

        // what is open: the three every program has, and the folder the files are in
        const open = new Map([
            [0, { kind: DEVICE, data: bytes(options.stdin || ''), at: 0 }],
            [1, { kind: DEVICE, text: new TextDecoder() }],
            [2, { kind: DEVICE, text: new TextDecoder() }],
            [3, { kind: FOLDER }],
        ]);
        let next = 4;
        let printed = 0;
        // stderr goes on in whole lines, so that one of them can be kept back:
        // what a program built from Rust says when there is no more memory,
        // just before it breaks off. `stopped: 'memory'` says that instead.
        const DRY = /^memory allocation of \d+ bytes failed$/;
        let line = '';
        let dry = false;
        const complain = (said) => {
            line += said;
            const whole = line.slice(0, line.lastIndexOf('\n') + 1);
            line = line.slice(whole.length);
            if (dry || !whole) return;
            const lines = whole.split('\n').slice(0, -1);
            const at = lines.findIndex((l) => DRY.test(l));
            dry = at >= 0;
            const good = dry ? lines.slice(0, at) : lines;
            if (good.length) write(2, good.join('\n') + '\n');
        };
        // nanoseconds on the made-up clock
        let clock = 0n;
        let memory = null;
        let view = null;

        // the memory moves when it grows, so it is looked up again then
        const mem = () => {
            if (!view || view.buffer !== memory.buffer) view = new DataView(memory.buffer);
            return view;
        };
        const at = (ptr, len) => new Uint8Array(memory.buffer, ptr, len);
        const text = (ptr, len) => new TextDecoder().decode(at(ptr, len));

        // the pieces of one read or write: pairs of a place and a length
        const pieces = (iovs, count) => {
            const out = [];
            for (let i = 0; i < count; i++) out.push([mem().getUint32(iovs + 8 * i, true), mem().getUint32(iovs + 8 * i + 4, true)]);
            return out;
        };

        const filestat = (ptr, kind, size) => {
            at(ptr, 64).fill(0);
            mem().setUint8(ptr + 16, kind);
            mem().setBigUint64(ptr + 24, 1n, true);
            mem().setBigUint64(ptr + 32, BigInt(size), true);
            return 0;
        };

        const lists = (ptrs, buf, list) => {
            for (const item of list) {
                mem().setUint32(ptrs, buf, true);
                at(buf, item.length).set(item);
                ptrs += 4;
                buf += item.length;
            }
            return 0;
        };
        const sizes = (count, size, list) => {
            mem().setUint32(count, list.length, true);
            mem().setUint32(size, list.reduce((n, item) => n + item.length, 0), true);
            return 0;
        };

        const wasi = {
            args_sizes_get: (count, size) => sizes(count, size, args),
            args_get: (ptrs, buf) => lists(ptrs, buf, args),
            environ_sizes_get: (count, size) => sizes(count, size, []),
            environ_get: (ptrs, buf) => lists(ptrs, buf, []),

            // every look moves the clock a microsecond, so a loop that waits
            // for a time without sleeping gets there
            clock_time_get(id, precision, ptr) {
                clock += 1000n;
                mem().setBigUint64(ptr, clock, true);
                return 0;
            },

            // only `sleep` comes here: the time it waits for is there at once
            poll_oneoff(subs, events, count, done) {
                let wake = null;
                for (let i = 0; i < count; i++) {
                    const s = subs + 48 * i;
                    if (mem().getUint8(s + 8) !== 0) return NOSYS;
                    const t = mem().getBigUint64(s + 24, true);
                    const until = mem().getUint16(s + 40, true) & 1 ? t : clock + t;
                    if (wake === null || until < wake[0]) wake = [until, mem().getBigUint64(s, true)];
                }
                if (wake === null) return INVAL;
                if (wake[0] > clock) clock = wake[0];
                at(events, 32).fill(0);
                mem().setBigUint64(events, wake[1], true);
                mem().setUint32(done, 1, true);
                return 0;
            },

            random_get(ptr, len) {
                const to = at(ptr, len);
                const source = root.crypto;
                for (let i = 0; i < len; i += 65536) {
                    const part = to.subarray(i, Math.min(len, i + 65536));
                    if (source && source.getRandomValues) source.getRandomValues(part);
                    else for (let k = 0; k < part.length; k++) part[k] = Math.floor(Math.random() * 256);
                }
                return 0;
            },

            proc_exit(code) {
                throw new Ended(code);
            },

            fd_write(fd, iovs, count, done) {
                const f = open.get(fd);
                if (!f) return BADF;
                if (!f.text) return ROFS;
                let n = 0;
                for (const [ptr, len] of pieces(iovs, count)) {
                    n += len;
                    printed += len;
                    // a copy, because the memory under it may be gone before it is read
                    const said = f.text.decode(at(ptr, len).slice(), { stream: true });
                    if (fd === 2) complain(said);
                    else if (said) write(fd, said);
                }
                mem().setUint32(done, n, true);
                if (printed > most) throw new TooMuch();
                return 0;
            },

            fd_read(fd, iovs, count, done) {
                const f = open.get(fd);
                if (!f || !f.data) return BADF;
                let n = 0;
                for (const [ptr, len] of pieces(iovs, count)) {
                    const part = f.data.subarray(f.at, f.at + len);
                    at(ptr, part.length).set(part);
                    f.at += part.length;
                    n += part.length;
                    if (part.length < len) break;
                }
                mem().setUint32(done, n, true);
                return 0;
            },

            fd_close(fd) {
                return open.delete(fd) ? 0 : BADF;
            },

            // A terminal is a device that can't be searched. `dyno` prints
            // every line at once when it has one, and that is wanted here.
            fd_fdstat_get(fd, ptr) {
                const f = open.get(fd);
                if (!f) return BADF;
                at(ptr, 24).fill(0);
                mem().setUint8(ptr, f.kind);
                const rights = f.kind === DEVICE ? 0x42n : 0x1fffffffn;
                mem().setBigUint64(ptr + 8, rights, true);
                mem().setBigUint64(ptr + 16, rights, true);
                return 0;
            },

            fd_filestat_get(fd, ptr) {
                const f = open.get(fd);
                if (!f) return BADF;
                return filestat(ptr, f.kind, f.data ? f.data.length : 0);
            },

            // the one folder, which the program knows as `/`
            fd_prestat_get(fd, ptr) {
                if (fd !== 3) return BADF;
                mem().setUint32(ptr, 0, true);
                mem().setUint32(ptr + 4, 1, true);
                return 0;
            },
            fd_prestat_dir_name(fd, ptr, len) {
                if (fd !== 3) return BADF;
                at(ptr, len).set(utf8.encode('/').subarray(0, len));
                return 0;
            },

            path_open(fd, flags, ptr, len, how, rights, inherited, fdflags, opened) {
                const f = open.get(fd);
                if (!f) return BADF;
                if (f.kind !== FOLDER) return NOTDIR;
                const name = plain(text(ptr, len));
                if (name === null) return NOENT;
                const data = files.get(name);
                // 1 makes the file, 2 wants a folder, 8 empties it
                if (name === '') {
                    open.set(next, { kind: FOLDER });
                } else if (how & 9) {
                    return ROFS;
                } else if (!data) {
                    return NOENT;
                } else if (how & 2) {
                    return NOTDIR;
                } else {
                    open.set(next, { kind: FILE, data, at: 0 });
                }
                mem().setUint32(opened, next++, true);
                return 0;
            },

            path_filestat_get(fd, flags, ptr, len, buf) {
                const f = open.get(fd);
                if (!f) return BADF;
                const name = plain(text(ptr, len));
                if (name === '') return filestat(buf, FOLDER, 0);
                const data = name === null ? null : files.get(name);
                return data ? filestat(buf, FILE, data.length) : NOENT;
            },

            // no file here is a link to another
            path_readlink(fd, ptr, len) {
                const name = plain(text(ptr, len));
                return name === '' || (name !== null && files.has(name)) ? INVAL : NOENT;
            },

            path_create_directory: () => ROFS,
        };

        // a call that is not above, in a later dyno.wasm, says that it is not there
        const imports = {};
        for (const want of WebAssembly.Module.imports(module)) {
            if (want.kind !== 'function') continue;
            imports[want.module] = imports[want.module] || {};
            imports[want.module][want.name] = wasi[want.name] || (() => NOSYS);
        }

        // a line that never got its end
        const ending = () => {
            const rest = (fd) => (open.has(fd) ? open.get(fd).text.decode() : '');
            const out = rest(1);
            if (out) write(1, out);
            line += rest(2);
            if (line && !dry) write(2, line);
        };
        try {
            const instance = new WebAssembly.Instance(module, imports);
            memory = instance.exports.memory;
            instance.exports._start();
            ending();
            return { code: 0 };
        } catch (e) {
            ending();
            if (e instanceof Ended) return { code: e.code };
            if (e instanceof TooMuch) return { code: null, stopped: 'output' };
            if (dry) return { code: null, stopped: 'memory' };
            // Chrome and Safari say "Maximum call stack size exceeded", Firefox "too much recursion"
            const said = String(e && e.message ? e.message : e);
            return { code: null, stopped: /call stack|recursion/i.test(said) ? 'stack' : 'crash', said };
        }
    }

    root.dynoRun = dynoRun;
})(typeof self !== 'undefined' ? self : globalThis);
