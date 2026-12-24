---
title: Installation
description: Install rask from crates.io or as a prebuilt binary.
weight: 5
---

The crate is named `rask-cli`, and the binary it installs is `rask`.

## From crates.io

```console
$ cargo install rask-cli
```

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
