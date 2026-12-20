# Task calls — design

Date: 2026-12-20
Status: approved
Call syntax superseded: calls are written `call <name>` (see the task groups design).

## Intent

Let a task run other tasks, so a task like `check` (fmt, lint, test, sg) does not copy
their commands. This is finding 1 of PR #5 (dogfooding).

This is composition, not task dependencies. A call runs a task at that point, every time it
is written; dependencies (prerequisites, run once and deduplicated) remain undecided and can
be added later as a separate mechanism.

## Goals

- A task can call other tasks with fixed argument and input values.
- Calls and `run`s mix in one task, in written order.

## Non-goals

- Passing the caller's inputs to a callee (e.g. `check --fix` → `fmt --write`, via
  `(var)` in a call). Possible later.
- `if=` on a call. Possible later.
- Running calls in parallel. To be designed together with parallel `run`.
- Deduplication: a task called twice runs twice.

## Anti-goals

- Anything that reads like a dependency (`depends`, `needs`), which would block a separate
  dependency feature later.

## Approaches considered

| | Form | Verdict |
|---|---|---|
| 1 | `task` children inside `task`, mixed with `run`, written order, stop at first failure | **Chosen** |
| 2 | A task whose children are only `task`s, with `parallel=` like a hook | Rejected: splits tasks into two kinds and cannot mix with `run`; parallelism can come later with parallel `run`. |
| 3 | `run (task)fmt ...` | Rejected: `run` children append to a command, which does not fit a call. |
| 4 | A new top-level node (`group check { ... }`) | Rejected: `rask check` needs it in the task namespace anyway. |

## Syntax (decided)

```kdl
task check desc="run all checks" {
  task fmt check=#true
  task lint
  task test
  task sg
}
```

- `task <name> <arg values>... <flag-or-option>=<value>...`, exactly as inside a hook,
  with the same validation at load time (unknown task, unknown input, missing required arg,
  bad value).
- Calls may be mixed with `run`; all run in written order.
- A task needs at least one `run` or call.

## Behavior (designer's calls, accepted)

- Steps run in written order and stop at the first failure; rask exits with the failing
  step's exit code.
- A call always resolves to a task, never a built-in (as in hooks).
- Cycles (a task calling itself, directly or through other tasks) are config errors.
- `env`: the caller's environment (inherited plus its `env` lines) is the callee's inherited
  environment. The callee applies its own `env` lines on top with the usual rules, so its
  `default=` treats a value set by the caller as already set. A callee's `env` does not leak
  back to the caller or to later steps.
- Tasks called from a hook behave the same; in a parallel hook, everything a task's calls
  print goes into that task's captured output.
- The agent JSON listing shows a calling task like any other task.

### `--dry-run` (designer's call, accepted)

The caller's `export` lines come first. Each call is expanded in place, preceded by a
comment naming it; a callee with `export` lines is wrapped in `( ... )` so pasting the
output does not leak them into later steps:

```console
$ rask --dry-run check
# fmt --check
cargo fmt --check
# lint
cargo clippy --all-targets --locked -- -D warnings
...
```

## Left to the builder

- The exact comment text (it should read like the CLI invocation) and the subshell layout.
- Error message wording, including how a cycle is shown (e.g. `check → ci → check`).
- Updating `rask.kdl` (a `check` task), the README if it documents syntax, and tests.
