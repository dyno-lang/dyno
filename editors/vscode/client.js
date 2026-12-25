// Talks to `dyno lsp`: starts it, sends it messages, and gives back what it
// says. Editors usually take a package for this, and this extension has none.
const { spawn } = require('child_process');

class Client {
    // `told(method, params)` gets what the server says without being asked.
    // `gone()` is called once if it ends by itself, or can't be started.
    constructor(program, told, gone) {
        this.told = told;
        this.gone = gone;
        this.waiting = new Map();
        this.asked = 0;
        this.got = Buffer.alloc(0);
        this.alive = true;
        this.stopping = false;
        this.child = spawn(program, ['lsp'], { stdio: ['pipe', 'pipe', 'ignore'] });
        this.ended = new Promise((done) => {
            const end = (code) => {
                if (!this.alive) return;
                this.alive = false;
                for (const answer of this.waiting.values()) answer(null);
                this.waiting.clear();
                if (!this.stopping) this.gone();
                done(typeof code === 'number' ? code : null);
            };
            this.child.on('error', end);
            this.child.on('exit', end);
        });
        // a message to a server that has just ended is lost, and that is all
        this.child.stdin.on('error', () => {});
        this.child.stdout.on('data', (piece) => this.read(piece));
    }

    // A message is a header with the length of what follows in bytes, an empty
    // line, and then JSON.
    read(piece) {
        this.got = Buffer.concat([this.got, piece]);
        for (;;) {
            const head = this.got.indexOf('\r\n\r\n');
            if (head < 0) return;
            const length = /content-length: *(\d+)/i.exec(this.got.toString('latin1', 0, head));
            if (!length) {
                this.got = this.got.subarray(head + 4);
                continue;
            }
            const end = head + 4 + Number(length[1]);
            if (this.got.length < end) return;
            const body = this.got.toString('utf8', head + 4, end);
            this.got = this.got.subarray(end);
            let m;
            try {
                m = JSON.parse(body);
            } catch {
                continue;
            }
            if (typeof m.method === 'string') {
                this.told(m.method, m.params);
            } else if (this.waiting.has(m.id)) {
                const answer = this.waiting.get(m.id);
                this.waiting.delete(m.id);
                answer(m.error ? null : m.result);
            }
        }
    }

    send(message) {
        if (!this.alive) return;
        const body = Buffer.from(JSON.stringify({ jsonrpc: '2.0', ...message }), 'utf8');
        this.child.stdin.write(Buffer.concat([Buffer.from(`Content-Length: ${body.length}\r\n\r\n`, 'latin1'), body]));
    }

    tell(method, params) {
        this.send({ method, params });
    }

    // The answer, or null if there is none.
    ask(method, params) {
        if (!this.alive) return Promise.resolve(null);
        return new Promise((answer) => {
            this.asked += 1;
            this.waiting.set(this.asked, answer);
            this.send({ id: this.asked, method, params });
        });
    }

    // Says goodbye and gives the server's exit code. A server that doesn't go
    // by itself is ended.
    stop() {
        if (this.alive) {
            this.stopping = true;
            const kill = setTimeout(() => this.child.kill(), 2000);
            this.ended.then(() => clearTimeout(kill));
            this.ask('shutdown', null).then(() => this.tell('exit', null));
        }
        return this.ended;
    }
}

module.exports = { Client };
