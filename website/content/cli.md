---
title: Command line
linkTitle: CLI
description: How to run tasks, rask's own options, the JSON task list, git hooks and exit codes.
weight: 30
---

```text
rask [OPTIONS] <task> [inputs...]
rask [OPTIONS] <group> <task> [inputs...]
rask [OPTIONS] --task <task> [inputs...]
rask hook install [--force]
rask hook run <name>
```

## Running a task

`rask <task>` runs a top-level task; `rask <group> <task>` runs a task in a group. The
words after the task are its inputs: `--flag`, `--option <value>` (or
`--option=<value>`) and positional args.

```console
$ rask test --release parser
$ rask fmt rust --check
```

`--help` after a task prints its inputs; after a group, its tasks:

```console
$ rask fmt --help
format code

Usage: rask fmt <TASK> [ARGS]...

Tasks:
  rust  format Rust code
  sh    format shell scripts with shfmt
```

rask finds `rask.kdl` in the current directory or the nearest parent, and runs commands
from the directory that holds it.

## Options

rask's own options go **before** the task name; after it, they would be the task's
inputs. rask points this out when it sees one in the wrong place.

| Option | Effect |
|---|---|
| `--dry-run` | Print the commands the task would run instead of running them. |
| `--no-interactive` | Never prompt. With no task, print the task list as JSON. |
| `--task <task> [inputs...]` | Run a task whose name matches a built-in command (`hook`, `help`). Put it last: it takes the rest of the line. |
| `-h`, `--help` | Print help. |
| `-V`, `--version` | Print the version. |

### --dry-run

`--dry-run` prints what would run, one command per line, in a form that can be pasted
into a shell:

- `env` variables come first, as `export` lines;
- a called task is introduced by a `# <task> <inputs>` comment line, and wrapped in
  `( ... )` when it sets variables of its own;
- `(cmd)` values are shown as `$(...)`, not run.

For a `check` task that calls `fmt.rust` with `check=#true` and then `test`:

```console
$ rask --dry-run check
# fmt rust --check
cargo fmt --check
# test
cargo test --locked
```

## Running without a task

`rask` with no task name:

- **In a terminal** (stdin and stderr are terminals, and no `--no-interactive`), it shows
  a picker of tasks, then asks for the chosen task's inputs. Esc or Ctrl-C cancels with
  exit status 130.
- **Otherwise** it prints the task list as JSON on stderr and exits with status 2.

`rask <group>` with no task name does the same, limited to the group's tasks.

When a task is named but a required input is missing, rask asks for it in a terminal and
fails otherwise.

### The JSON task list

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
  - `kind`: `flag`, `option` or `arg`;
  - `cli`: how the input is written (`--check`, `--config <config>`, `<paths>...`);
  - `type`: `string`, `int`, or `null` for a flag;
  - `default`: `false` for a flag; for an option or arg, its default value as a string
    (also for an `int` input), a list of one string for a variadic arg, or `null` when
    it has none;
  - `required`, `variadic`, `choices` and `desc` as declared.

## Git hooks

`rask hook install` installs every `hook` in `rask.kdl` into the repository's hooks
directory (honoring `core.hooksPath` and worktrees). Each installed hook is a short
script that runs `rask hook run <name>`, so `rask` must be on the `PATH` when git runs
it. Install refuses to overwrite a hook that rask did not write; `--force` overwrites
it. Run it again after adding a hook to `rask.kdl`.

`rask hook run <name>` runs a hook by hand, the same way git does. See
[hook](config/hook.md) for what a hook does.

## Exit status

| Status | Meaning |
|---|---|
| `0` | The task succeeded, or `--dry-run` / `--help` printed its output. |
| the command's status | A command of the task failed; rask stops there and exits with that command's status. |
| `1` | `rask hook run`: at least one task of the hook failed. |
| `2` | rask could not run the task: no `rask.kdl`, an error in it, an unknown task or group, a wrong or missing input. Also `rask` with no task outside a terminal (after printing the JSON task list). |
| `130` | The picker or an input prompt was cancelled. |
