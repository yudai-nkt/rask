# Releasing rask

Releases are cut by pushing a `vX.Y.Z` tag. `.github/workflows/release.yaml` then checks
the tag against `Cargo.toml`, builds archives for four targets, creates the GitHub Release
(archives, `rask-vX.Y.Z-checksums.txt`, build provenance, generated notes), and publishes
`rask-cli` to crates.io, PyPI and npm via trusted publishing. Every package takes its
version from `Cargo.toml`.

The build steps are rask tasks, so they can be run locally:

```console
$ rask check-version v0.1.0
$ rask dist aarch64-apple-darwin   # writes dist/rask-v0.1.0-aarch64-apple-darwin.tar.gz
$ rask pack pypi aarch64-apple-darwin   # writes the wheel to dist/
$ rask pack npm   # stages the npm packages under dist/npm from the archives in dist/
```

The documentation site (`website/`) is deployed to GitHub Pages from `main` by
`.github/workflows/docs.yaml`, not by releases. Before the first deploy, set
Settings → Pages → Source to "GitHub Actions" once.

## First release on crates.io (v0.1.0, done)

crates.io Trusted Publishing can only be configured for a crate that already exists, so the
first version is published by hand. The tag goes first, so the crate is published from the
exact commit the workflow has already built and released.

1. Push the tag on the release commit of `main`: `git tag v0.1.0 && git push origin v0.1.0`.
2. Check the workflow run: `check` and all four builds pass, and the GitHub Release has
   four archives and the checksums file. If `check` or a build fails, nothing has been
   published yet; fix it and re-tag (see below).
3. The `crates.io` job fails. This is expected: the crate does not exist yet, so Trusted
   Publishing cannot authenticate.
4. Create a crates.io API token with the `publish-new` scope, then publish from the tag:
   `git checkout v0.1.0 && CARGO_REGISTRY_TOKEN=... cargo publish --locked`.
   This claims the `rask-cli` name.
5. On crates.io, open the `rask-cli` crate settings and add a trusted publisher:
   GitHub, owner `yudai-nkt`, repository `rask`, workflow `release.yaml` (no environment).
6. Re-run the `crates.io` job. It logs `rask-cli 0.1.0 already on crates.io; skipping` and
   the workflow succeeds.
7. Revoke the API token from step 4.

## First release on PyPI (v0.3.0) and npm (v0.3.1), once

Neither registry has the packages yet, so trusted publishing is set up before the tag. On npm
the packages are scoped: npm refuses `rask-cli` as too similar to an existing package.

1. On GitHub, create the environments `pypi` and `npm` (Settings → Environments). The
   `pypi` and `npm` jobs run in them, and the trusted publishers below name them.
2. On PyPI, add a pending publisher (Account → Publishing): project `rask-cli`, owner
   `yudai-nkt`, repository `rask`, workflow `release.yaml`, environment `pypi`. PyPI creates
   the project on the first upload.
3. On npm, trusted publishing can only be configured for a package that exists. Create
   each of the five packages (`@yudai-nkt/rask-cli`, `@yudai-nkt/rask-cli-linux-x64`,
   `@yudai-nkt/rask-cli-linux-arm64`, `@yudai-nkt/rask-cli-darwin-arm64`,
   `@yudai-nkt/rask-cli-darwin-x64`) with staged publishing (npm 11.15.0 or
   later): from a directory holding only `{"name": "<package>", "version": "0.0.0"}` as
   `package.json`, run `npm stage publish --access public`. npm then publishes a public placeholder version
   `0.0.0-stage`, which creates the package; the staged `0.0.0` stays hidden until approved.
   Reject it (`npm stage reject <stage-id>`) instead of approving it.
4. On npmjs.com, add a trusted publisher to each package (Settings → Trusted publishing →
   GitHub Actions): owner `yudai-nkt`, repository `rask`, workflow `release.yaml`,
   environment `npm`, with `npm publish` allowed. A new configuration expires unless it
   publishes successfully within 2 days, so do this right before the tag.
5. Release as below. Check that the `PyPI` or `npm` job passes and that the new version is
   on the registry.

## Every later release

1. Update the site (`website/content/`) for the release on `main`: the site documents the
   latest release, so its changes land right before the tag.
2. Bump `version` in `Cargo.toml` and run `cargo check` to update `Cargo.lock`.
3. Commit as `chore: release vX.Y.Z` and get it onto `main`.
4. Run `rask check-version vX.Y.Z` on that commit.
5. Push the tag: `git tag vX.Y.Z && git push origin vX.Y.Z`.
6. Check the GitHub Release assets and the new version on crates.io, PyPI and npm.

If `check` or a build fails, nothing has been released yet: fix it on `main`, delete the tag
(`git push origin :refs/tags/vX.Y.Z && git tag -d vX.Y.Z`), and tag again.
If only a publishing job (`crates.io`, `PyPI` or `npm`) fails, the GitHub Release already
exists: fix the cause (e.g. the trusted publisher settings) and re-run the workflow. Re-runs
are safe: an immutable published release is left as it is, and a version or file already on
a registry is skipped.
