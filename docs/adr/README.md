# Architecture decision records

One file per decision, `NNNN-short-title-in-the-imperative.md`, from [template.md](template.md).
Accepted ADRs are never rewritten: a new ADR supersedes them, and the old one's status
becomes "Superseded by NNNN".

| ADR | Decision | Status |
|---|---|---|
| [0001](0001-record-architecture-decisions.md) | Record architecture decisions | Accepted |
| [0002](0002-set-up-the-repository-for-a-private-rust-cli.md) | Set up the repository for a private Rust CLI | Accepted |
| [0003](0003-store-tasks-in-sqlite-and-keep-config-flat.md) | Store tasks in SQLite and keep config flat | Accepted |
| [0004](0004-call-the-claude-api-from-the-binary-with-ureq.md) | Call the Claude API from the binary with ureq | Accepted |
| [0005](0005-pick-the-daily-focus-with-a-fixed-rule.md) | Pick the daily focus with a fixed rule | Accepted |
| [0006](0006-add-the-claude-cli-as-the-default-plan-backend.md) | Add the claude CLI as the default plan backend | Accepted (env part superseded by 0009) |
| [0007](0007-group-tasks-by-slash-path.md) | Group tasks by a slash-separated path | Accepted |
| [0008](0008-use-rustyline-for-interactive-add.md) | Use rustyline for line editing in `coach add -i` | Accepted |
| [0009](0009-strip-every-anthropic-variable-from-the-plan-child.md) | Strip every ANTHROPIC_ variable from the plan child | Accepted |
| [0010](0010-add-a-planner-mode-to-plan.md) | Add a planner mode to `coach plan` | Accepted (resume clause superseded by 0012) |
| [0011](0011-use-inquire-for-the-planner-multi-select.md) | Use inquire for the planner multi-select | Accepted |
| [0012](0012-send-the-whole-transcript-on-every-interview-turn.md) | Send the whole transcript on every interview turn | Accepted |
| [0013](0013-license-coach-under-apache-2-0.md) | Licence coach under Apache-2.0 | Accepted |
