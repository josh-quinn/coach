# coach: progress

## Goal

A Rust command-line tool, later an app. The one-line description of what coach does is
still to come from the owner.

## Decisions

- 2026-12-11: Private repo, solo, GitHub Pro, owned by Josh Quinn, no licence yet.
  Setup follows jq-repo-setup; the full reasoning is in docs/adr/0002.
- 2026-12-11: Rust toolchain via mise globally; `rust-toolchain.toml` pins the stable channel.
- 2026-12-11: OpenSSF Best Practices badge deferred until the repo is public.
- 2026-12-11: No OSV-Scanner (sends dependency names to api.osv.dev); cargo-deny instead.
- 2026-12-11: Opengrep kept at v1.33.1 (template-verified); v2.x renamed its assets, so
  upgrading needs a checked change to sast.yml.

- 2026-12-11: Build our own lean MVP (see Research). Storage is SQLite via rusqlite (bundled);
  config is a hand-parsed flat `key: value` file at ~/.config/jq-tools/coach/config.yaml;
  details in docs/adr/0003.

- 2026-12-11: AI model for `plan`/`morning` is claude-sonnet-5-5 at medium effort (owner's call, not
  Haiku). Both are config settings (`model`, `effort`). Cost estimate rises to roughly 3-6 USD a month
  (unmeasured; check current pricing). Peak-hours setting dropped (owner: don't worry about it).

- 2026-12-11: "Today" = the UTC day shifted by config `utc_offset_minutes` (default 0; owner is in Ireland:
  0 in winter, 60 in summer). Focus count is config `focus_count` (default 3). Focus-picker wording uses a
  fixed table now; Claude-worded suggestions are not built (deviation from the feature text, flagged to owner).

- 2026-12-11: Owner has no API key and wants to use their Claude login. `plan` gets a second backend that runs
  the `claude` CLI headless (`claude -p`), which uses the login. Config `backend: claude|api`, default `claude`.
  The API backend stays as an option (ADR 0004 stands; new ADR 0006 adds the CLI backend).

- 2026-12-18 groups (owner answers): group = slash path string on the task, not a separate table; auto-created on first use;
  ungrouped stays valid; regrouping later via `coach move`; `--group X` filters include sub-groups; scope list, today and plan;
  `add --group` sets the session group and inline `@path text` in `add -i` overrides it per line (my choice of `@`: a leading
  `/` would collide with tasks like "/etc fix"); paths lowercased, trimmed, no empty segments. Tab completion wanted in
  add -i and for --group in shells.

- 2026-12-18 planner mode (owner answers): coach drives interview turns itself (works with both backends, fake client in tests);
  `inquire` crate for the space-bar multi-select; research and design first, no code this session. Warning above 3 tasks is a
  design choice (matches focus_count), not a research threshold. ADR 0010 (Proposed). Evidence: docs/research/adhd-planner-evidence.md.
- plan-mode-prompt: until the planner feature lands, choosing planner mode (prompt or `--mode planner`) exits 1 with "planner mode is not built yet"
  and changes nothing. Ctrl-D at the question means default mode; Enter means the `plan_mode` setting; three unreadable answers is an error.
  A bad `plan_mode` setting stops `plan` even without a terminal, like a bad `backend`. The prompt uses plain stdin (no new crate).
- plan-multiselect: the warning threshold is a fixed 3 (ADR 0010), not the `focus_count` setting. "Are you sure?" defaults to no; no or Esc
  returns to the list, Esc on the list cancels with nothing changed. Planner mode needs stdin and stdout to be terminals, else exit 1.
  Until plan-interview lands it prints the chosen ids and saves nothing (exit 0). inquire: default features off, crossterm only (ADR 0011).
- plan-interview: coach sends the whole transcript every turn (no `--resume`); ADR 0012 supersedes that clause of ADR 0010. Max 5 questions per
  task, a sixth question is an error. One flat turn schema (`kind` question|proposal, all fields required). Each task is saved in its own transaction;
  Esc at a question or "Stop here" ends the run, "Skip" leaves one task unplanned. Priority and slot come from the model; the user can edit
  if-then, steps, estimate, obstacle plan and priority (not slot). Schema v7 = two nullable TEXT columns (if_then, obstacle_plan).
- plan-prompts-review: the owner approved the interview and short-list wording in src/planner_prompts.rs on 2026-12-18, as it stood, including the examples
  in questions and the [row 3] tag. No clinician or researcher review has happened and none is arranged; do not describe the wording as clinically reviewed.
  ADR 0010 is now Accepted.

## Open questions
- groups: tab completion inside `add -i` needs a line editor (rustyline crate: new dependency, needs a reason and
  `cargo deny check`; stdlib cannot do it). OK to add it, or ship groups first and do completion after?

- What does coach do? (README one-liner and Cargo.toml description.) Draft from the brief:
  "An ADHD-friendly task capture and daily-focus coach for the terminal."
- Which licence, if any? RESOLVED 2026-12-31: Apache-2.0 (ADR 0013, PR 14). Owner may monetise via an app or hosted service; the CLI source is free for anyone to use.
- Decided (2026-12-11): use / extend / build? See "Research" below. Recommendation:
  build a lean MVP. RESOLVED 2026-12-11: owner chose to build.

## Research: does this already exist? (2026-12-11)

The brief: fast CLI capture; AI sorts into work-day / after-work / weekend; ADHD-sized steps;
morning check-in with pattern spotting; feedback tunes task count and size; picks today's focus.

Method: web searches plus a `gh api` check of stars, licence and last push. Feature claims for
the third-party listings come from READMEs and directory pages, not from running the tools.
Treat "covers" as claimed, not tested.

### Closest candidates

| Tool | Covers | Missing | Local? |
|---|---|---|---|
| [ran2207/adhd-planner-ai](https://github.com/ran2207/adhd-planner-ai) (MIT, TS, 13 stars, last push 2026-02) | AI chunking of tasks, proactive check-ins, time-blind scheduling, dopamine-aware framing | No CLI/TUI; no pattern analysis or feedback loop that resizes tasks (not claimed); Apple Reminders sync; tiny, one-person project | Code local; AI calls go to the Claude API |
| [matkatmusic/adhd](https://github.com/matkatmusic/adhd) (GPL-3.0, 0 stars, 2026-04) Claude plugin | Slash commands: break down, prioritise, time-block, evening shutdown, `/momentum`, `/reset` | No terminal capture outside Claude; no stored history, so no pattern spotting; GPL | Runs in Claude Code; data stays local |
| [lauriliivamagi/task](https://github.com/lauriliivamagi/task) (MIT, TS, 6 stars, 2026-11) | Real CLI + TUI + JSON HTTP API | Not ADHD-specific; no AI, slots, steps, check-in | Yes |
| [Taskwarrior](https://github.com/GothenburgBitFactory/taskwarrior) (MIT, C++, 6.2k stars, active) | Mature fast capture, tags, priorities, scripting, hooks | No AI, steps, check-in; wants hand-tuned config | Yes |
| [Super Productivity](https://github.com/super-productivity/super-productivity) (MIT, 24.5k stars, active) | Polished, ADHD-aware timeboxing, local REST API, MCP server | GUI/Electron, not terminal; no check-in/pattern loop | Yes (local-first) |

Also seen, not verified or not a fit: Altair (getaltair/altair, ADHD-focused Flutter+FastAPI+Postgres;
the repo path I tried returned 404, so unconfirmed), FocusBuddy (browser, offline chunker),
Goblin.tools Magic ToDo (the model for "spiciness" step sizing; hosted web app, not open source
as far as I could find), Tiimo (commercial app), ADHD-Checkin skill (local Markdown, 10-minute
check-ins; found on a directory page only).

### Finding

No tool combines all five of: terminal capture, slot sorting, ADHD-sized steps, check-in with
pattern analysis, and a feedback loop that resizes the day. Check-in + chunking exist in
fragments (Claude skills, adhd-planner-ai). Terminal capture exists separately (Taskwarrior,
task). The feedback loop (check-in answers change task count and size) is the missing piece in
everything I found. That loop is the point of the project.

### Options

1. Use existing: Taskwarrior for capture plus a Claude skill (matkatmusic) for breakdown.
   Cheap, works today, but no stored check-ins, so no patterns and no auto-adjusting.
2. Extend: Taskwarrior (or `task`) as the store, add AI layer on top. Pays for a second
   data model (UDAs) and a C++/TS dependency; check-in data still needs its own store.
3. **Build a lean MVP (recommended).** The core value is the loop, which nothing provides.
   The storage and capture parts are small. The repo already exists as a Rust CLI skeleton.

### Recommended MVP (about a week of evenings)

**In scope**
- `coach add "text"` (alias `coach a`): writes one row, returns in under 100 ms, no AI, no network.
  Optional `--when work|after|weekend`.
- `coach plan`: sends untriaged tasks to Claude once; gets back priority, slot, and 3-7 steps
  (each under about 10 minutes, first step under 2 minutes). Stored, so it is not recomputed.
- `coach morning`: asks 3 questions (energy 1-5, mood 1-5, how yesterday went, plus free text);
  stores the answers; reads the last 14 days; picks today's focus (default 3 tasks) and prints
  only those, with first steps.
- `coach done <id>` / `coach skip <id> [reason]`: completion and skips are the behaviour data.
- `coach today`: reprint today's focus.
- The loop: a plain rule decides the next day's task count and step size from recent energy and
  completion rate; Claude only writes the wording of its suggestions. Rules are deterministic,
  so they are testable and explainable.

**Left out (until used daily)**
TUI, mobile/app, sync, calendar integration, reminders and notifications, recurring tasks,
projects/tags, multi-user, local model support, weekly pattern report (a simple version of
patterns, e.g. "you skip evening tasks after bad-sleep days", can come in week 2).

**Stack**
Rust (already the repo's language). `rusqlite` (bundled) for storage; `clap` already present
or std parsing; `ureq` + `serde_json` for the Claude API. Each new crate needs a reason and
`cargo deny check` per AGENTS.md. No async runtime.

**Where data lives**
- User data (tasks, check-ins): one SQLite file. Default `~/development/coach/coach.db`, path set in
  config. Not config, so not under jq-tools.
- Config (hand-edited): `~/.config/jq-tools/coach/config.yaml`, created with defaults on first
  run; `TOOLS_CONFIG` env var overrides the root so tests never touch it (per global rule).
  Holds: db path, model name, tasks-per-day default, step-size default, slot hours.
- API key: environment variable `ANTHROPIC_API_KEY` only; never written to config or the db.
- Privacy: task text and check-in answers go to Anthropic when AI runs. Capture and `today`
  stay offline. Flag this in the README. Do not send names or emails.

**How the AI runs: API calls from the binary, not a skill**
- Skill-only is free on a subscription but can't be called from a 100 ms capture, can't run
  unattended, and gives no structured storage; the binary needs the API for `plan` and `morning`.
- Calls are batched: one `plan` call per batch of new tasks and one `morning` call per day.
  Output is a JSON schema, validated before it is stored. A failed call leaves tasks untouched
  and capture keeps working offline.
- Optional later (not MVP): a thin Claude Code skill that shells out to `coach` so you can
  say "do my morning check-in" from a session. Add it only if wanted.
- Model: a small, cheap model for plan and morning (Haiku-class). Name lives in config, so
  you can change it without a release.

**Rough monthly cost (estimate, not measured)**
About 5-15 new tasks per day, one `plan` call per day (about 2k input + 1.5k output tokens)
and one `morning` call (about 4k input + 1k output): roughly 8k tokens in and 3k out per day.
On a Haiku-class model that is about 0.50-1.00 USD per month. Even on a mid-tier model, about
3-6 USD. Check current pricing before relying on this. Rust itself, SQLite and hosting cost 0.

**Build order (one feature per session, each shippable)**
1. `add` + `list` + SQLite + config (daily-usable, no AI)
2. `done` / `skip`
3. `plan` (Claude call, JSON in/out, stored)
4. `morning` check-in + storage
5. Focus picker + feedback rule
6. `today` polish; then 1 week of real use before adding anything

**Risks**
- The feedback rule is the hardest to get right; start crude (3 rules) and tune from your data.
- Third-party tool details above are unverified by running them; if you want certainty before
  deciding, a 30-minute trial of matkatmusic/adhd and Taskwarrior would settle option 1.
- Rust CLI plus API client has more setup than a script; a Python prototype would be faster
  to first use, but this repo is already Rust, so I assumed Rust. Say if you prefer otherwise.

## Design inputs: UMAAP guidebook (2026-12-11)

Source: "UMAAP Full Guidebook" (UCD, 47 pages; the owner's own copy, kept outside the repo).
It is a skills course, not a product spec, so these are design principles, not features.
coach is a task tool, not therapy or treatment; it says so in the README.

**Tone and behaviour (applies to every command)**
- Attuned self-manager: warm and moderate demands. Never a "drill sergeant" (no streak
  counters, no overdue shaming, no red lists) and never "anything goes" (still pick a small
  focus list). A skip is data, not failure. Wording is neutral and kind.
- Top 3 a day is the guide's own tactic ("everything else is a bonus"). Keep 3 as the default
  focus count; the loop can lower it, rarely raise it.
- TNT, "the next, smallest possible action" (the guide's example: open the banking app). Every
  task's first step is that small. Steps are not a full plan.
- Time optimism is real: people misjudge duration. Ask the AI for estimates, store the owner's
  actual minutes at `done` (`--took 25`), and correct future estimates by the observed ratio.
- Focus helpers: 10-minute chunks, body doubling, movement breaks, changing place. Suggest
  these as the "how to work on it" advice; do not build timers yet.
- Impulsivity: "wait a week" rule. New ideas go to an inbox and are not scheduled the same
  day. `plan` only slots tasks that have waited for the next planning run.
- Memory is out-of-sight-out-of-mind: `today` must be easy to see (shell prompt or `coach` with
  no args later); checklists for multi-step tasks (already the steps).

**Morning check-in (keep under 60 seconds)**
- Sleep quality 1-5 and energy 1-5 (80% of adults with ADHD report sleep problems; many are
  evening chronotypes, so a slow morning is not a failure and "work-day slot" may not match
  the owner's peak hours; ask when energy peaks and store it in config).
- Mood 1-5. One free-text line on how yesterday went.
- FREES nudge, optional, 5 yes/no taps: Food, Rest, Exercise, Enjoyment, Socialisation.
  Enjoyment and rest are not "earned": the plan may include one such item a day.
- Burnout watch (reduced interoception, so the tool notices instead): several days of low
  energy plus rising skips plus no enjoyment/social items. Response is a lighter day and a
  kind note, never more tasks.

**Skip reasons (the pattern data)**
`coach skip <id>` asks for one of: `frozen` (perfectionism, worried it won't be good enough),
`cant-start` (don't know how to begin), `distracted` (did other tasks instead), `low-energy`,
`no-time`, `other`. The guide names three procrastination types (perfectionism freeze,
avoidance, productive procrastination); the reasons map to them. Suggested responses:
- `frozen`: define "good enough", time-box it to 10 minutes.
- `cant-start`: shrink the first step further or ask what is unclear.
- `distracted`: keep it as one 10-minute chunk, pair with body doubling.
- `low-energy`: move to a lighter day, check sleep and FREES.

**Values (optional, light)**
Up to 3 values in config. A task may carry one (`--value growth`) so the plan can say why it
matters (interest-based motivation, "toward moves"). Not required, never nagging.

**Weekly review ("watering the seeds")**
Week 2 feature: once a week, show a small summary against the six executive-function areas
(organising, focus, impulsivity, emotions, memory, energy) using skip reasons and check-in
scores, and ask one question: what helped?

**Schema and build-order impact**
- `tasks`: add `estimate_min`, `actual_min`, `value`, `skip_reason` (nullable). Needs
  `user_version` 2 (ADR 0003 allows versioned migrations).
- `checkins` table: date, sleep, energy, mood, free text, FREES bits.
- Revised order: 2 `done --took` and `skip <reason>`; 3 `plan` (estimate, steps, slot);
  4 `morning` (check-in); 5 focus picker + feedback rule; 6 weekly review.
- Keep out of MVP: timers, values nagging, burnout alerts beyond the simple rule,
  mindfulness content, anything clinical.

## Log

- 2026-12-11 repo-setup: skeleton CLI (`--version`, `--help`), governance docs, ADRs, hooks,
  Makefile, CI (ci, security, sast, release), Dependabot, cargo-deny policy.
  Next: first feature once the owner describes coach.
- 2026-12-11 research: compared 5 existing tools; none has the check-in -> resize loop.
  Recommended a lean Rust MVP (see Research). No code written. Gotcha: tool claims are from
  READMEs/directories, not tested. Next: owner picks use / extend / build.
- 2026-12-11 capture-add-list: `coach add`/`coach a`, `coach list`, config + SQLite store,
  ADR 0003, 19 tests. Verified: make check exit 0 on main; add takes about 5 ms (debug build).
  Gotchas: worker made 4 commits (config, store, cli, readme), not 1, per AGENTS.md small-commit
  rule. Slot::as_str was dropped (dead code); re-add with `--when`. Next: `done`/`skip` (build order step 2).
- 2026-12-11 design: read UMAAP guidebook; recorded design inputs (tone, check-in, skip reasons,
  estimate-vs-actual, schema v2). No code. Next: `done --took` and `skip <reason>` with the new schema.
- 2026-12-11 done-skip: `done <id> [--took MIN]`, `skip <id> <reason>` (6 typed reasons), schema v2
  with in-place migration (tested from a real v1 DB). 26 unit + 11 integration tests; make check exit 0
  on main. Gotchas: the worker did not run tests red-first; first commit carried a temporary
  `#![expect(dead_code)]` (removed in the next). ADR 0003 still says user_version "now 1".
  Next: `plan` (Claude API; needs estimate_min, value columns, ANTHROPIC_API_KEY, fake client in tests).
- 2026-12-11 plan: `coach plan` (one batched Claude call, claude-sonnet-5-5, effort medium via
  output_config.effort, JSON-schema output, full validation, one transaction) and `coach show <id>`.
  Schema v3 (priority, estimate_min, planned_at, steps table). ureq + serde_json added; ADR 0004.
  58 unit + 20 integration tests; make check exit 0 on main. NOT TESTED against the live API (stub only).
  Gotchas: ureq rustls pulls aws-lc-sys (C build; untested on Linux CI); CDLA licence added to
  deny.toml; 60 s timeout vs 16000 max_tokens may be tight for 25 tasks; no server-side `fallbacks`
  (claude-api skill suggests it for sonnet-5-5; owner to decide). ADR 0003 still says user_version "now 1".
  Next: owner runs `coach plan` once with a real key; then `morning` (checkins table).
- 2026-12-11 morning: `coach morning` (sleep, energy, mood 1-5; optional note; optional FREES y/n),
  stored in `checkins` (schema v4); kind reply from a small unit-tested table; no AI, no network.
  81 unit + 26 integration tests; make check exit 0 on main. Gotchas: `latest_checkin`/`Checkin` carry a
  temporary `expect(dead_code)`; remove when focus-picker lands. No per-day dedupe (see Open questions).
  Prompts end in a newline (answers on the next line). Next: focus-picker (`coach today`).
- 2026-12-11 focus-picker: `coach today` (pure `pick`, deterministic rule: slot by weekday, priority, count 3/2/1 by
  check-in and burnout rule, time calibration, one skip-hint line). Schema v5 (`closed_at`); config
  `utc_offset_minutes`, `focus_count`; ADR 0005. 125 unit + 38 integration tests; make check exit 0 on main.
  Deviation: Claude-worded suggestions NOT built (fixed text table). Gotchas: burnout fires after 3 low-energy
  days even with 0 skips and 0 completions; header count shows tasks listed, not rule count; one offset-60 unit
  test can flake across a UTC midnight. Next: weekly-review (`coach review`), then a week of real use.
- 2026-12-11 plan-claude-cli: `plan` now defaults to `backend: claude` (runs `claude -p` headless under the owner's
  login, empty temp cwd, API env vars removed, 120 s timeout); `backend: api` keeps the key path. ADR 0006.
  148 unit + 48 integration tests; make check exit 0 on main. One real smoke run with dummy tasks worked
  (8 s, exit 0, structured_output read from the envelope). `--bare` does not work with the login (not used).
  Gotchas: login failure arrives as exit 0 + is_error true (handled); hidden env var
  COACH_INTERNAL_CLAUDE_TIMEOUT_MS is test-only; timeout kills only the direct child.
  Next: owner runs `coach plan` on real tasks; then weekly-review after about a week of use.
- 2026-12-11 cli-polish: 16-colour output via style roles (`--color auto|always|never`, NO_COLOR, CLICOLOR_FORCE;
  plain output byte-identical when off), full help guide (`--help`, per-command help, drift tests), `make install`
  (cargo install to ~/.cargo/bin). Installed: `which coach` = ~/.cargo/bin/coach. 182 unit + 60 integration tests;
  make check exit 0 on main. Gotchas: meta colour is dim blue (2;34), may be faint on dark themes (one line in
  src/style.rs); after `add`, --color must come before the command; rerun `make install` after code changes.
  Next: owner uses it for a week, then weekly-review.
- 2026-12-18 add-interactive: `coach add -i` / `--interactive` (new src/interactive.rs): one task per line, blank line or
  Ctrl-D ends, prompts only when stdin is a terminal so piped input works in scripts. Lone -i only; `add -i later` stays text.
  187 unit + 61 integration tests; make check exit 0 on main. Gotchas: make check fails if ANTHROPIC_CUSTOM_HEADERS is set in
  the shell (existing test claude_runs_in_an_empty_folder... expects it unset; run `env -u ANTHROPIC_CUSTOM_HEADERS make check`).
  Next: groups (folder-style buckets), design questions pending.
- 2026-12-18 groups (step 1 of 2): schema v6 `tasks.grp`; `add --group|-g`, `@path text` lines in `add -i`, `move <id> <group|none>`,
  `groups`, `--group` on list/plan/today (sub-groups included); ADR 0007. 193 unit + 64 integration tests; make check exit 0.
  Feature `groups` stays passes:false until tab completion lands (its description includes it; not edited). Gotchas:
  a bare `@path` line in add -i prints an error and saves nothing; `--group` must come before task text; a typo makes a new group.
  Next: rustyline (owner approved) for Tab completion of group names in add -i, then shell completions for --group.
- 2026-12-18 groups (step 2 of 2): Tab completion. `add -i` at a terminal uses rustyline (default features off; ADR 0008,
  deny.toml allows BSL-1.0) and completes `@group`; piped input keeps the plain reader. `coach completions bash|zsh|fish`
  and `coach groups --names` give shell completion for --group/-g and `move <id>`. 198 unit + 65 integration tests;
  make check exit 0. `groups` marked passing. Gotchas: the editor itself is untested in CI (completion logic is a pure
  function; terminal path checked once by hand in a pty); Ctrl-C and Ctrl-D both finish the session; zsh script only
  syntax-checked, bash completion checked by calling it; run `make install` to get the new binary.
- 2026-12-18 list-columns: `coach list` rows are `id  Fri 18 Dec 12:02  group  text` (new src/when.rs, no date crate),
  ordered by group path, then created_at, ungrouped last (shown as `-`). `Task` gained `group`. Time uses config
  `utc_offset_minutes` (default 0 = UTC, so set it for local time); a bad focus setting makes list fall back to UTC
  instead of failing. Integration tests normalise rows (drop the time) via a `rows` helper. 203 unit + 66 integration tests;
  make check exit 0. Decision: list no longer goes through `execute`; it uses `list_output`.
- 2026-12-18 audit-fixes: README/help/CHANGELOG checked against code and brought up to date (groups, add -i, list
  columns, completions, utc_offset_minutes now also drives list times, burnout wording). `plan`'s claude child now loses
  every `ANTHROPIC_*` variable (ADR 0009, supersedes the "keep the rest" part of ADR 0006); the env test no longer depends
  on the shell, so plain `make check` passes even with ANTHROPIC_CUSTOM_HEADERS set. Still open: weekly-review; repo-setup
  still passes:false though its acceptance exits 0 (not flipped); focus-picker description says Claude words suggestions
  but a fixed table does; plan untested against the live API; Linux release build unseen.
- 2026-12-18 planner-design: researched ADHD evidence (search summaries only, not yet read in full), wrote evidence table, ADR 0010, queued 5 features. No code. Gotcha: the Field 2013 link in the table is wrong (search returned the Prevatt URL). Next: planner-research-gaps.
- 2026-12-18 planner-research-gaps: checked every evidence row against abstracts (PubMed, Crossref, OpenAlex, ERIC); publisher pages
  (PsycNet, JAMA, SAGE, Guilford) returned 403, so no full text was read. Fixed: Field 2013 link (now ERIC EJ1026813, a randomised trial in
  JPED), Cowan link (pointed at a 2024 paper), Sonuga-Barke link (pointed at Sjowall 2013, which found no delay-aversion difference), Barkley
  page replaced by Noreika 2013. Not verified (not in abstracts): 8,461 people, Kasper d about 0.7, Field N=127, Prevatt "biggest gains",
  "14% impaired", Safren planning module. Added rows 7 and 8: no adult if-then study and no task-breakdown study found. README `## References`
  added. `grep -q '## References' README.md && make check` exit 0. Gotchas: WebFetch is redirected by a hook; context-mode-fetch also got 403s.
  Next: plan-mode-prompt (tag each prompt rule with its evidence row; rows 7 and 8 are design choices only).
- 2026-12-18 plan-mode-prompt: `coach plan` asks planner or default mode at a terminal (new src/plan_mode.rs); `--mode default|planner`
  (either order with `--group`, `--mode=x` too); `plan_mode` config key; no prompt without a terminal. Default mode unchanged. 216 unit +
  70 integration tests; make check exit 0. Terminal path checked once by hand in a Python pty (p, bad answer then Enter, Ctrl-D, d, flag);
  `script(1)` is useless for this since it injects Ctrl-D. Gotchas: help guide must stay within 80 columns, so plan args read `[--mode M]` and the
  morning summary was shortened; README config table and CHANGELOG updated. Next: plan-multiselect (inquire crate: needs a reason, ADR note, cargo deny check).
- 2026-12-18 plan-multiselect: src/select.rs (`Chooser` trait, fake in tests, `Terminal` uses inquire), `planner_command` in main.rs, ADR 0011,
  inquire 0.9.5 added (+27 crates, cargo deny ok, one duplicate-syn warning). 224 unit + 70 integration tests; make check exit 0. Menu checked by
  hand in a Python pty (tick, >3 then n and y, Esc). Gotchas: README/help/CHANGELOG say planner mode is half built; the earlier "not built yet"
  CLI test now expects "needs a terminal". Next: plan-interview (schema v7, coach drives turns, fake client); the biggest feature, consider splitting.
- 2026-12-18 plan-interview: schema v7 + `show` notes; src/interview.rs (prompt tagged by evidence row, turn schema, loop, fakes), src/interview_ui.rs
  (inquire Text/Select), `Conversation` for both backends (same hardened child, same request code), `planner_command` saves per task. ADR 0012. 244 unit +
  70 integration tests; make check exit 0. Checked by hand in a Python pty against a FAKE claude (question, save, edit, Esc). Live claude: one real run, 2026-12-18 (see
  next entry). Live API backend: NOT TESTED. No clinician or researcher has reviewed the wording (see plan-prompts-review).
  Gotchas: a flaky test (colour_never_..._pipe) fails if `list` crosses a minute boundary between two runs; `expect(dead_code)` needs cfg_attr(not(test)) when
  tests use the item; inquire Select shows "type to filter" in its help line. Next: plan-prompts-review (owner reviews wording in interview.rs; ADR 0010 is
  still Proposed; README Planner section exists, check it for claims).
- 2026-12-18 plan-interview live run: one real planner run through `claude -p` (default backend, claude-sonnet-5-5, dummy task "write a thank-you note to a
  neighbour", temp config and database, no ANTHROPIC_ variables). It worked end to end: 4 questions, a proposal, save, `show` printed the notes. Wording
  findings for the plan-prompts-review owner pass, none fixed yet: (1) step 1 was "put your phone in another room, then sit at the kitchen table", two
  actions and not the user's own first action ("find a card and a pen"), so the if-then and step 1 disagreed; (2) step 4 had a placeholder, "Dear [name]";
  (3) one question looked compound ("...or not knowing what to say?") against the one-thing-per-question rule; (4) the estimate was 20 min against the
  user's 15 (the prompt asks to lean higher, so this is as designed). Latency was not timed. The live API backend is untested.
- 2026-12-18 plan-interview wording fixes: prompt now says step 1 is the same single action as the "then" part of the if-then (preparation such as moving the phone
  goes in the obstacle plan), no placeholders or brackets, one question mark per question, and one cue rather than a time and a place together. Checked with ONE
  real run (a second sample, 5 calls, 2 to 6 s each as seen from the terminal): step 1 matched the if-then, no placeholders, phone advice moved to the obstacle plan.
  In that run the "when and where" question still stacked two things; the cue rule was added after it and has not been run live. One sample cannot show the model
  always follows the rules, and the live API backend is still untested. A first driver script of mine answered too early and produced a junk run (discarded).
- 2026-12-18 plan-prompts-review (partial, passes stays false): interview rules moved to src/planner_prompts.rs as a list; every rule ends with [row N] or [design choice]; tests
  check tags and that named rows exist in the evidence table, and ban treatment wording. README points to the file and says the wording is unreviewed. 248 unit + 70
  integration tests; make check exit 0. One more real run (5 calls, 2 to 7 s each): one question per turn with a single question mark, the estimate was asked, step 1 matched
  the if-then, no placeholders. Not done: the owner's review itself (see Open questions). Next: owner reviews the wording; then flip passes and update ADR 0010 status.
- 2026-12-18 plan-prompts-review: owner approved the wording; README and the file header now say so and that no clinician or researcher has reviewed it; ADR 0010 Accepted.
  make check exit 0. All queued features pass. Gotchas: the live API backend is untested; the "no clinician review" caveat must stay wherever the wording is described.
  Next: use planner mode on real tasks, then decide whether to name a reviewer.
- 2026-12-18 repo-setup: flipped to passing. Its acceptance command (make check, then the jq-repo-setup check-setup.py) exits 0: 12 passed, 0 failed, 1 skipped (no OpenSSF badge
  recorded). The feature description and command were not edited. Decision: the live API backend stays untested; the owner chose to leave it. Left: weekly-review.
- 2026-12-18 to 2026-12-31 going public: the local milestone commits were squash-merged to main as PRs 2 to 14 (backup of the old local history on branch
  backup/local-main-history, local only). The repo went public on 2026-12-18 after a gitleaks scan of the full history (clean) and an extended .gitignore; secret
  scanning and push protection were then enabled. README redesigned (badges, animated SVG flows from archify with sources in docs/flows/source, real CLI output,
  short privacy and research sections, guide moved to docs/GUIDE.md). Review found one real issue, fixed: the database file was created with the default umask,
  now 0600. CI: the commits job now checks only the PR title, because squash merge is the only method and Copilot Autofix commits ("Potential fix for ...") failed
  the per-commit check. Licence: Apache-2.0 (ADR 0013). Gotchas: the delegated review subagent was blocked by the auto-mode classifier, so the review was
  a limited self-review; force-push and merge calls needed the owner's explicit allow; `git add -A docs` stages the owner's untracked files, so add paths by name.
  Still open: private vulnerability reporting is off (SECURITY.md points to the owner's email); the architecture diagram predates planner mode; the live API
  backend is untested; no clinician review of the interview wording; weekly-review not started (owner declined).
