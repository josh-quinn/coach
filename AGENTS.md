# coach: instructions for AI coding agents

coach is a Rust command-line tool (an app will follow). The rules for every change:

1. **Small, green, Conventional Commits.** One purpose per commit, `type(scope): subject`,
   tests in the same commit, `make check` passes at every commit.
2. **Test first**, including a regression test for every bug and security fix.
3. **ADRs** in `docs/adr/` for hard-to-reverse decisions, in the same commit; keep the
   index current; supersede, never rewrite.
4. **No secrets in history.** Run `make hooks` once per clone; never use `--no-verify`.
5. **Dependencies**: prefer the standard library; a new crate needs a reason in the PR and
   must pass `cargo deny check`. Every GitHub Action is pinned by commit SHA.
6. **Licence**: Apache-2.0 (ADR 0013). Do not publish the crate or change the licence; the owner decides.
7. Ask the owner before outward-facing actions (releases, tags, repository settings).

Commands: `make build`, `make test`, `make lint`, `make check` (everything CI runs), `make hooks`.
Setup record: `.github/repo-setup.yaml`. Project state: `.claude/progress.md`.
