# Dyno for VS Code

Colours for `.dy` files, and what the compiler says about a file while you
type, underlined where the mistake is. The line that says how to fix it comes
with it.

With the mouse on a name you see its type, with its unit and its frame, and for
a function its first line and the comment above it. "Go to Definition" goes to
where a name is declared, also when that is in a file you `use`. "Format
Document" puts the file into the one layout of `dyno fmt`.

For all of this it starts `dyno lsp`, so `dyno` has to be on your path, or the
setting `dyno.path` has to say where it is. Load the window again after you
change that setting. Dyno 0.2.0 and older have no `lsp`: with those the
extension runs `dyno check` each time you open or save a file, and shows the
mistakes and nothing else.

It is not in the marketplace yet. To use it, copy this folder into the folder
where VS Code keeps its extensions, and start VS Code again:

```sh
cp -r editors/vscode ~/.vscode/extensions/dyno-lang.dyno-0.1.0
```

Two commands are in the command palette: `Dyno: Run the tests of this file`
and `Dyno: Show the guide`.

`node editors/vscode/test.js target/release/dyno` tries the colours, and the
rest against the real `dyno lsp`, without the editor: a few objects stand in
for VS Code. That is how it has been tried so far. It has not been opened in VS
Code itself yet.
