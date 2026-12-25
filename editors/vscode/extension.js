// Shows what dyno says about a file. With `dyno lsp` that is while you type,
// with the type of what the mouse is on and the way to where a name is
// declared. An older dyno has no `lsp`: then `dyno check` runs each time a file
// is opened or saved, and that is all.
const vscode = require('vscode');
const path = require('path');
const { execFile } = require('child_process');
const { mistakes } = require('./mistakes');
const { Client } = require('./client');

function dyno() {
    return vscode.workspace.getConfiguration('dyno').get('path') || 'dyno';
}

let client = null;

function activate(context) {
    const shown = vscode.languages.createDiagnosticCollection('dyno');
    // a mistake can be in a file that this one uses, so remember where each check put some
    const places = new Map();
    let told = false;

    function check(doc) {
        const file = doc.uri.fsPath;
        execFile(dyno(), ['check', '--json', file], { cwd: path.dirname(file), timeout: 30000 }, (error, stdout, stderr) => {
            if (error && error.code === 'ENOENT') {
                if (!told) {
                    told = true;
                    vscode.window.showWarningMessage("Dyno: can't find the `dyno` program. Put it on your path, or say where it is in the setting `dyno.path`.");
                }
                return;
            }
            const byFile = new Map([[file, []]]);
            for (const m of mistakes(stderr + '\n' + stdout)) {
                const range = new vscode.Range(m.start.line, m.start.col, m.end.line, m.end.col);
                const d = new vscode.Diagnostic(range, m.text, vscode.DiagnosticSeverity.Error);
                d.source = 'dyno';
                d.code = m.code;
                if (!byFile.has(m.file)) byFile.set(m.file, []);
                byFile.get(m.file).push(d);
            }
            for (const old of places.get(file) || []) {
                if (!byFile.has(old)) shown.delete(vscode.Uri.file(old));
            }
            places.set(file, [...byFile.keys()]);
            for (const [f, list] of byFile) shown.set(vscode.Uri.file(f), list);
        });
    }

    function forget(doc) {
        for (const f of places.get(doc.uri.fsPath) || []) shown.delete(vscode.Uri.file(f));
        places.delete(doc.uri.fsPath);
    }

    const mine = (doc) => doc.languageId === 'dyno' && doc.uri.scheme === 'file';
    const range = (r) => new vscode.Range(r.start.line, r.start.character, r.end.line, r.end.character);

    let serving = false;
    const server = new Client(
        dyno(),
        (method, params) => {
            if (method !== 'textDocument/publishDiagnostics') return;
            const list = params.diagnostics.map((m) => {
                const d = new vscode.Diagnostic(range(m.range), m.message, vscode.DiagnosticSeverity.Error);
                d.source = 'dyno';
                d.code = m.code;
                return d;
            });
            shown.set(vscode.Uri.parse(params.uri), list);
        },
        () => {
            // it was there and is gone: the old way, with what is on the disk
            if (!serving) return;
            serving = false;
            shown.clear();
            vscode.window.showWarningMessage('Dyno: `dyno lsp` has stopped. Until the window is loaded again, mistakes are shown each time a file is saved.');
            vscode.workspace.textDocuments.filter(mine).forEach(check);
        }
    );
    client = server;
    const ready = server.ask('initialize', { processId: process.pid, rootUri: null, capabilities: {} }).then((answer) => {
        serving = !!answer;
        if (serving) server.tell('initialized', {});
    });

    // What happens to a file goes to the server if there is one, in the order
    // it happened, and else the old way.
    const either = (withServer, without) => (doc) => {
        if (mine(doc)) ready.then(() => (serving ? withServer(doc) : without && without(doc)));
    };
    const name = (doc) => ({ uri: doc.uri.toString() });
    const opened = either((doc) => server.tell('textDocument/didOpen', { textDocument: { ...name(doc), languageId: 'dyno', version: doc.version, text: doc.getText() } }), check);
    // the whole text each time: these files are small
    const changed = either((doc) => server.tell('textDocument/didChange', { textDocument: { ...name(doc), version: doc.version }, contentChanges: [{ text: doc.getText() }] }));
    const saved = either((doc) => server.tell('textDocument/didSave', { textDocument: name(doc) }), check);
    const closed = either((doc) => server.tell('textDocument/didClose', { textDocument: name(doc) }), forget);
    const asks = (method, doc, at) => ready.then(() => (serving ? server.ask(method, { textDocument: name(doc), position: { line: at.line, character: at.character } }) : null));

    context.subscriptions.push(
        shown,
        vscode.workspace.onDidOpenTextDocument(opened),
        vscode.workspace.onDidChangeTextDocument((change) => changed(change.document)),
        vscode.workspace.onDidSaveTextDocument(saved),
        vscode.workspace.onDidCloseTextDocument(closed),
        vscode.languages.registerHoverProvider('dyno', {
            provideHover: (doc, at) => asks('textDocument/hover', doc, at).then((r) => (r ? new vscode.Hover(new vscode.MarkdownString(r.contents.value), r.range && range(r.range)) : null)),
        }),
        vscode.languages.registerDefinitionProvider('dyno', {
            provideDefinition: (doc, at) => asks('textDocument/definition', doc, at).then((r) => (r ? new vscode.Location(vscode.Uri.parse(r.uri), range(r.range)) : null)),
        }),
        vscode.languages.registerDocumentFormattingEditProvider('dyno', {
            // `dyno fmt -` takes the text as it is in the editor, and gives it back in the one layout
            provideDocumentFormattingEdits: (doc) =>
                new Promise((done) => {
                    const text = doc.getText();
                    const child = execFile(dyno(), ['fmt', '-'], { timeout: 10000, maxBuffer: 64 << 20 }, (error, stdout) => {
                        if (error || stdout === text) return done([]);
                        const last = text.split('\n');
                        done([vscode.TextEdit.replace(new vscode.Range(0, 0, last.length - 1, last[last.length - 1].length), stdout)]);
                    });
                    child.stdin.on('error', () => {});
                    child.stdin.end(text);
                }),
        }),
        vscode.commands.registerCommand('dyno.test', () => {
            const doc = vscode.window.activeTextEditor && vscode.window.activeTextEditor.document;
            if (!doc || doc.languageId !== 'dyno') return;
            doc.save().then(() => {
                const terminal = vscode.window.terminals.find((t) => t.name === 'dyno test') || vscode.window.createTerminal('dyno test');
                terminal.show(true);
                terminal.sendText(`"${dyno()}" test "${doc.uri.fsPath}"`);
            });
        }),
        vscode.commands.registerCommand('dyno.guide', () => {
            execFile(dyno(), ['guide'], { maxBuffer: 4 << 20 }, (error, stdout) => {
                if (error) return vscode.window.showWarningMessage("Dyno: can't run `dyno guide`.");
                vscode.workspace.openTextDocument({ content: stdout, language: 'markdown' }).then((d) => vscode.window.showTextDocument(d));
            });
        })
    );
    vscode.workspace.textDocuments.forEach(opened);
}

// The server's exit code, when it has ended.
function deactivate() {
    const server = client;
    client = null;
    return server ? server.stop() : undefined;
}

module.exports = { activate, deactivate };
