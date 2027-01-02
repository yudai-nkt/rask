---
title: Getting started
description: Build up the rask.kdl of a small Rust project — tasks, inputs, environment, calls, groups and a git hook — and check it.
weight: 10
---

[Install rask](install.md) first. This page follows one small Rust project and grows its
`rask.kdl` a step at a time. Each section ends with the reference entries it uses.

## A first task

Create `rask.kdl` at the root of the project:

```kdl
task test desc="run tests" {
  run "cargo test"
}
```

Run it:

```console
$ rask test
```

rask finds `rask.kdl` in the current directory or the nearest parent, and runs the
command with `sh -e -c` from the directory that holds `rask.kdl`. A task can have several
`run` steps; they run in order and stop at the first failure.

Reference: [task](config.md#task), [run](config.md#run).

## Inputs

Inputs are the task's command-line interface. Give `test` a flag for release mode and an
optional filter:

```kdl
task test desc="run tests" {
  flag release desc="test in release mode"
  pos filter string default=#null desc="only run tests whose name contains this"

  run "cargo test" {
    arg --release if=release
    arg (var)filter
  }
}
```

```console
$ rask test --release parse
```

- `flag release` becomes `--release`. It is never a value: `arg --release if=release`
  adds the word only when the flag is set. For a behaviour that is on by default, name the
  flag for turning it off, such as `flag no-cache`.
- `pos filter` is a positional value. `default=#null` makes it optional with no value,
  and an `arg` that refers to it with `(var)` is dropped when it is left out. The same
  works for an `opt`: `opt config string default=#null` with `arg --config (var)config`
  passes `--config <path>` only when it is given.
- Each `arg` appends to the command in written order.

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

Inputs come first in a task by convention, then `env`, then the steps.

Reference: [flag](config.md#flag), [opt](config.md#opt), [pos](config.md#pos),
[arg](config.md#arg), [left-out values](config.md#left-out-values).

## Environment

Add an `opt` for the log level, limited to a few values, and pass it to the tests as
`RUST_LOG`:

```kdl
task test desc="run tests" {
  flag release desc="test in release mode"
  opt log string default="warn" desc="log level while testing" {
    choices error warn info debug
  }
  pos filter string default=#null desc="only run tests whose name contains this"

  env RUST_LOG (var)log

  run "cargo test" {
    arg --release if=release
    arg (var)filter
  }
}
```

`rask test --log debug` runs the tests with `RUST_LOG=debug`. A value can also come from
a command, run only when the variable is not already set:

```kdl
env GITHUB_TOKEN default=(cmd)"gh auth token"
```

Reference: [env](config.md#env), [choices](config.md#choices), [values](config.md#values).

## Calling tasks

A task can run other tasks as steps. Add a `check` task that runs the tests in release
mode:

```kdl
task check desc="run every check" {
  call test release=#true
}
```

`call test release=#true` is the same as `rask test --release`. Inputs are given as
properties for flags and opts, and as arguments for `pos` values. The called task gets
the caller's environment variables; what it sets with `env` stays inside it.

Reference: [call](config.md#call).

## Groups

Formatters fit under one word. A `group` collects them, run as `rask fmt rust` and
`rask fmt toml`:

```kdl
group fmt desc="format code" {
  task rust desc="format Rust code" {
    flag check desc="only check formatting; do not write"

    run "cargo fmt" {
      arg --check if=check
    }
  }

  task toml desc="format TOML files with taplo" {
    flag check desc="only check formatting; do not write"

    run "taplo fmt" {
      arg --check if=check
    }
  }
}
```

```console
$ rask fmt --help
format code

Usage: rask fmt <TASK> [ARGS]...

Tasks:
  rust  format Rust code
  toml  format TOML files with taplo
```

A call names a task in a group with a `.`, so `check` can run the formatters too:

```kdl
task check desc="run every check" {
  call fmt.rust check=#true
  call fmt.toml check=#true
  call test release=#true
}
```

Reference: [group](config.md#group), [call](config.md#call).

## Hooks

A `hook` runs tasks from a git hook. Check the Rust formatting before each commit, but
only when a Rust file is staged:

```kdl
hook pre-commit {
  call fmt.rust check=#true
  changed "**/*.rs"
}
```

```console
$ rask hook install
```

`rask hook install` writes a script into the repository's hooks directory that runs `rask hook run
pre-commit`, so `rask` must be on the `PATH` when git runs it. Run it again after adding
a hook to `rask.kdl`.

Reference: [hook](config.md#hook), [changed](config.md#changed),
[rask hook install](cli.md#rask-hook-install).

## Running without a task name

`rask` alone, in a terminal, lets you pick a task and asks for its inputs; `rask fmt`
does the same for the group's tasks. Elsewhere, in a script or an agent's shell, it
prints the task list as structured output on stderr and exits with status 2, so a caller
can learn what tasks exist and how to run them. [Coding agents](agents.md) shows how an
agent uses it.

Reference: [rask](cli.md#rask), [structured output](structured-output.md).

## Checking the file

`rask doctor` checks `rask.kdl` without running anything, and reports every problem it
finds, with its place in the file:

```console
$ rask doctor
no problems found
```

To see what a task would run, put `--dry-run` before the task name. `rask --dry-run check`
prints:

```text
# fmt rust --check
cargo fmt --check
# fmt toml --check
taplo fmt --check
# test --release
export RUST_LOG=warn
cargo test --release
```

Each called task starts with a `# <task> <inputs>` line, environment variables are shown
as `export` lines, and the output can be pasted into a shell.

Reference: [rask doctor](cli.md#rask-doctor), [dry-run output](cli.md#dry-run-output).

## Next

[Recipes](recipes.md) shows tasks for common jobs, taken from rask's own `rask.kdl`.
