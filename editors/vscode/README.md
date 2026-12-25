# Dyno for VS Code

Colours for `.dy` files, and what the compiler says about a file each time you
open or save it, underlined where the mistake is. The line that says how to fix
it comes with it.

It runs `dyno check`, so `dyno` has to be on your path, or the setting
`dyno.path` has to say where it is.

It is not in the marketplace yet. To use it, copy this folder into the folder
where VS Code keeps its extensions, and start VS Code again:

```sh
cp -r editors/vscode ~/.vscode/extensions/dyno-lang.dyno-0.1.0
```

Two commands are in the command palette: `Dyno: Run the tests of this file`
and `Dyno: Show the guide`.

`node editors/vscode/test.js target/release/dyno` tries the colours and the
mistakes without the editor. That is how it has been tried so far: it has not
been opened in VS Code itself yet.
