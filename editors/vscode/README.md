# Neon for VS Code

TextMate grammar and language configuration for Neon (`.n` files): highlighting
for keywords, strings, numbers, and operators, plus function and method calls,
parameters, `self`, the implicit `it` of a trailing block, properties, type
names, enum variants, struct fields, and invalid string escapes; comment
toggling and continuation on Enter, bracket matching/auto-closing, and
indentation on brackets. `.n` files get the Ne icon in the explorer and tabs
when the active file icon theme has none of its own. Fenced code blocks tagged
`neon` in Markdown are highlighted too.

Format Document and format on save run `neon fmt` on the buffer. Format on save is on by default
for Neon files. The binary comes from the `neon.path` setting, which defaults to `neon` on your
`PATH`. It is a user or machine setting; workspace values are ignored. If `neon fmt` exits 65
because the file does not parse, the buffer is left unchanged and no message is shown. Any other
failure shows an error notification: a binary that cannot be run, one that dies from a signal, or
one that exits with any other code, which the notification names. It shows once per `neon.path`
value and failure, and again after a run that formatted the document or reported a parse error
(exit 0 or 65). A cancelled run leaves the document unchanged. The extension
does not run in Restricted Mode, but the grammar still colors files.

Compile errors show as diagnostics (red squiggles and entries in the Problems panel). Opening or
saving a Neon file runs `neon --check --json` on it with the same `neon.path` binary. An error in
an imported module appears on that module's file (on its open editor when it is open). Positions
come from the files on disk, which is what neon checked, even when an editor holds unsaved edits.
Each check replaces that file's previous contribution, and closing the file drops it; a module's
diagnostics are the union of what every open file's check reports for it. A binary that cannot be
run, dies from a signal, exits with a code other than 0 or 65, or prints unreadable output shows
one error notification (under the same once-per-value rule as formatting) and leaves no
diagnostics for that file.

Semantic highlighting colors the names the compiler resolves: functions, parameters, variables,
structs, enums and their variants, and module names, with declaration, read-only and
standard-library modifiers. It runs `neon --semantic-tokens` on the buffer, unsaved edits
included, and the grammar colors everything else. When the buffer does not parse or the run
fails, the last colors stay and no message is shown. It is on by default for Neon files.

Snippets expand common forms: `fn`, `struct`, `impl`, `enum`, `match`, `for`, `while`, `try`, and
`use`. Each is formatted as `neon fmt` prints it.

## Install

Download `neon-X.Y.Z.vsix` from the [GitHub Releases page](https://github.com/patbuc/neon/releases),
then install it:

```bash
code --install-extension neon-X.Y.Z.vsix
```

The extension isn't published to the Marketplace; releases are the only distribution channel.

## Try it locally

```bash
ln -s "$(pwd)/editors/vscode" ~/.vscode/extensions/neon
```

Then reload VS Code window (`Developer: Reload Window`) and open a `.n` file.

## Tests

```bash
cargo build
cd editors/vscode
npm ci
npm test
```

`npm test` runs the `vscode-tmgrammar-test` assertion tests in `tests/*.test.n`, then
`tests/differential.js`, which tokenizes every script in `tests/scripts/` with both the Neon
scanner (via `neon --tokens`) and the grammar, and fails if a keyword, string, interpolation, or
number token lands in the wrong scope. The differential test looks for the Neon binary at
`target/debug/neon`; set `NEON_BIN` to point at a different build.

`npm test` also runs `tests/extension.test.js` with `node --test`. Like the differential test, the
extension tests use the binary at `target/debug/neon`, or `NEON_BIN` when set.
`tests/snippets.test.js` expands every snippet with its placeholder defaults and checks that
`neon --check` accepts the result and `neon fmt` leaves it unchanged.

## Release

Bump `version` in `package.json`, merge to `main`, then push a tag `vscode-vX.Y.Z` matching
that version. The `vscode-release.yml` workflow packages the extension and attaches the VSIX
to a GitHub Release for that tag.
