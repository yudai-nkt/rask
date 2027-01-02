---
title: Installation
description: Install rask from a package registry or as a prebuilt binary.
weight: 5
---

rask is published via the following registries. Every package installs the `rask` binary.

| Registry | Name | URL |
| --- | --- | --- |
| crates.io | `rask-cli` | https://crates.io/crates/rask-cli |
| PyPI | `rask-cli` | https://pypi.org/project/rask-cli |
| npm | `@yudai-nkt/rask-cli` | https://www.npmjs.com/package/@yudai-nkt/rask-cli |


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
