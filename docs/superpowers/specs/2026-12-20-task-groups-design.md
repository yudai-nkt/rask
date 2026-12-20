# Task groups — design

Date: 2026-12-20
Status: approved

## Intent

Let related tasks share a first word on the command line, so they read like a verb and
its object: `rask fmt rust` formats Rust, `rask fmt sh` formats shell scripts (shfmt is
assumed to be adopted later). The variants run entirely different commands and take
different inputs, so they are separate tasks under a shared name, not one task with a
parameter.

The motivation is how the command feels to type. Nothing in this design runs several
tasks at once.

## Goals

- A `group` node holds tasks; `rask <group> <task> [inputs]` runs one of them.
- Every line still says what it is on its own: in a call, the reader can tell where the
  task name ends and the arguments begin without looking at other definitions.

## Non-goals

- `rask fmt` running all tasks of the group. The group itself never runs anything.
- Several tasks of a group in one invocation (`rask fmt rust sh`), in line with the main
  design's non-goal of running multiple tasks per invocation.
- Groups inside groups. Forbidden for now; allowing them later breaks no existing config.
- Inputs or `env` on a group, and passing a caller's inputs to a callee (`(var)` in a
  call).
- `run` conditioned on an input's value (e.g. `if=` comparing `lang` to `"rust"`). It may
  fit variants of one command later; it does not fit variants that share nothing.

## Anti-goals

- A call line whose meaning depends on other definitions (is `rust` in `fmt rust` an
  argument or part of the name?).
- An expression language of any size.

## Approaches considered

| | Form | Verdict |
|---|---|---|
| 1 | Multi-word task names, flat: `task fmt rust { ... }` | Rejected: in a call `task fmt rust`, whether `rust` is an argument depends on which tasks exist elsewhere. |
| 2 | One task with an `arg lang` and `run ... if=<lang is rust>` | Rejected for this case: needs an expression, mixes inputs that only one branch uses, and makes the reader evaluate conditions. Same CLI, so nothing is gained in typing feel. |
| 3 | `task` nested in `task`, as in cmdx's nested tasks | Rejected: a task with children could have no `run` and no inputs, so one node kind would have two natures. |
| 4 | A separate `group` node that holds tasks | **Chosen**: a group cannot run or take inputs, and its node name says so on the first line. |

## Syntax (decided)

```kdl
group fmt desc="formatters" {
  task rust desc="format Rust" {
    flag check
    run "cargo fmt" { opt "--check" if=check }
  }
  task sh desc="format shell scripts" {
    flag check
    run "shfmt" { opt "-d" if=check }
  }
}

task check desc="run all checks" {
  call fmt.rust check=#true
  call lint
}

hook pre-commit {
  call fmt.sh check=#true
}
```

### `group`

- `group <name> [desc=...] { task ... }`, top level only. Its children are `task`
  definitions, nothing else; a group needs at least one.
- Task definitions inside a group are ordinary tasks (inputs, `env`, `run`, `call`).

### `call` (replaces `task` as a call)

- `call <task> <arg values>... <flag-or-option>=<value>...` replaces the `task` child in
  both tasks and hooks (the form introduced in PR #11 and the hook form). From now on
  `task` always defines and `call` always calls.
- The first value is the whole task name: one word (`call lint`) or the group and task
  joined by a period (`call fmt.rust`), unquoted. Every later value is an argument.
- A name is resolved from the group the caller is written in, downward only. Top-level
  tasks and hooks are in an unnamed root group:
  - in a top-level task or a hook: `lint` or `fmt.rust`;
  - in a task inside group `fmt`: `rust` means `fmt.rust`; tasks outside the group cannot
    be called.
- Everything else about calls is unchanged from the task calls design (validation at load
  time, written order, cycles are errors, `env` handling, `--dry-run` expansion).
- A `task` child inside a task or hook is a config error that suggests `call`. No
  backward compatibility is kept (pre-1.0).

## Behavior (designer's calls, correctable)

- Group and top-level task names share one namespace; a duplicate is a config error.
  Task names are unique within a group.
- Task and group names cannot contain a period, so `call fmt.rust` can only mean a task
  in a group.
- Calling a group (`call fmt`), splitting the name (`call fmt rust`), or using the full
  name inside its own group (`call fmt.rust` within `fmt`) is a config error that
  suggests the right form.
- Top-level tasks belong to an unnamed root group, and the code treats it like any group
  where it can: `rask` alone and `rask fmt` alone are the same operation on different
  groups. The root differs only in having no name or `desc` and in holding groups and
  hooks; "groups only directly under the root" is the single check that forbids nesting.
- `rask fmt rust [inputs]` runs the task. `rask fmt` alone behaves like `rask` with no
  task, limited to the group: on a TTY it lets the user pick one of the group's tasks;
  otherwise it prints those tasks as JSON on stderr and exits non-zero.
- A group named like a built-in follows the existing collision rule: `rask <name>` warns
  and runs the built-in, and `rask --task <name> <task>` forces the group.
- Where a task is named for someone typing it, the CLI form is used: the JSON listing's
  invocation (`rask fmt rust`), the top-level interactive list (flat, one entry per task,
  `fmt rust`) and `--dry-run` call comments (`# fmt rust --check`). Config error messages
  use the config form (`fmt.rust`).

## Left to the builder

- Data model details and how `rask fmt --help` lists the
  group's tasks.
- Error message wording.
- Updating `rask.kdl`, the README, the main design and task calls specs (hooks and calls
  now use `call`), and tests.
