---
title: Installation
description: Install rask from a package registry or as a prebuilt binary.
weight: 5
---

rask is published under the following names. Every package installs the `rask` binary.

| Registry | Package |
| --- | --- |
| [crates.io](https://crates.io/crates/rask-cli) | `rask-cli` |
| [PyPI](https://pypi.org/project/rask-cli/) | `rask-cli` |
| [npm](https://www.npmjs.com/package/@yudai-nkt/rask-cli) | `@yudai-nkt/rask-cli` |

## Prebuilt binaries

Prebuilt binaries for Linux (x86_64, aarch64) and macOS (Apple Silicon, Intel) are on
[GitHub Releases](https://github.com/yudai-nkt/rask/releases).
[cargo-binstall](https://github.com/cargo-bins/cargo-binstall) downloads the one for your
platform:

```console
$ cargo binstall rask-cli
```

## With mise

[mise](https://mise.jdx.dev) installs the prebuilt binary from GitHub Releases:

```console
$ mise use -g github:yudai-nkt/rask
```

## Check the installation

```console
$ rask --version
```
