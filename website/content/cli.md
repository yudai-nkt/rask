---
title: Command line
linkTitle: CLI
description: The rask commands — rask, rask doctor, rask hook install, rask hook run — their options, the --dry-run output, the JSON task list and exit statuses.
weight: 30
---

```text
rask [OPTIONS] [<task> [inputs...]]
rask [OPTIONS] <group> [<task> [inputs...]]
rask [OPTIONS] --task <task> [inputs...]
rask doctor
rask hook install [--force]
rask hook run <name>
```

rask finds `rask.kdl` in the current directory or the nearest parent, and runs commands
from the directory that holds it.

## rask

```text
rask [OPTIONS] [<task> [inputs...]]
rask [OPTIONS] <group> [<task> [inputs...]]
```

Runs a task.

| Argument | Meaning |
|---|---|
| `task` | A top-level task, or with `group`, a task of that group. |
| `group` | A [group](config.md#group). |
| `inputs` | The task's [inputs](config.md#flag): `--flag`, `--opt <value>` or `--opt=<value>`, and positional values. |

- `--help` after a task prints its inputs; after a group, the group's tasks:

  ```text
  format code

  Usage: rask fmt <TASK> [ARGS]...

  Tasks:
    rust  format Rust code
    sh    format shell scripts with shfmt
  ```

- With no task, or a group with no task:
  - in a terminal (stdin and stderr are terminals, and no `--no-interactive`), rask shows
    a picker of the tasks (limited to the group's), then asks for the chosen task's
    inputs;
  - otherwise it prints the [JSON task list](#json-task-list) on stderr and exits with
    status 2.
- When a required input is missing, rask asks for it in a terminal and fails otherwise.
- Esc or Ctrl-C in the picker or a prompt cancels with exit status 130.
- A task or group named like a built-in command (`doctor`, `hook`, `help`) is reached
  only with `--task`.

### Options

rask's own options go **before** the task name; after it, they are the task's inputs.

| Option | Effect |
|---|---|
| `--dry-run` | Print the commands the task would run instead of running them; see [dry-run output](#dry-run-output). |
| `--no-interactive` | Never prompt. With no task, print the task list as JSON. |
| `--task <task> [inputs...]` | Run a task whose name matches a built-in command. It takes the rest of the line, so it goes last. |
| `-h`, `--help` | Print help. |
| `-V`, `--version` | Print the version. |

## rask doctor

```text
rask doctor
```

Checks `rask.kdl` without running anything and reports every problem at once.

- **Errors**: every mistake that stops rask from loading the file (see
  [errors](config.md#errors)), and the mistakes in hooks that are otherwise found only
  when the hook runs: a call's input values and the `changed` glob.
- **Warnings**: things that are probably wrong but do not stop anything:
  - an input that no `arg`, `env`, `if=` or `unless=` uses;
  - a task or group named like a built-in command, which `rask <name>` does not reach.
- Each problem is shown with its place in the file and a code such as
  `rask::unused_input`.
- The problems and the closing count go to stderr. When there are none,
  `no problems found` goes to stdout.
- It does not check that the commands of `run` exist.

```text
rask::unknown_task

  × task `lint` calls unknown task `nope`
   ╭─[/path/to/project/rask.kdl:7:13]
 6 │ task fmt { run "cargo fmt" }
 7 │ task lint { call nope }
   ·             ─────┬────
   ·                  ╰── no such task
   ╰────

rask::unused_input

  ⚠ `mode` is declared but never used
   ╭─[/path/to/project/rask.kdl:3:3]
 2 │   flag check
 3 │   opt mode string default="check"
   ·   ───────────────┬───────────────
   ·                  ╰── never used
 4 │   run "shfmt" { arg "-d" if=check }
   ╰────
  help: refer to it with (var)mode, or remove it

1 error, 1 warning
```

## rask hook install

```text
rask hook install [--force]
```

Installs every [hook](config.md#hook) in `rask.kdl` into the repository's hooks
directory, honoring `core.hooksPath` and worktrees.

| Option | Effect |
|---|---|
| `--force` | Overwrite hooks that rask did not write. |

- Each installed hook is a short script that runs `rask hook run <name>`, so `rask` must
  be on the `PATH` when git runs it.
- Without `--force`, it refuses to overwrite a hook that rask did not write.
- A hook added to `rask.kdl` later needs another `rask hook install`.

## rask hook run

```text
rask hook run <name>
```

Runs the [hook](config.md#hook) `name`, the same way git does. The arguments git passes
to a hook are accepted and ignored.

## Dry-run output

`--dry-run` prints what would run, one command per line, in a form that can be pasted
into a shell:

- `env` variables come first, as `export` lines;
- a called task is introduced by a `# <task> <inputs>` comment line, and wrapped in
  `( ... )` when it sets variables of its own;
- `(cmd)` values are shown as `$(...)`, not run.

For a `check` task that calls `fmt.rust` with `check=#true` and then `test`:

```text
# fmt rust --check
cargo fmt --check
# test
cargo test --locked
```

## JSON task list

Printed on stderr by `rask` with no task outside a terminal, or with `--no-interactive`.
Keys are printed in alphabetical order; their order carries no meaning.

```json
{
  "tasks": [
    {
      "desc": "format Rust code",
      "inputs": [
        {
          "choices": [],
          "cli": "--check",
          "default": false,
          "desc": "only check formatting; do not write",
          "kind": "flag",
          "name": "check",
          "required": false,
          "type": null,
          "variadic": false
        }
      ],
      "invocation": "rask fmt rust",
      "name": "fmt rust"
    }
  ]
}
```

- `name`: the task as typed after `rask` (`fmt rust` for task `rust` in group `fmt`).
- `invocation`: the command that runs it; it uses `rask --task` when the name matches a
  built-in command.
- `inputs`, in declaration order:
  - `kind`: `flag`, `opt` or `pos`;
  - `cli`: how the input is written (`--check`, `--config <config>`, `<paths>...`);
  - `type`: `string`, `int`, or `null` for a flag;
  - `default`: `false` for a flag; for an `opt` or `pos`, its default value as a string
    (also for an `int` input), a list of one string for a variadic `pos`, or `null` when
    it has none;
  - `required`, `variadic`, `choices` and `desc` as declared.

## Exit status

| Status | Meaning |
|---|---|
| `0` | The task succeeded, or `--dry-run` / `--help` printed its output. `rask doctor`: no errors (warnings may have been printed). |
| the command's status | A command of the task failed; rask stops there and exits with that command's status. |
| `1` | `rask hook run`: at least one task of the hook failed. `rask doctor`: at least one error was found. |
| `2` | rask could not run the task: no `rask.kdl`, an error in it, an unknown task or group, a wrong or missing input. Also `rask` with no task outside a terminal (after printing the JSON task list). |
| `130` | The picker or an input prompt was cancelled. |
