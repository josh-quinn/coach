# 0012. Send the whole transcript on every interview turn
- **Status**: Accepted
- **Date**: 2026-12-18
## Context
ADR 0010 said the claude backend would be driven by resuming one session by id. Each `claude -p`
call in coach runs in a fresh empty temporary folder that is deleted afterwards, with every
`ANTHROPIC_*` variable removed (ADR 0009) and `--no-session-persistence` on. Claude Code keeps
sessions per working folder, so resuming would need a kept folder and a session id read from the
reply, none of which coach does today. The API backend has no sessions at all.
## Decision
coach owns the conversation. Every turn sends the task id and text, the questions and answers so
far, and how many questions are left, as one JSON message. Both backends use the same code path
and the same fake in tests. The claude backend reuses the same child, folder and environment rules
as `plan`; only the JSON schema, the system prompt and the input change. At most 5 questions are
asked per task; the model is told how many are left, and a question after the last one is an error.
This supersedes the "resumed by session id" wording of ADR 0010, point 3. Nothing else in 0010 changes.
## Consequences
Each turn resends the transcript, which is a few hundred words per task. The user's answers leave
the machine along with the task text, so the help text, the README and the privacy notes say so.
No session is stored by Claude Code (`--no-session-persistence`). Each turn takes a few seconds, so
coach prints a waiting line before every call.
## Alternatives considered
- **`--resume <session id>`**: less to send, but needs a kept folder per run and session
  persistence, and the API backend would still need the history path.
- **Interactive `claude` with a skill**: already rejected in ADR 0010.
