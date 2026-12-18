# Releasing rask

Releases are cut by pushing a `vX.Y.Z` tag. `.github/workflows/release.yaml` then checks
the tag against `Cargo.toml`, builds archives for four targets, creates the GitHub Release
(archives, `rask-vX.Y.Z-checksums.txt`, build provenance, generated notes), and publishes
`rask-cli` to crates.io via Trusted Publishing.

The build steps are rask tasks, so they can be run locally:

```console
$ rask check-version v0.1.0
$ rask dist aarch64-apple-darwin   # writes dist/rask-v0.1.0-aarch64-apple-darwin.tar.gz
```

## First release (v0.1.0, once)

crates.io Trusted Publishing can only be configured for a crate that already exists, so the
first version is published by hand.

1. Create a crates.io API token with the `publish-new` scope.
2. On a clean `main` at the release commit, run `cargo publish --locked` with that token
   (`CARGO_REGISTRY_TOKEN=... cargo publish --locked`). This claims the `rask-cli` name.
3. On crates.io, open the `rask-cli` crate settings and add a trusted publisher:
   GitHub, owner `yudai-nkt`, repository `rask`, workflow `release.yaml` (no environment).
4. Push the tag: `git tag v0.1.0 && git push origin v0.1.0`.
5. Check the workflow run: all four builds pass, the GitHub Release has four archives and
   the checksums file, and the `crates.io` job logs
   `rask-cli 0.1.0 already on crates.io; skipping`.
6. Revoke the API token from step 1.

## Every later release

1. Bump `version` in `Cargo.toml` and run `cargo check` to update `Cargo.lock`.
2. Commit as `chore: release vX.Y.Z` and get it onto `main`.
3. Run `rask check-version vX.Y.Z` on that commit.
4. Push the tag: `git tag vX.Y.Z && git push origin vX.Y.Z`.
5. Check the GitHub Release assets and the new version on crates.io.

If `check` or a build fails, nothing has been released yet: fix it on `main`, delete the tag
(`git push origin :refs/tags/vX.Y.Z && git tag -d vX.Y.Z`), and tag again.
If only the `crates.io` job fails, the GitHub Release already exists: fix the cause
(e.g. the trusted publisher settings) and re-run the workflow. Re-runs are safe: an
existing release gets its assets re-uploaded, and an existing crate version is skipped.
