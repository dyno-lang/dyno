// Shows what `dyno check` says about a file, each time it is opened or saved.
const vscode = require('vscode');
const path = require('path');
const { execFile } = require('child_process');
const { mistakes } = require('./mistakes');

function dyno() {
    return vscode.workspace.getConfiguration('dyno').get('path') || 'dyno';
}

function activate(context) {
    const shown = vscode.languages.createDiagnosticCollection('dyno');
    // a mistake can be in a file that this one uses, so remember where each check put some
    const places = new Map();
    let told = false;

    function check(doc) {
        if (doc.languageId !== 'dyno' || doc.uri.scheme !== 'file') return;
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

    context.subscriptions.push(
        shown,
        vscode.workspace.onDidOpenTextDocument(check),
        vscode.workspace.onDidSaveTextDocument(check),
        vscode.workspace.onDidCloseTextDocument((doc) => {
            for (const f of places.get(doc.uri.fsPath) || []) shown.delete(vscode.Uri.file(f));
            places.delete(doc.uri.fsPath);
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
    vscode.workspace.textDocuments.forEach(check);
}

function deactivate() {}

module.exports = { activate, deactivate };
