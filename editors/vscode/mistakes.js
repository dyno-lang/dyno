// Reads what `dyno check --json` prints: one mistake on each line.
// Lines and columns start at 1 there, and at 0 in the editor.
function mistakes(output) {
    const found = [];
    for (const line of output.split('\n')) {
        if (!line.startsWith('{')) continue;
        let m;
        try {
            m = JSON.parse(line);
        } catch {
            continue;
        }
        if (typeof m.file !== 'string' || typeof m.line !== 'number') continue;
        const start = { line: m.line - 1, col: Math.max(m.col - 1, 0) };
        // an older dyno doesn't say where it ends
        let end = { line: (m.end_line || m.line) - 1, col: Math.max((m.end_col || m.col + 1) - 1, 0) };
        if (end.line < start.line || (end.line === start.line && end.col <= start.col)) {
            end = { line: start.line, col: start.col + 1 };
        }
        let text = m.message;
        if (m.fix) text += '\n' + m.fix;
        for (const note of m.notes || []) text += '\n' + note;
        found.push({ file: m.file, code: m.code, text, start, end });
    }
    return found;
}

module.exports = { mistakes };
