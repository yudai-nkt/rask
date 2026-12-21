---
title: Command line
linkTitle: CLI
description: How to run tasks, rask's own options, the JSON task list, checking rask.kdl, git hooks and exit codes.
weight: 30
---

```text
rask [OPTIONS] <task> [inputs...]
rask [OPTIONS] <group> <task> [inputs...]
rask [OPTIONS] --task <task> [inputs...]
rask doctor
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
| `--task <task> [inputs...]` | Run a task whose name matches a built-in command (`doctor`, `hook`, `help`). Put it last: it takes the rest of the line. |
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

## Checking rask.kdl

`rask doctor` checks `rask.kdl` without running anything and reports every problem it
finds at once:

- **Errors**: every mistake that stops rask from loading the file (see
  [when mistakes are reported](config/index.md#when-mistakes-are-reported)), and the
  mistakes in hooks that are otherwise found only when the hook runs: a call's input
  values and the `changed` glob.
- **Warnings**: things that are probably wrong but do not stop anything:
  - an input that no `opt`, `pos`, `env`, `if=` or `unless=` uses;
  - a task or group named like a built-in command, which `rask <name>` does not reach;
  - a hook that is not installed, whose installed script is out of date or was not
    written by rask, or a script rask installed for a hook that `rask.kdl` no longer
    has.

Each problem is shown with its place in the file, a code such as `rask::unused_input`, and
a link to the reference page of the node:

```console
$ rask doctor
rask::unknown_task (https://yudai-nkt.github.io/rask/config/call/)

  × task `lint` calls unknown task `nope`
   ╭─[/path/to/project/rask.kdl:7:13]
 6 │ task fmt { run "cargo fmt" }
 7 │ task lint { call nope }
   ·             ─────┬────
   ·                  ╰── no such task
   ╰────

rask::unused_input (https://yudai-nkt.github.io/rask/config/inputs/)

  ⚠ `mode` is declared but never used
   ╭─[/path/to/project/rask.kdl:3:3]
 2 │   flag check
 3 │   option mode string default="check"
   ·   ─────────────────┬────────────────
   ·                    ╰── never used
 4 │   run "shfmt" { opt "-d" if=check }
   ╰────
  help: refer to it with (var)mode, or remove it

1 error, 1 warning
```

The problems and the closing count go to stderr. When there are none, `no problems found`
goes to stdout. `rask doctor` does not check that the commands of `run` exist.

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
| `0` | The task succeeded, or `--dry-run` / `--help` printed its output. `rask doctor`: no errors (warnings may have been printed). |
| the command's status | A command of the task failed; rask stops there and exits with that command's status. |
| `1` | `rask hook run`: at least one task of the hook failed. `rask doctor`: at least one error was found. |
| `2` | rask could not run the task: no `rask.kdl`, an error in it, an unknown task, a wrong or missing input. Also `rask` with no task outside a terminal (after printing the JSON task list). |
| `130` | The picker or an input prompt was cancelled. |
