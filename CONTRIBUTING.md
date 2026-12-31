# Contributing

Security problems: report them privately as described in [SECURITY.md](SECURITY.md).

## Ground rules

- **Test first.** Add a failing test, then the code. Every bug fix gets a regression test.
- **Small, single-purpose commits** written as [Conventional Commits](https://www.conventionalcommits.org/)
  (`feat(cli): ...`, `fix(config): ...`). The `commit-msg` hook checks every commit you make; CI checks the pull request title, which becomes the one squash commit on `main`.
- **Licence**: contributions are licensed under [Apache-2.0](LICENSE), as section 5 of that licence says.
- **Decisions** that are hard to reverse get an ADR in [`docs/adr/`](docs/adr) in the same PR.
- **Dependencies**: justify new crates in the PR; prefer the standard library and
  well-maintained, widely used crates. `Cargo.lock` is committed, `cargo deny` checks
  advisories, licences and sources, and Dependabot keeps crates and actions current.

## Getting started

```sh
brew install mise gitleaks shellcheck uv
mise use rust@stable actionlint@1.7.12   # rust-toolchain.toml pins the Rust channel
cargo install cargo-deny --locked
make hooks    # once per clone: commit messages checked, pushes scanned for secrets
make check    # everything CI runs
```

## Pull requests

Open a PR against `main`. It needs every required check to pass before it can merge.

If the pre-push scan blocks you, remove the secret from **history** (amend or rebase) and
rotate the credential. Record genuine false positives by fingerprint in `.gitleaksignore`.
