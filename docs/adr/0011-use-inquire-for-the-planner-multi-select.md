# 0011. Use inquire for the planner multi-select
- **Status**: Accepted
- **Date**: 2026-12-18
## Context
Planner mode ([ADR 0010](0010-add-a-planner-mode-to-plan.md)) starts with a list of unplanned tasks
where space ticks a task and Enter confirms. The standard library cannot read a terminal key by key,
and `rustyline` (ADR 0008) edits one line, not a menu.
## Decision
We will depend on `inquire` 0.9.5 with default features off and only `crossterm` on. That leaves out
the fuzzy matcher, the derive macros and the one-liner helpers. It is used for the multi-select and
the "Are you sure?" question, and only when stdin and stdout are terminals; planner mode refuses to
run otherwise. The ticking and confirmation logic sits behind a `Chooser` trait, so tests use a fake.
`cargo deny check` passes with no change to `deny.toml` (inquire is MIT).
## Consequences
About 27 new crates (crossterm, mio, signal-hook, parking_lot, `unicode-*` and a derive macro that
pulls a second `syn`, which `cargo deny` reports as a duplicate warning). The menu cannot be driven
by the test suite, so the selection rules are unit tested and the terminal path was checked by hand in
a pseudo-terminal.
## Alternatives considered
- **A numbered list read with `read_line`**: no new crate, but not the space-bar menu the owner asked for.
- **Hand-written raw-mode menu**: needs `unsafe` or `libc` calls and a lot of terminal code.
