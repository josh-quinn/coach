# 0008. Use rustyline for line editing in `coach add -i`
- **Status**: Accepted
- **Date**: 2026-12-18
## Context
`coach add -i` should complete `@group` names with Tab. The standard library cannot read a
terminal key by key, so completion needs a line editor.
## Decision
We will depend on `rustyline` 19 with default features off (no history file, no custom key
bindings, no home-directory lookup), and use it only when stdin is a terminal. Piped input
keeps the plain `BufRead` path, so scripts and tests behave as before. `deny.toml` now allows
BSL-1.0, the licence of `clipboard-win`, which rustyline pulls in on Windows only.
## Consequences
About ten new crates (mostly `nix`, `libc`, `unicode-*`). Tab completion and arrow-key editing
work in `add -i`. The editor cannot be driven by the test suite, so the completion logic is a
pure function with unit tests, and the terminal path was checked by hand in a pseudo-terminal.
## Alternatives considered
- **Hand-written raw-mode input**: needs `unsafe` or `libc` calls and re-implements editing.
- **No completion**: the owner asked for it.
