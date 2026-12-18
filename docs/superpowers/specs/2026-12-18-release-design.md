# rask release process — design (short)

Date: 2026-12-18
Status: approved

## Intent

Claim the crates.io name and make rask easy to install in other repositories, without
adding release tooling (no cargo-dist): the workflow is hand-written and its build steps
are rask tasks, so releases dogfood rask.

## Decided by the author

- First release channels: **GitHub Releases** (binaries, the source for aqua) and
  **crates.io**. Homebrew comes with the second release (likely a separate
  `homebrew-tap` repository updated with a GitHub App token). npm / PyPI come with a later
  feature. The author decides when to submit rask to aqua-registry and does it.
- crates.io package name **`rask-cli`**; binary stays `rask`.
- License **`MIT OR Apache-2.0`** (`LICENSE-MIT`, `LICENSE-APACHE`).
- Targets include **Intel macOS** (dropped when Apple/Homebrew drop Intel).
- Approach **A**: push a `vX.Y.Z` tag → one workflow builds, releases, publishes.
  Version bump is a manual `Cargo.toml` edit. A release-PR tool (e.g. release-plz) may be
  added later.

## Approaches considered

- **A. Tag-triggered hand-written workflow** (chosen): no extra tools; irreversible
  crates.io publish runs last. Cost: manual version bump; notes are GitHub's generated ones.
- B. Release-PR automation (release-plz): changelog/version from Conventional Commits; adds
  a tool dependency. Possible later addition.
- C. Release created by hand triggers the workflow: hand-written notes, but a release can
  be public before (or without) its binaries.

## Design

- **Package metadata** (`Cargo.toml`): `name = "rask-cli"`, `[[bin]] name = "rask"`,
  `license`, `repository`, `readme`, `keywords`, `categories`, `description`. Library docs
  state the library is internal and not a stable API.
- **Targets / runners**:
  - `x86_64-unknown-linux-musl` on `ubuntu-latest`
  - `aarch64-unknown-linux-musl` on `ubuntu-24.04-arm`
  - `aarch64-apple-darwin` and `x86_64-apple-darwin` on `macos-latest` (Intel is
    cross-compiled; smoke-tested under Rosetta)
- **Artifacts**: `rask-vX.Y.Z-<target>.tar.gz` containing `rask`, `README.md`,
  `LICENSE-MIT`, `LICENSE-APACHE`; one `rask-vX.Y.Z-checksums.txt` (sha256sum format);
  build provenance via `actions/attest-build-provenance`.
- **rask tasks** (in `rask.kdl`) used by the workflow and locally:
  - `dist <target>`: build release binary for the target and write the archive to `dist/`.
  - Smoke test: run the built binary with `--version`.
- **Workflow** `.github/workflows/release.yaml`, on tag push `v*`:
  1. `pinact` gate (every job `needs: pinact`, as the ast-grep rule requires).
  2. `check`: tag equals `v` + `Cargo.toml` version, else fail.
  3. `build` (matrix of the 4 targets): `rask dist <target>`, smoke test, upload artifact.
  4. `release`: gather archives, write checksums, attest, create the GitHub Release with
     generated notes and all assets at once (no partially populated release).
  5. `publish`: crates.io via Trusted Publishing (`rust-lang/crates-io-auth-action`,
     `id-token: write`); skipped when that version already exists on crates.io.
  Permissions are least-privilege per job; all actions SHA-pinned.
- **First release (manual steps, by the author)**: crates.io trusted publishing needs the
  crate to exist. The `v0.1.0` tag is pushed first (builds and the GitHub Release must
  succeed; the `publish` job fails as expected), then `v0.1.0` is published by hand from
  the tag with a `publish-new` token, the trusted publisher is configured, and `publish` is
  re-run (it skips the existing version). Tag-first was decided by the author so the crate
  and the release always come from the same commit.

## Non-goals

Homebrew, npm, PyPI, Windows binaries, CHANGELOG generation, aqua-registry submission
(author's), signing beyond build provenance.

## Designer's calls (correctable)

Target list and runners above; archive and checksum file names; `dist/` output directory;
GitHub-generated release notes; publish-skip when the version exists; smoke test is
`rask --version` only.

## Left to the builder

Exact musl toolchain setup on the Linux runners; how the `dist` task derives the version
for archive names.
