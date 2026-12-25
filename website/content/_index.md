---
title: rask
description: A task runner configured in KDL, for humans and coding agents.
---

rask is a task runner configured in [KDL](https://kdl.dev), for humans and coding agents.
Tasks live in a `rask.kdl` file; each declares its inputs and the commands it runs, so
`rask <task> --help`, an interactive picker and a JSON task list all come from the same
place.

```kdl
task fmt desc="format Rust code" {
  flag check desc="only check formatting; do not write"

  run "cargo fmt" {
    arg "--check" if=check
  }
}
```

```console
$ rask fmt --check
$ rask --dry-run fmt --check
cargo fmt --check
```

## Documentation

- [Installation](install.md): install rask from crates.io or as a prebuilt binary.
- [Getting started](getting-started.md): write a first `rask.kdl` and run it.
- [Configuration](config/index.md): every node of `rask.kdl`, a page per node.
- [Command line](cli.md): how to run tasks, global options and exit codes.
- [Recipes](recipes.md): worked examples.
- [Why KDL?](why-kdl.md): why rask is configured in KDL, compared with TOML and YAML.

Coding agents can read these pages as Markdown: [llms.txt](llms.txt) lists them, and
[llms-full.txt](llms-full.txt) has all of them in one file.
