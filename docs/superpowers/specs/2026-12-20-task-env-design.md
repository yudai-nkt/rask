# Task environment variables — design

Date: 2026-12-20
Status: approved

## Intent

Let a task set environment variables for the commands it runs, in rask's own syntax
instead of shell inside the `run` string.

The motivating case is finding 3 of PR #5 (dogfooding): the `pin` task passes a token as

```kdl
run #"GITHUB_TOKEN="${GITHUB_TOKEN:-$(gh auth token)}" pinact run"#
```

It works but reads poorly in a diff. This line does two things a plain "set NAME to a
literal" cannot: it keeps a value already in the environment, and otherwise computes the
value from a command's output. The feature must express exactly that.

The design follows the syntax principles in `2026-12-18-rask-design.md`: everything that
affects what runs is visible locally, fixed node names, and KDL features rather than string
templating.

## Goals

- Set environment variables for all `run`s of a task.
- Values: a literal, an input (`(var)`), or a command's output (`(cmd)`).
- "Only if not already set" (`default=`), so the `pin` task needs no shell for its token.
- Conditional on a flag (`if=`), consistent with `opt`/`pos`.
- `--dry-run` shows the environment as runnable shell, without running `(cmd)`.

## Non-goals

- File-wide (global) environment: action at a distance, against the locality principle.
- Loading `.env` files: the values would not be visible in `rask.kdl`.
- Per-`run` environment: a static value for one command is already `run "FOO=1 cmd"`.
- Unsetting variables.
- `(cmd)` anywhere other than `env` values (e.g. input defaults). Possible later.
- The reverse direction (filling an input from an environment variable, like clap's `env=`).

## Anti-goals

- Printing secrets: `--dry-run` must never run `(cmd)` or print values it would produce.
- A later line silently overriding an earlier one.
- Expanding `$VAR` inside rask values (a hidden template rule).

## Approaches considered

| | Where `env` goes | Verdict |
|---|---|---|
| 1 | Child of `task`, one per variable, between inputs and `run` | **Chosen** |
| 2 | Child of `run` | Rejected: `run` children mean "append to the command in written order"; `env` would break that, and shared values must be repeated per `run`. |
| 3 | Both, `run` overriding `task` | Rejected: a reader of one `run` must also check the task's `env` lines and know which one wins. |

Property forms were also rejected, both on the `task` node (`env.NAME=...`, clashes with
rask's own properties) and on a single `env` node (`env A="x" B="y"`): neither can carry
`default=`/`if=` per variable, and KDL lets a repeated key silently win.

Also considered and set aside: a literal-only `env` (does not solve the `pin` case).

## Syntax (decided)

```kdl
task pin desc="pin GitHub Actions by full commit SHA" {
  flag check desc="only check pins and version comments; do not edit"
  env GITHUB_TOKEN default=(cmd)"gh auth token"

  run "pinact run" {
    opt "--check" "--verify-comment" if=check
  }
}
```

```kdl
env RUST_LOG "debug"                           // always set
env RUST_LOG (var)level                        // from an input; dropped when it is #null
env CI "1" if=ci                               // only when the flag is set
env GITHUB_TOKEN default=(cmd)"gh auth token"  // only when not already set
```

- `env <NAME> <value>` sets the variable, overriding the inherited environment.
- `env <NAME> default=<value>` sets it only when it is not already set.
- Exactly one of the positional value and `default=` (both or neither is a config error).
- A value is one of:
  - a string literal, used as is (no `$` expansion);
  - `(var)<name>`: an option or arg, with the same rules as in `opt`/`pos`
    (undeclared name, flag, are config errors; `#null` drops the whole `env` line);
  - `(cmd)"<command>"`: the command's standard output.
- `if=<flag>` includes the line only when that flag is set (must name a flag);
  `unless=<flag>` only when it is not (see the `unless=` design).
- `env` lines sit in a task's children; the reading order convention is inputs, then `env`,
  then `run`.

## Behavior (decided)

- "Not already set" means absent or empty, matching shell `${NAME:-...}`.
- `env` lines are applied in written order before the first `run`. A `(cmd)` sees the
  inherited environment plus the `env` lines above it (same as the dry-run script).
- `(cmd)` runs only when its value is needed (for `default=`, only when the variable is not
  set), once per task invocation, via `sh -e -c` in the config file's directory, like `run`.
  Its trailing newlines are removed, as shell `$(...)` does.
- If a `(cmd)` fails, the task fails without running any `run`, and rask reports which
  variable's command failed and its exit code.
- The environment applies to every `run` of the task, and to tasks run from hooks.
- The agent JSON listing does not include `env` (it is not part of a task's interface).

### `--dry-run` (decided)

Before the commands, print one `export` line per included `env` line, as shell that
produces the same result when pasted:

```console
$ rask --dry-run pin --check
export GITHUB_TOKEN="${GITHUB_TOKEN:-$(gh auth token)}"
pinact run --check --verify-comment
```

- Literal and `(var)` values are printed (quoted); `(cmd)` is printed as `$(...)` and not run.
- `default=` is printed as `"${NAME:-...}"`.
- Lines dropped by `if=`/`unless=` or `#null` are not printed.

## Config errors (builder's calls, correctable)

- Variable names must match `[A-Za-z_][A-Za-z0-9_]*` (so the dry-run output is valid shell).
- The same name declared twice in one task is an error, even with different `if=`.
- `(var)` naming a variadic input is an error (a variable holds one value).
- `env` inside `run` is an error that suggests moving it to the task.
- The "unknown node in task" message lists `env` among the expected nodes.

## Left to the builder

- Exact quoting in the dry-run output, as long as pasting it reproduces the same values.
- Where `(cmd)`'s stderr goes (terminal when running directly; the captured buffer when a
  hook runs tasks in parallel), and its stdin (as for `run` in the same context).
- Error message wording.
- Updating `rask.kdl` (`pin` task), the README if it documents syntax, and tests.
