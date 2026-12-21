---
title: Getting started
description: Write a first rask.kdl, run a task, and see what it would run.
weight: 10
---

## Install

```console
$ cargo install rask-cli
```

The binary is named `rask`. Prebuilt binaries are on
[GitHub Releases](https://github.com/yudai-nkt/rask/releases).

## A first task

Create `rask.kdl` at the root of your project:

```kdl
task test desc="run tests" {
  flag release desc="test in release mode"
  arg filter string default=#null desc="only run tests whose name contains this"

  run "cargo test" {
    opt "--release" if=release
    pos (var)filter
  }
}
```

The task `test` has two inputs:

- `flag release` becomes `--release` on the command line;
- `arg filter` is an optional positional value (`default=#null` means it may be left out).

Under `run`, `opt` and `pos` append to the command in written order. `opt "--release"`
is added only when the flag is set (`if=release`), and `pos (var)filter` passes the
filter, or nothing when it is left out.

## Run it

```console
$ rask test
$ rask test --release parse
```

rask finds `rask.kdl` in the current directory or the nearest parent, and runs the
commands with `sh -e -c` from the directory that holds `rask.kdl`.

To see what a task would run without running it, put `--dry-run` before the task name:

```console
$ rask --dry-run test --release parse
cargo test --release parse
```

Each task has its own help, built from the inputs and their `desc`:

```console
$ rask test --help
run tests

Usage: rask test [OPTIONS] [filter]

Arguments:
  [filter]  only run tests whose name contains this

Options:
      --release  test in release mode
  -h, --help     Print help
```

## Run without a task name

`rask` alone, in a terminal, lets you pick a task and asks for its inputs. Elsewhere (in
a script or an agent's shell) it prints the task list as JSON on stderr and exits with
status 2, so a caller can learn what tasks exist and how to invoke them. See
[the command line](cli.md) for the format.

## Next

- [Configuration](config/index.md) covers every node: options with types and choices,
  environment variables, tasks that call other tasks, groups, and git hooks.
- [Recipes](recipes.md) shows complete examples.
