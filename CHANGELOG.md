# Changelog

All notable changes are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
[Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added

- `coach --version` and `coach --help`.
- `coach add <text>` and `coach list`, backed by one SQLite file and a hand-edited
  `config.yaml` created on first run.
- `coach done <id> [--took MIN]` and `coach skip <id> <reason>`. Both remove the task from
  `coach list` and store the minutes or the skip reason.
- Database schema version 2, with an in-place upgrade from version 1.
- `coach plan` sends open, unplanned tasks to the Claude API in one request and stores a
  priority, slot, estimate and 3 to 7 steps for each. `coach show <id>` prints them.
  Needs `ANTHROPIC_API_KEY` with `backend: api`; task text is sent to Anthropic when `plan` runs and nothing
  else is. Capture, list, done and skip stay offline.
- Config keys `model`, `effort` and `api_url`. Missing keys take defaults.
- Database schema version 3 (priority, estimate, planned time, steps), with an in-place
  upgrade from versions 1 and 2.
- `coach morning`, a check-in of sleep, energy and mood (1 to 5), an optional note and five
  optional self-care taps. It stores one row and replies kindly. No AI and no network.
- Database schema version 4 (check-ins), with an in-place upgrade from versions 1 to 3.
- Database schema version 5: `done` and `skip` record when a task was closed, with an
  in-place upgrade from versions 1 to 4. Tasks closed earlier have no close time.
- Config keys `utc_offset_minutes` (-720 to 840, default 0) and `focus_count` (1 to 5,
  default 3), both optional. They are checked only when `coach today` runs.
- `coach today` picks today's focus (3 tasks by default) from recent check-ins, skips and
  actual-versus-estimate minutes, and prints each task with its first step. A fixed rule,
  no AI, no network. See ADR 0005.
- `coach plan` runs the installed `claude` CLI headless by default, under your Claude login,
  so it needs no API key. Config keys `backend` (`claude` or `api`, default `claude`) and
  `claude_command` (default `claude`). `backend: api` keeps the API-key path. See ADR 0006.
- Repository setup: hooks, CI gates, Dependabot, release workflow.
