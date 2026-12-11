# 0002. Set up the repository for a private Rust CLI

- **Status**: Accepted
- **Date**: 2026-12-11

## Context

coach starts as a Rust command-line tool, with an app to follow. The repository is private,
owned by Josh Quinn, maintained by one person, and hosted on GitHub Pro. No licence has been
chosen yet. On a private repository without GitHub Advanced Security, CodeQL, secret
scanning push protection, dependency review and artifact attestations are not available.

## Decision

We will target the OpenSSF OSPS Baseline level 1 and 2 controls that apply to a private
repository, using only free tools that send nothing about the code to third parties:

- Local gates: a Conventional Commits `commit-msg` hook and a gitleaks `pre-push` hook
  (`make hooks`); `make check` runs everything CI runs.
- CI on every pull request: `cargo fmt`, `cargo clippy -D warnings`, `cargo test --locked`,
  `cargo deny check` (RustSec advisories, licences, bans, sources), gitleaks over the full
  history, Conventional Commits, actionlint + shellcheck + zizmor, and Opengrep SAST.
  These replace CodeQL, push protection and dependency review.
- Supply chain: every action pinned by commit SHA, `GITHUB_TOKEN` read-only by default,
  `Cargo.lock` committed, Dependabot for `cargo` and `github-actions`.
- Releases: a `v*` tag builds macOS arm64 and Linux x86_64 binaries and publishes them with
  `SHA256SUMS` to a private GitHub Release.
- `main` is protected by a ruleset: pull requests and green checks required, no force
  pushes or deletion; zero required approvals because there is one maintainer.

## Consequences

- Releases are not signed with Sigstore and carry no SLSA provenance, because both write to
  the public Rekor transparency log. Checksums are the integrity check. Revisit when the
  repository goes public.
- No second-person review (OSPS-QA-07.01) while the project has one maintainer.
- No OpenSSF Best Practices badge while the repository is private; run `jq-openssf-passing`
  when it goes public, and add a licence and a code of conduct then.
- cargo-deny downloads the RustSec advisory database; nothing about the repository leaves CI.

## Alternatives considered

- **OSV-Scanner**: sends every dependency name and version to api.osv.dev; cargo-deny
  covers the same advisories locally.
- **cargo-dist**: more than this project needs before its first release; a plain
  `cargo build` matrix is simpler to read and pin.
