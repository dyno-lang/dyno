# Dyno in an editor

`dyno lsp` is a language server. An editor starts it, talks to it in the
Language Server Protocol over its input and output, and shows what it says.

What it gives:

- The mistakes in a file while you type: the ones `dyno check` prints, each
  with the way to fix it. A mistake in a file that you `use` is shown in that
  file.
- The type of what the cursor is on, written the way Dyno writes types:
  `m/s`, `point in Camera`, `m/s in Base`, `Speed`. For a function it is its
  first line and the comment above it.
- Where a name is declared: a variable, a function, a type, a constant, a
  frame, a field. Also when that is in another file.

It checks the text that is in the editor, saved or not. There is nothing to
set up in a project. It has no completion, renaming or formatting.

How much it knows depends on how whole the program is. With a mistake inside
a function there are types up to the mistake in that function, and all of them
in the other functions. With a mistake in a declaration outside of the
functions, such as a field whose type doesn't exist, or with a mistake in the
grammar, such as a brace that is missing, it only finds the names that are
declared at the top of the files, until that is mended.

## VS Code

[vscode](vscode) is an extension with colours that starts `dyno lsp` for you.
Its README says how to put it in.

## Vim

[vim](vim) has the colours. Copy it into the folder where Vim keeps yours:

```sh
mkdir -p ~/.vim && cp -r editors/vim/. ~/.vim/
```

A `.dy` file is then `dyno`, and has colours when `syntax on` is in your
`vimrc`. The words are the ones of the VS Code extension. Tried with Vim 9.1.
Vim has no language client of its own, so this is without `dyno lsp`.

## Neovim

Not tried. The colours are the same files, in another folder:

```sh
mkdir -p ~/.config/nvim && cp -r editors/vim/. ~/.config/nvim/
```

For `dyno lsp`, with Neovim 0.11 or newer, in `init.lua`:

```lua
vim.filetype.add({ extension = { dy = 'dyno' } })
vim.lsp.config('dyno', { cmd = { 'dyno', 'lsp' }, filetypes = { 'dyno' } })
vim.lsp.enable('dyno')
```

`K` shows the type and `CTRL-]` goes to the declaration.

## Helix

Not tried. In `~/.config/helix/languages.toml`:

```toml
[language-server.dyno]
command = "dyno"
args = ["lsp"]

[[language]]
name = "dyno"
scope = "source.dyno"
file-types = ["dy"]
roots = []
comment-token = "//"
indent = { tab-width = 4, unit = "    " }
language-servers = ["dyno"]
```

`space` `k` shows the type and `g` `d` goes to the declaration. There are no
colours: Helix takes those from a tree-sitter grammar, and Dyno has none yet.

## Zed

Nothing yet. Zed takes a new language and its server from an extension, not
from a few lines of settings, and nobody has written one for Dyno.

## Any other editor

The command is `dyno lsp`, with nothing after it, for files that end in `.dy`.
It wants the whole text with each change, and says so when the editor asks
what it can do. Places are counted in UTF-16, which is what editors expect
unless they say otherwise.

`cargo test --test lsp` talks to it the way an editor does. Outside of that
test, only the VS Code extension has been run against it, and that without VS
Code: see its README.
