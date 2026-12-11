# Releasing

Releases are cut from `main` by pushing a SemVer tag. The `release` workflow builds the
binaries, writes `SHA256SUMS`, and publishes a GitHub Release.

1. Update `version` in `Cargo.toml` and move the `Unreleased` entries in `CHANGELOG.md`
   under the new version. Merge that through a PR.
2. Tag the merged commit and push the tag (the owner does this):

   ```sh
   git switch main && git pull
   git tag -a v0.1.0 -m "v0.1.0"
   git push origin v0.1.0
   ```

Never move or reuse a published tag. If a release is broken, delete the GitHub Release
(keep the tag) and ship the next patch version.

## Verifying a download

```sh
gh release download v0.1.0 --repo josh-quinn/coach
shasum -a 256 -c SHA256SUMS --ignore-missing
```

Releases are not signed with Sigstore, because that writes to its public transparency log
and this repository is private (see [ADR 0002](docs/adr/0002-set-up-the-repository-for-a-private-rust-cli.md)).
