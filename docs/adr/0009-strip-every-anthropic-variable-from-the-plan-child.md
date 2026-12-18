# 0009. Strip every ANTHROPIC_ variable from the plan child
- **Status**: Accepted
- **Date**: 2026-12-18
## Context
[ADR 0006](0006-add-the-claude-cli-as-the-default-plan-backend.md) removed only
`ANTHROPIC_API_KEY`, `ANTHROPIC_AUTH_TOKEN` and `ANTHROPIC_BASE_URL` from the `claude` child's
environment and kept the rest. Other `ANTHROPIC_*` variables, such as `ANTHROPIC_CUSTOM_HEADERS`
(which can carry credentials) or model overrides, therefore reached the child. The integration test
that checks the environment also failed whenever any of them was set in the owner's shell.
## Decision
We will remove every environment variable whose name starts with `ANTHROPIC_` from the child,
the three above always and any others found in coach's own environment. This supersedes the
"keep the rest" part of ADR 0006 for `ANTHROPIC_*` names; everything else is still inherited.
## Consequences
`plan` runs on the owner's Claude login alone, whatever the shell exports. A user who relies on
an `ANTHROPIC_*` override for the child (for example a proxy header) must use `backend: api`.
The environment test no longer depends on the shell it runs in.
## Alternatives considered
- **Keep ADR 0006 and loosen the test**: leaves credential-bearing headers flowing to the child.
