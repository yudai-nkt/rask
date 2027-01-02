---
title: rask
description: A task runner configured in KDL, for humans and coding agents.
---

rask is a task runner configured in [KDL](https://kdl.dev), for humans and coding agents.
Tasks live in a `rask.kdl` file; each declares its inputs and the commands it runs, so
`rask <task> --help`, an interactive picker and the structured output for agents all come
from the same place.

```kdl
task fmt desc="format Rust code" {
  flag check desc="only check formatting; do not write"

  run "cargo fmt" {
    arg --check if=check
  }
}
```

```console
$ rask fmt --check
$ rask --dry-run fmt --check
cargo fmt --check
```

## Documentation

Guide:

- [Installation](install.md): install rask from a package registry or as a prebuilt binary.
- [Getting started](getting-started.md): grow the `rask.kdl` of a small project, step by step.
- [Recipes](recipes.md): tasks for common jobs, by what you want to do.
- [Coding agents](agents.md): how an agent finds and runs your tasks.

Reference:

- [Configuration](config.md): every node of `rask.kdl`.
- [Command line](cli.md): every `rask` command, its options and exit statuses.
- [Structured output](structured-output.md): the task list rask prints for programs.

And [Why KDL?](why-kdl.md): why rask is configured in KDL, compared with TOML and YAML.

Coding agents can read these pages as Markdown: [llms.txt](llms.txt) lists them, and
[llms-full.txt](llms-full.txt) has all of them in one file.
