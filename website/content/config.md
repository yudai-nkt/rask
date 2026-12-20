---
title: Configuration
description: Reference for rask.kdl — tasks, inputs, run, env, call, groups and hooks.
weight: 20
---

rask reads `rask.kdl` from the current directory or the nearest parent. The file is
[KDL v2](https://kdl.dev). At the top level it holds three kinds of node: `task`,
`group` and `hook`.

```kdl
task test { run "cargo test" }

group fmt {
  task rust { run "cargo fmt" }
}

hook pre-commit {
  call test
}
```

Mistakes in the file — an unknown node, a reference to an undeclared input, a call to a
task that does not exist — are reported when rask loads it, before anything runs, with
the location in the file. The exceptions are in hooks: the input values of a hook's calls
and its `changed` glob are checked when the hook runs.

## task

```text
task <name> [desc="..."] {
  // inputs: flag, option, arg
  // env
  // steps: run, call
}
```

- `name` is what you type after `rask`. It cannot contain `.`, and it must be unique among
  top-level tasks and groups.
- `desc` is shown in `--help`, in the picker and in the JSON task list.
- A task needs at least one `run` or `call`. Steps run in written order and stop at the
  first one that fails; the task's exit status is that step's.

## Inputs: flag, option, arg

Inputs are the task's command-line interface. By convention they come first in the task.

```kdl
task fmt desc="format files" {
  flag write desc="overwrite files"
  option config string default=#null desc="path to a config file"
  option mode string default="check" desc="run mode" {
    choices check fix
  }
  arg paths string variadic=#true default="src/" desc="files to format"

  run "fmt-tool" {
    opt "--overwrite" if=write
    opt "--config" (var)config
    opt "--mode" (var)mode
    pos (var)paths
  }
}
```

| Node | On the command line | Takes |
|---|---|---|
| `flag <name>` | `--name` | nothing: a switch, off unless given |
| `option <name> <type>` | `--name <value>` | a value |
| `arg <name> <type>` | a positional value | a value |

- **Type:** `string` or `int`. An `int` input rejects values that are not integers.
- **`default=`** (option and arg only):
  - no `default` → the input is required;
  - `default=<value>` → optional, with that value;
  - `default=#null` → optional; when it is left out, every `opt`, `pos` or `env` that
    refers to it is dropped.
- **`choices`**, a child node, limits the input to the listed values; the picker offers
  them as a list. A `default` must be one of them.
- **`variadic=#true`** (arg only): the arg takes one or more values. It must be the last
  arg.
- Required args must come before optional ones.
- A flag has no type and no default. For a behavior that is on by default, name the flag
  for turning it off (for example `flag no-cache`).
- Flags, options and args share one namespace per task.

`rask fmt --write --config fmt.json a.ts b.ts` runs
`fmt-tool --overwrite --config fmt.json --mode check a.ts b.ts`, and `rask fmt` runs
`fmt-tool --mode check src/`.

When a required input is missing and rask runs in a terminal, it asks for the value;
otherwise it fails with `missing required input: <name>`.

## run

```text
run "<command>" {
  opt <value>... [if=<flag> | unless=<flag>]
  pos <value>... [if=<flag> | unless=<flag>]
}
```

`run` takes one command string, run with `sh -e -c` from the directory that holds
`rask.kdl`. The string is passed to the shell as written, so pipes and `&&` work in it.

Its children append words to the command, in written order:

- `opt` for options of the command (`--check`, `--config <path>`), and `pos` for its
  positional values. They behave the same; the name says which kind of word it is.
- A value is a string or an int. `(var)<name>` is the value of an option or arg of the
  task; a variadic arg expands to one word per value.
- Every appended value is shell-quoted: a value with spaces stays one argument.
- If any `(var)` in a node refers to an input left out with `default=#null`, the whole
  node is dropped.
- `if=<flag>` keeps the node only when the flag is set; `unless=<flag>` only when it is
  not. A node takes at most one of them, and it must name a flag of the task.

```kdl
task sh desc="format shell scripts" {
  flag check desc="only check formatting; do not write"

  run "shfmt" {
    opt "--diff" if=check
    opt "--write" unless=check
    pos "scripts"
  }
}
```

`rask sh` runs `shfmt --write scripts`; `rask sh --check` runs `shfmt --diff scripts`.

A flag is never a value: to pass a flag through to the command, write
`opt "--flag" if=<flag>`.

A task may have several `run` nodes. They run one after another and stop at the first
failure.

## env

```text
env <NAME> <value> [if=<flag> | unless=<flag>]
env <NAME> default=<value> [if=<flag> | unless=<flag>]
```

`env` sets an environment variable for the task's commands, including the tasks it
calls. Wherever it is written in the task, it applies before the first step; by
convention it comes after the inputs.

```kdl
task pin desc="pin GitHub Actions" {
  flag verbose
  option level string default=#null
  env GITHUB_TOKEN default=(cmd)"gh auth token"
  env LOG_LEVEL (var)level
  env RUST_LOG "debug" if=verbose

  run "pinact run"
}
```

- The value is a string or int, `(var)<name>` (an option or arg of the task; not
  variadic), or `(cmd)"<command>"`: the standard output of a shell command, with trailing
  newlines removed. If the command fails, the task fails.
- `default=` sets the variable only when it is not already set or is empty. Its
  `(cmd)` runs only when the value is needed.
- `if=` / `unless=` work as on `opt` and `pos`. A `(var)` that refers to an input left
  out with `default=#null` drops the line.
- Lines are applied in written order, so a later `(cmd)` sees the variables set before
  it. A variable may be declared once per task.
- What a called task sets stays inside that call.

`--dry-run` shows the variables as `export` lines before the commands.

## call

```text
call <task> [<arg value>...] [<flag>=#true|#false] [<option>=<value>]
```

`call` runs another task as a step, as if it were typed on the command line:

```kdl
task test {
  flag release
  arg filter string default=#null

  run "cargo test" {
    opt "--release" if=release
    pos (var)filter
  }
}

task ci {
  call test "parser" release=#true
  run "cargo build --release"
}
```

`call test "parser" release=#true` is the same as `rask test --release parser`.

- Plain values fill the called task's args, in order. Properties set its flags
  (`#true`/`#false`) and options (a string or int).
- A call is checked when rask loads `rask.kdl`: the task must exist and the properties
  must name its flags and options. In a task, the call must also give the called task's
  required inputs.
- A task cannot call itself, directly or through other tasks.
- The called task gets the caller's environment variables; what it sets with `env` stays
  inside it.
- In `--dry-run` output, each call is introduced by a `# <task> <args>` comment line.

How the task name is written depends on where the call is: see [groups](#group).

## group

```text
group <name> [desc="..."] {
  task <name> { ... }
  ...
}
```

A group collects tasks under a shared first word:

```kdl
group lint desc="run linters" {
  task rust desc="run clippy" {
    run "cargo clippy --all-targets -- -D warnings"
  }
  task sh desc="run shellcheck" {
    run "shellcheck scripts/*.sh"
  }
}
```

```console
$ rask lint rust
$ rask lint --help
```

- A group holds only `task` nodes, at least one. It has no inputs, `env` or steps of its
  own, and groups cannot be nested.
- Group names cannot contain `.`. A group and a top-level task cannot share a name.
- `rask lint` alone works like `rask` alone, limited to the group: a picker in a
  terminal, the group's tasks as JSON otherwise.

Calls name a task in a group with a `.`:

- From a top-level task or a hook, write `call lint.rust`.
- Inside a group, write the bare name: in `group lint`, `call rust` means `lint.rust`.
  A task in a group can call only tasks of the same group.

## hook

```text
hook <git-hook-name> [parallel=#true] {
  call <task> ...
  changed "<glob>"
}
```

A hook runs tasks from a git hook:

```kdl
group fmt {
  task rust {
    flag check
    run "cargo fmt" { opt "--check" if=check }
  }
}

task lint { run "cargo clippy -- -D warnings" }

hook pre-commit parallel=#true {
  call fmt.rust check=#true
  call lint
  changed "**/*.rs"
}
```

- The name is one of git's hooks (`pre-commit`, `pre-push`, `commit-msg`, ...).
- `call` works as in a task. Calls in a hook are written from the top level, so a task
  in a group is `call fmt.rust`. When rask loads the file it checks that the task exists
  and that the properties name its flags and options; the values themselves (a missing
  required input, a value that is not an int or not one of the choices) are checked when
  the hook runs.
- The tasks run one after another, all of them even if one fails. With
  `parallel=#true` they run at the same time; each task's output is printed in one piece
  under a `==> <task>` header when it finishes.
- `changed "<glob>"` (`pre-commit` only) skips the hook when no staged file matches the
  glob. Paths are relative to the directory of `rask.kdl`.
- The hook fails (exit status 1) if any of its tasks failed.

`rask hook install` writes a small script for each hook into the repository's hooks
directory (honoring `core.hooksPath`). The script runs `rask hook run <name>`, so `rask`
must be on the `PATH` when git runs the hook. Install refuses to overwrite a hook it did
not write; `--force` overwrites it.
