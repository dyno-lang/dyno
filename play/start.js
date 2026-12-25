// Starts `dyno` in a worker, and ends it: when it is done, when somebody stops
// it, or when it has run for longer than a program gets on the page. A worker
// that was ended can't be used again, so every run has a new one.
(function (root) {
    'use strict';

    //   worker    makes the worker: () => new Worker('worker.js')
    //   module    dyno.wasm, compiled
    //   args      ['test', 'pump.dy']
    //   files     { 'pump.dy': 'the program' }
    //   seconds   how long it may run
    //   most      how many bytes it may print
    //   write     called with 1 or 2 and a text, for what is printed
    //   done      called once, with { code }, or { code: null, stopped, said }
    //             for a run that did not come to its end
    //
    // Gives the function that stops the run.
    function dynoStart(job) {
        const worker = job.worker();
        let over = false;
        let timer = null;
        const end = (result) => {
            if (over) return;
            over = true;
            clearTimeout(timer);
            worker.terminate();
            job.done(result);
        };
        timer = setTimeout(() => end({ code: null, stopped: 'time' }), job.seconds * 1000);
        worker.onmessage = (e) => {
            if (over) return;
            if (e.data.end) end(e.data.end);
            else job.write(e.data.fd, e.data.text);
        };
        worker.onerror = (e) => end({ code: null, stopped: 'crash', said: (e && e.message) || 'the worker did not start' });
        worker.postMessage({ module: job.module, args: job.args, files: job.files, stdin: job.stdin || '', most: job.most });
        return () => end({ code: null, stopped: 'button' });
    }

    // What the page says under a run that did not end by itself, or that ended
    // well without a word. Everything else is what `dyno` printed.
    function dynoNote(result, job, printed) {
        switch (result.stopped) {
            case 'time':
                return `stopped after ${job.seconds} seconds without an end. A \`sleep\` takes no time on this page, so a loop that is never left keeps running`;
            case 'button':
                return 'stopped';
            case 'output':
                return 'stopped: it printed more than this page keeps';
            case 'memory':
                return 'stopped: it asked for more memory than a program gets on this page, which is 512 MB';
            case 'stack':
                return "stopped: the browser's stack is full. Something called itself, or is nested, deeper than a browser has room for. The `dyno` that you download has far more";
            case 'crash':
                return `\`dyno\` broke off in the browser: ${result.said}`;
        }
        if (result.code !== 0 || printed) return null;
        return job.args[0] === 'check' ? 'no mistakes' : 'it came to its end and printed nothing';
    }

    root.dynoStart = dynoStart;
    root.dynoNote = dynoNote;
})(typeof self !== 'undefined' ? self : globalThis);
