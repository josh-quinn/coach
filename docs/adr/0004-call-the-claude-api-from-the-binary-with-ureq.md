# 0004. Call the Claude API from the binary with ureq

- **Status**: Accepted
- **Date**: 2026-12-11
- **Spec**: "How the AI runs" and "Design inputs" in `.claude/progress.md`

## Context

`coach plan` needs a model to turn tasks into a priority, a slot, an estimate and small
steps. Capture, list, done and skip must keep working offline, so the call belongs to
`plan` alone. Task text is personal, so what leaves the machine must be small and known.
The standard library has no TLS client, and a hand-written one is a worse risk than a
reviewed crate.

## Decision

We will call the Claude Messages API from the binary, in one batched request per `plan`
run, through the `ureq` crate with its `rustls` feature. `serde_json` builds and reads the
JSON. There is no async runtime. The call has a 60 second total timeout and follows no
redirects.

We will read the key from `ANTHROPIC_API_KEY` only. It is never written to config or the
database, and never printed or put in an error. A missing key stops `plan` before any
network call.

We will keep `model` (default `claude-sonnet-5-5`), `effort` (default `medium`) and
`api_url` (default `https://api.anthropic.com`) in `config.yaml`, so they change without a
release. coach refuses a non-https `api_url` unless the host is `127.0.0.1` or `localhost`,
which is how tests point it at a local stub.

We will send the model only the system prompt, a JSON schema, and each task's id and text,
at most 25 tasks per run. We will not send names, emails, paths or config values. Effort
goes in `output_config.effort` and the reply shape in `output_config.format`. The reply is
validated in full before anything is stored, and a bad reply changes nothing.

This supersedes no earlier decision.

## Consequences

- New crates enter the supply chain: `ureq`, `rustls` with its `aws-lc-rs` crypto provider
  (a C build), `webpki-roots` and `serde_json`. `cargo deny check` passes. `webpki-roots` is
  licensed CDLA-Permissive-2.0, which `deny.toml` now allows. A clean build takes longer.
- Task text reaches Anthropic whenever `plan` runs, and the README says so.
- The request shape follows the API version `2026-10-21`. A later version needs a checked
  change here.
- A reply the model gets wrong is rejected whole, so the owner may need to run `plan` again.

## Alternatives considered

- **A Claude Code skill instead of the binary**: free on a subscription, but it cannot run
  unattended or store structured results.
- **The `curl` binary**: no new crate, but it needs `curl` on every machine and puts the key
  on a command line or in a file.
- **`native-tls` or `reqwest`**: `native-tls` needs system libraries per platform, and
  `reqwest` brings an async runtime coach does not need.
- **Forced tool use for structured output**: Sonnet 5.5 rejects it. `output_config.format`
  gives a valid JSON reply without it.
