---
title: Recipes
description: Tasks for common jobs, by what you want to do, taken from rask's own rask.kdl.
weight: 40
toc: true
---

These examples come from the `rask.kdl` that rask itself is developed with, trimmed in
places.

## Run a formatter in check mode

Most formatters write files by default and have a separate mode that only reports. A
`check` flag covers both, and grouping the formatters gives `rask fmt rust` and
`rask fmt sh`.

```kdl
group fmt desc="format code" {
  task rust desc="format Rust code" {
    flag check desc="only check formatting; do not write"

    run "cargo fmt" {
      arg "--check" if=check
    }
  }

  task sh desc="format shell scripts with shfmt" {
    flag check desc="only check formatting; do not write"

    run "shfmt --indent 2" {
      arg "--diff" if=check
      arg "--write" unless=check
      arg "scripts"
    }
  }
}
```

shfmt prints a diff with `--diff` and writes with `--write`; given both, it writes. So
the check mode must also drop `--write`, which is what `unless=check` does:

```console
$ rask --dry-run fmt sh
shfmt --indent 2 --write scripts
$ rask --dry-run fmt sh --check
shfmt --indent 2 --diff scripts
```

Reference: [group](config.md#group), [flag](config.md#flag), [arg](config.md#arg), [conditions](config.md#conditions).

## Group a few linters

Tasks without inputs are one line of `run`. Shell globs work, because the command is run
by `sh`.

```kdl
group lint desc="run linters" {
  task rust desc="run clippy with warnings denied" {
    run "cargo clippy --all-targets --locked -- -D warnings"
  }

  task sh desc="run shellcheck on shell scripts" {
    run "shellcheck scripts/*.sh"
  }
}
```

Reference: [group](config.md#group), [run](config.md#run).

## Pass an argument only when it is given

`default=#null` makes the `pos` optional, and the `arg` that uses it disappears when it is
left out:

```kdl
task test desc="run tests" {
  pos filter string default=#null desc="only run tests whose name contains this"

  run "cargo test --locked" {
    arg (var)filter
  }
}
```

`rask test` runs `cargo test --locked`; `rask test parse` runs
`cargo test --locked parse`.

Reference: [pos](config.md#pos), [left-out values](config.md#left-out-values).

## Run every check with one task

`call` runs other tasks as steps, with their inputs given as properties. From a
top-level task, a task in a group is named `group.task`.

```kdl
task check desc="run all checks" {
  call fmt.rust check=#true
  call fmt.sh check=#true
  call lint.rust
  call lint.sh
  call test
}
```

`rask check` stops at the first check that fails. `rask --dry-run check` lists every
command it would run.

Reference: [call](config.md#call), [dry-run output](cli.md#dry-run-output).

## Run checks before each commit

The same checks, run in parallel before each commit, and only when Rust or shell files
are staged:

```kdl
hook pre-commit parallel=#true {
  call fmt.rust check=#true
  call fmt.sh check=#true
  call lint.rust
  call lint.sh
  changed "**/*.{rs,sh}"
}
```

```console
$ rask hook install
```

Reference: [hook](config.md#hook), [changed](config.md#changed), [rask hook install](cli.md#rask-hook-install).

## Get a token from another tool

`env ... default=(cmd)"..."` fills a variable from a command only when it is not already
set, so CI can provide the token while a local run asks `gh`:

```kdl
task pin desc="pin GitHub Actions by full commit SHA" {
  flag check desc="only check pins and version comments; do not edit"
  env GITHUB_TOKEN default=(cmd)"gh auth token"

  run "pinact run" {
    arg "--check" "--verify-comment" if=check
  }
}
```

Reference: [env](config.md#env), [values](config.md#values).

## Require a value

A required `pos` is prompted for in a terminal, and is an error elsewhere:

```kdl
task dist desc="build a release archive for a target into dist/" {
  pos target string desc="Rust target triple"

  run "scripts/dist.sh" {
    arg (var)target
  }
}
```

```console
$ rask dist aarch64-apple-darwin
```

Reference: [pos](config.md#pos), [left-out values](config.md#left-out-values).
