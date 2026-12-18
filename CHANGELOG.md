# Changelog

All notable changes are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
[Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added

- The database file is now readable by its owner only (mode 0600), including an existing one.
- `coach plan` asks planner mode or default mode at a terminal. `--mode default|planner` and the
  `plan_mode` config key control it. Default mode is unchanged and nothing is asked without a
  terminal. Planner mode shows unplanned tasks as a space-bar multi-select
  (`inquire` crate, ADR 0011) and asks before more than 3 are ticked. Then it interviews you about
  each ticked task (up to 5 questions, one at a time), proposes a plan with an if-then cue, an
  obstacle plan, steps, estimate and priority, lets you edit it, and saves each task when you
  confirm. Schema version 7 adds the two notes; `coach show` prints them. Your answers are sent
  to Claude along with the task text.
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
- Colour on terminals, from the terminal's own 16-colour theme: teal headings, bold green
  commands, bold yellow ids, dim blue details. Red marks only the `coach:` prefix of an
  error. `--color auto|always|never` (before or after the command), `NO_COLOR` and
  `CLICOLOR_FORCE` choose. Output is byte-identical with colour off, so pipes and scripts
  are unchanged.
- A full help guide behind `coach`, `coach --help`, `-h` and `coach help`, and help for each
  command with `coach <command> --help` or `coach help <command>`. It lists commands,
  options, a typical day, examples, skip reasons, every config key with its default and range,
  environment variables, files, privacy and exit codes. An unknown command exits 2 with a hint.
- `make install` puts `coach` on your PATH (`~/.cargo/bin`); `make uninstall` removes it.
- Repository setup: hooks, CI gates, Dependabot, release workflow.
- `coach add -i` (or `--interactive`): add many tasks, one per line, until a blank line.
  At a terminal it uses `rustyline` (ADR 0008), so Tab completes `@group` names.
- Groups: slash-path folders such as `work/projx` (schema version 6, ADR 0007). `coach add
  --group PATH`, `@path text` lines in `add -i`, `coach move <id> <group|none>`, `coach groups
  [--names]`, and `--group PATH` on `list`, `plan` and `today` (sub-groups included).
- `coach completions bash|zsh|fish`: Tab completes commands and group names.
- `coach list` rows now read id, time added (`Fri 18 Dec 12:02`, in `utc_offset_minutes`),
  group and text, ordered by group then oldest.

### Changed
- `plan` with the `claude` backend now removes every `ANTHROPIC_*` variable from the child's
  environment, not just the key, token and base URL (ADR 0009).
- `utc_offset_minutes` also sets the times `coach list` shows.

- Usage errors for unknown commands and options now say `unknown command` or `unknown option`
  and point to `coach --help` instead of printing the whole usage text. Exit code 2 is unchanged.
