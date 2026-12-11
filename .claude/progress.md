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

## Open questions

- What does coach do? (README one-liner and Cargo.toml description.)
- Which licence, if any? (No LICENSE until the owner names one.)

## Log

- 2026-12-11 repo-setup: skeleton CLI (`--version`, `--help`), governance docs, ADRs, hooks,
  Makefile, CI (ci, security, sast, release), Dependabot, cargo-deny policy.
  Next: first feature once the owner describes coach.
