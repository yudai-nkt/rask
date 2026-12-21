# `rask doctor` — design

Date: 2026-12-21
Status: approved

## Intent

Give `rask.kdl` a check command. The natural names (`check`, `test`, `lint`, `validate`,
`verify`) are names users give their own tasks, so the built-in is `rask doctor`: clear in
meaning, unlikely to be a task.

Today every rask command already loads and validates `rask.kdl`, but it stops at the first
error, has no notion of a warning, and only some mistakes are found before running. `doctor`
reports every problem at once, adds warnings for things that are probably wrong, and checks
the installed git hooks.

The checks are built as a list of diagnostics, not as printing code, so that a future rask
language server can show the same diagnostics in an editor. Rich miette output is part of the
goal: specific labels, a second location where it helps, error codes and links to the docs.

## Goals

- `rask doctor`: report every error and warning in `rask.kdl` and its environment, rendered
  with miette; exit 1 if there is any error, 0 otherwise.
- Loading `rask.kdl` for any command reports every error, not only the first.
- Diagnostics are data (severity, code, message, labels, help, docs URL) produced by a
  library function, usable later by a language server.

## Non-goals and anti-goals

- No language server now. Only the diagnostics API it would need.
- No `--deny-warnings` or other `doctor` options in this version (can be added when CI needs
  it).
- No new warnings on ordinary task runs: running a task must not get noisier or slower.
- No change to when hook values and `changed` globs are checked at run time (see below).
- No check that `run` commands exist on `PATH` for now. A `run` string is shell code (`PATH`
  set inside it or by a task's `env`, functions, quoting), so any check either warns wrongly or
  misses most cases; it needs its own design later.

## Approaches considered

| | How errors are collected | Verdict |
|---|---|---|
| A | Recover per node: each top-level node and each child of a task is checked on its own; the first error inside one node stops only that node | **Chosen**: the existing checks are already split per child node; one error per node is enough for an editor. |
| B | Recover per check: every one of the ~90 checks records and continues | Rejected: each check would need a stand-in value to continue with, and continuing produces follow-on false errors. |
| — | Keep stopping at the first error | Rejected: does not report everything, so it fails both `doctor` and the language-server goal. |

## Checks and where they run (decided)

| Check | Severity | On every load | `doctor` |
|---|---|---|---|
| Existing config errors (schema, duplicates, `(var)`/`if=`/`unless=` references, task `call` values, ...) | error | yes | yes |
| `call` in a `hook`: missing required input, value not in `choices`, value not an int | error | no (still at hook run time, as now) | yes |
| `changed` glob is invalid | error | no (still at hook run time, as now) | yes |
| Unused input: a flag/option/arg no `opt`, `pos`, `env`, `if=` or `unless=` refers to | warning | no | yes |
| A task or group named like a built-in (`hook`, `help`, `doctor`) | warning | no (the existing warning when the built-in runs stays) | yes |
| Git hooks: a hook in `rask.kdl` not installed, its shim out of date, a non-rask script in its place, or a rask shim left for a hook no longer in `rask.kdl` | warning | no | yes (`doctor` only; never a language-server diagnostic) |

Hook values and `changed` globs are deliberately not checked on load: a mistake there must not
stop unrelated tasks from running.

## Behavior

### `rask doctor`

- A new built-in; `doctor` is added to `BUILTINS`, so a task named `doctor` runs with
  `rask --task doctor`, like `hook`.
- No `rask.kdl` found: same message and exit 2 as other commands.
- A KDL syntax error: every syntax diagnostic kdl reports, then stop (no model to check).
- Otherwise every diagnostic from the table, errors first, each rendered by miette, then a
  summary line. The stream follows the content, as `brew doctor` does (warnings on stderr,
  "Your system is ready to brew." on stdout):
  - diagnostics and the summary of a run that found problems (`2 errors, 1 warning`) go to
    stderr, like rask's other diagnostics;
  - the summary of a clean run (`no problems found`) is a normal result and goes to stdout.
- Warnings are still computed on the partial model when there are errors.
- Exit 1 if any error, else 0 (designer's call).

### Ordinary commands

- A config with errors prints all of them (miette) and exits 2, as now.
- No warnings are computed.

### Diagnostics

Each diagnostic carries:

- severity (error / warning);
- a code, e.g. `rask::unused_input`, `rask::duplicate_task`;
- a message;
- a primary label with specific text instead of the fixed `here` (e.g. `declared here`,
  `not a flag of this task`);
- optional secondary labels where a second place explains the error (e.g. `first defined
  here` for duplicates);
- optional help (existing help texts are kept);
- a docs URL: the reference page of the node involved under
  `https://yudai-nkt.github.io/rask/config/...` (or the CLI page for hook installation).

Outside a git repository the hook checks are skipped; if `rask.kdl` declares hooks, one
warning says they cannot be installed there (designer's call).

A diagnostic without a location (e.g. a stale shim in `.git/hooks`) is allowed; it names the
file in its message.

### Error recovery (approach A)

- Each top-level `task`, `group`, `hook` and each child node of a task (`flag`/`option`/`arg`,
  `env`, `run`, `call`) is checked independently; an error inside one stops only that node.
- A task with errors is still registered by name, so calls to it do not add a false `unknown
  task` error; checks that need the broken part (e.g. a call's values against a broken input)
  are skipped.

## Documentation

The docs ship in a separate PR, merged when the version with `doctor` is released: the site
(deployed from `main`) and the README must describe the released rask.

- CLI page: a `doctor` section (what it checks, exit codes), and `doctor` among the built-ins
  next to `hook`.
- Configuration overview, "When mistakes are reported": all errors are reported at once;
  `rask doctor` also reports warnings and hook/`changed` errors before the hook runs.
- README: mention `rask doctor` where the built-ins are listed.

## Left to the builder

- The diagnostic type's name and module, and how `ConfigError` and `parse_str` change (tests
  currently assert on `parse_str(...).unwrap_err()`; a helper returning the first error keeps
  them short).
- Exact codes, label texts and the URL for each diagnostic.
- miette's handler settings (colors when stderr is not a terminal).
- Detecting an out-of-date shim (compare with what `install` would write now).
