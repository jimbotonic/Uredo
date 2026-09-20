# Uredo for VS Code

Language support for `.ure` files, served by the Uredo compiler itself. Everything the editor shows
comes from the same front end `uredo check` uses — an editor and a build that disagree about a file
are two implementations, and Uredo has one.

| | |
|---|---|
| Diagnostics | errors, warnings and the `uredo lint` findings, on the Uredo line |
| Hover | what `uredo explain` says: the elaboration, the rule behind it, what was inserted |
| Outline | fields, nested methods, variants and impl items under their parent |
| Go to definition | item-level, and across the sibling files §20.3 makes modules |
| Completion | the items in scope and the keywords — and nothing after `.` or `::` |
| Formatting | §29's formatter, which refuses a file that does not compile |
| Highlighting | including `rust { … }` blocks, highlighted as Rust |

**Rename and code actions are not offered.** They need a lossless parse — one that keeps every
token and space so the source can be reconstructed — and Uredo's parser keeps no trivia. It is
*tolerant*, which is a different thing and the one that matters while typing: it recovers at item
boundaries, so a file with one broken line still answers for every other item.

## Install

The compiler is the server, so build it first:

```bash
cd compiler && cargo build --release
```

Then package this directory and install the result:

```bash
cd editors/vscode
npm install
npx @vscode/vsce package                      # writes uredo-0.1.0.vsix
code --install-extension uredo-0.1.0.vsix
```

**Copying or symlinking this directory into `~/.vscode/extensions` does not work.** VS Code keeps
an `extensions.json` manifest there and loads what that lists, not what the directory holds; a
hand-placed folder is listed by `code --list-extensions` and then never loaded. Installing the
`.vsix` is what writes the manifest entry.

Then tell it where the compiler is, in your settings:

```json
{ "uredo.server.path": "/absolute/path/to/uredo/compiler/target/release/uredo" }
```

An absolute path rather than `PATH`, because VS Code inherits the environment of whatever launched
it — usually a desktop session that never sourced your shell profile, so a `uredo` you can run in a
terminal is often not one the editor can find.

Finally, **trust the workspace**. VS Code disables third-party extensions in an untrusted folder,
and it does so silently as far as this extension is concerned: the server simply never starts.

## Checking it works

Open a `.ure` file. If the editor is talking to the server there will be a process for it:

```bash
ps -ef | grep 'uredo lsp'
```

Setting `uredo.server.trace` to `verbose` logs every message both ways into the Output panel's
**Uredo** channel, which is the first place to look when something is wrong.

## The highlighting is tested

`npm test` runs the grammar through the same TextMate engine VS Code uses and asserts the scope of
particular pieces of particular lines — including the two orderings that go wrong quietly: a `#`
inside a string is not a comment, and a quote inside a comment does not start a string. A syntax
file is otherwise checked by looking at it, which is how one ships colouring nothing.

## Settings

- `uredo.server.path` — the binary to run `uredo lsp` from. Default `uredo`, looked up on `PATH`.
- `uredo.server.trace` — `off`, `messages` or `verbose`.
