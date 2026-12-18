# 0006. Add the claude CLI as the default plan backend

- **Status**: Accepted (environment handling superseded in part by [0009](0009-strip-every-anthropic-variable-from-the-plan-child.md))
- **Date**: 2026-12-11
- **Spec**: "Decisions" in `.claude/progress.md` (2026-12-11, owner has no API key)

## Context

ADR 0004 made `coach plan` call the Claude API with `ANTHROPIC_API_KEY`. The owner has a
Claude login and no API key, so `plan` cannot run for them. Claude Code is installed and
logged in, and `claude -p` runs one headless call under that login.

## Decision

We will add a second `Planner`, `ClaudeCliPlanner`, that runs the installed `claude` CLI.
It is the default. The API backend stays as an opt-in. `backend: claude | api` in
`config.yaml` picks one, and there is no automatic fallback between them. An invalid value
is an error only when `plan` runs. `claude_command` (default `claude`) names the binary so
tests can point at a fake script.

We will reuse the system prompt, reply schema, parsing and full validation from `plan`
unchanged, so both backends accept exactly the same reply. Only the transport differs.

We will run `claude -p --model <model> --effort <effort> --output-format json
--json-schema <schema> --tools "" --no-session-persistence --disable-slash-commands
--setting-sources "" --strict-mcp-config --system-prompt <prompt>`. The user message
(task ids and text, the same JSON as the API backend) goes on stdin, never in argv. We do
not use `--bare`: it reads only `ANTHROPIC_API_KEY` and ignores the login, so it answers
"Not logged in".

We will start the child in a fresh empty temporary folder, removed afterwards, so no
project `CLAUDE.md`, memory or hooks of the owner's repositories load. We will remove
`ANTHROPIC_API_KEY`, `ANTHROPIC_AUTH_TOKEN` and `ANTHROPIC_BASE_URL` from its environment, so
it bills the login and cannot be redirected, and keep the rest. The call has a 120 second
timeout, after which the child is killed. Stdout and stderr are capped, and an error shows
at most 200 characters of the child's output.

We will read the reply from the envelope's `structured_output`, else its `result` text. An
envelope with `is_error: true`, or a non-zero exit, is an error with a short actionable
message. This supersedes no earlier decision; ADR 0004 still describes the API backend.

## Consequences

- `plan` works for an owner with a login and no key, and no API bill arises. Each run uses
  the subscription's usage.
- The backend depends on the installed CLI's flags and envelope. A later Claude Code release
  can change them, and the integration tests use a fake `claude`, so they will not notice.
- Start-up is slower than a direct API call.
- Task text reaches Anthropic through Claude Code under the owner's login. The README says so.
- `ureq` stays for the API backend. No new crate is added.

## Alternatives considered

- **Replace the API backend**: simpler, but it drops the option for a machine with a key and
  no Claude Code.
- **Fall back automatically between backends**: it hides which account is billed and where
  text goes, so the choice stays in config.
- **`--bare`**: faster start-up, but it cannot use the login.
- **Prompt on argv**: task text would show in the process list.
