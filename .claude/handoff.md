# Handoff (2026-12-18, main at bda3b6f, tree clean, `make check` exit 0)

Read `.claude/progress.md` (Decisions, Log) and `.claude/features.json` first; this file is the summary.
Tests: 204 unit + 66 integration. Installed binary is current (`make install` after any code change).

## Done this session
| What | Commit | Notes |
|---|---|---|
| `coach add -i` / `--interactive` | 4e4feda | One task per line; blank line or Ctrl-D ends. Prompts only on a terminal. `src/interactive.rs` |
| Groups (schema v6, `tasks.grp`) | 04c2354 | `add --group/-g`, `@path text` in `add -i`, `move <id> <group\|none>`, `groups [--names]`, `--group` on list/plan/today (sub-groups included). ADR 0007 |
| Tab completion in `add -i` | a89af38 | `rustyline` 19, default features off; terminal path only, piped input unchanged. ADR 0008; `deny.toml` allows BSL-1.0 |
| Shell completion | 51ae9d5 | `coach completions bash\|zsh\|fish`; offers group names after `--group`, `-g`, `move <id>` |
| `list` columns | d62608f | `id  Fri 18 Dec 12:02  group  text`, ordered by group then oldest, ungrouped last (`-`). `src/when.rs`, uses `utc_offset_minutes` (default UTC) |
| `plan` env fix + doc audit | bda3b6f | Child of `claude` backend loses every `ANTHROPIC_*` var (ADR 0009 supersedes part of 0006). README, help, CHANGELOG, ADR 0003 note updated |

## Outstanding
1. **`weekly-review`** (`coach review`): not built; summary by skip reason and check-in scores against the six executive-function areas, one question "what helped?". Planned after about a week of real use.
2. **Flip `repo-setup` to `passes: true`**: its acceptance command (`make check && check-setup.py .`) exits 0 now. Not flipped, awaiting owner's yes.
3. **Run `coach plan` on real tasks**: never tested against the live API; the `claude` CLI backend had one smoke run with dummy tasks.
4. **Linux release build** unseen: `ureq` rustls pulls `aws-lc-sys` (C build); the release workflow targets `x86_64-unknown-linux-gnu`.
5. **Set `utc_offset_minutes`** in `~/.config/jq-tools/coach/config.yaml` (Ireland: 0 winter, 60 summer), or `list` times are UTC.
6. `progress.md` "Open questions" is stale: rustyline is resolved; README one-liner and `Cargo.toml` description still say "early development"; licence is the owner's call (do not add one).
7. **Owner questions open**: `focus-picker` description says Claude words suggestions but a fixed table does (description can't be edited to pass; decide whether to build it or record the deviation as a new feature).
8. Smaller known gaps: `plan` 60 s timeout vs 16000 max tokens may be tight for 25 tasks; no server-side `fallbacks`; no per-day dedupe for `morning`; dim-blue meta colour may be faint on dark themes (`src/style.rs`); burnout rule fires after 3 low-energy days even with 0 skips and 0 completions; the rustyline terminal path is not covered by CI (only the pure `complete_group`).

## Gotchas
- A bare `@path` line in `add -i` prints an error and saves nothing. `--group` must come before task text (later words are the task). A typo creates a new group (`coach groups` shows it). Group paths are lower-cased.
- `list` no longer goes through `execute`; it uses `list_output`. Integration tests normalise rows with a `rows()` helper (drops the time).
- New crates need a reason and `cargo deny check`; actions pinned by SHA; conventional commits; ADR for hard-to-reverse decisions (see AGENTS.md). Do not add a LICENSE or publish.
- Next session per CLAUDE.md: first feature with `passes: false` is `repo-setup` (flip after confirming), then `weekly-review`.
