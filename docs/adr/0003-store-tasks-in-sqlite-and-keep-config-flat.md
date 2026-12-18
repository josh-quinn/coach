# 0003. Store tasks in SQLite and keep config flat

- **Status**: Accepted
- **Date**: 2026-12-11
- **Spec**: "Recommended MVP" in `.claude/progress.md`

## Context

`coach add` must save a task and return in under 100 ms, offline. Later features add
check-ins, steps and completion history, so the store must grow without a data migration
for the task fields known today. The owner keeps hand-edited tool config under
`~/.config/jq-tools/<tool>/`, and keeps user data elsewhere.

## Decision

We will store tasks in one SQLite file, through the `rusqlite` crate with the `bundled`
feature, so no system SQLite is needed. The schema version lives in `PRAGMA user_version`
(1 when this was written; it has grown with each feature, see ADR 0007 for v6). The `tasks` table already holds `status` (open, done, skipped) and `slot` (work,
after, weekend) as CHECKed text columns, so later features need no migration for them.

We will read config from `<root>/coach/config.yaml`, where the root is `TOOLS_CONFIG`, then
`JQ_TOOLS_CONFIG`, then `~/.config/jq-tools`. The file holds flat `key: value` lines, parsed
by hand with std. coach creates it with defaults on first run and never rewrites it.

We will keep user data apart from config. The database path is a config setting, with
the default `~/development/coach/coach.db`.

## Consequences

- One new crate (`rusqlite`, with its bundled C SQLite build) enters the supply chain and
  passes `cargo deny check`. Builds compile SQLite, so a clean build is slower.
- No YAML crate. Only flat `key: value` lines are supported. Nested or list values would
  need a new decision, likely a YAML crate.
- A database written by a newer coach is refused rather than guessed at.
- Tests point `TOOLS_CONFIG` at a temp dir and never touch the real home.

## Alternatives considered

- **Plain JSON or text file**: no queries, and rewriting the whole file on each add risks
  corruption.
- **System SQLite**: smaller binary, but needs a library on every machine and in CI.
- **A YAML crate for config**: more syntax than flat settings need, and one more dependency.
