# coach

coach is a command-line tool, in early development. An app will follow.

## Install

There are no releases yet. Build from source with a Rust toolchain (the version is pinned in
`rust-toolchain.toml`):

```sh
cargo install --path .
coach --version
```

Each tagged release is a private GitHub Release with macOS (arm64) and Linux (x86_64)
binaries and a `SHA256SUMS` file. [RELEASING.md](RELEASING.md) shows how to check a download.

## Use

```sh
coach --help
coach --version
```

## Develop

```sh
make hooks   # once per clone: checks commit messages, scans pushes for secrets
make check   # everything CI runs
```

See [CONTRIBUTING.md](CONTRIBUTING.md). Decisions are recorded in [docs/adr](docs/adr).
Report security problems as described in [SECURITY.md](SECURITY.md).
