# rask — design

Date: 2026-12-18
Status: approved

## Intent

rask is a task runner CLI whose configuration is written in **KDL**. The motivating
insight is that KDL's node/children/properties model expresses task definitions far
more naturally than TOML/YAML. The config-writing experience is the heart of the
project; everything else (interactive selection, hooks, logs, scaffolding) sits on top.

It is published as open source, but it is built primarily for the author's own use.
Others may use it under the license; there is no commitment to backward compatibility
or broad platform support before 1.0.

## Name (decided)

**rask** — `t`→`r` (adjacent on QWERTY) as a typo-like twist on "task"; also Danish/Norwegian
for "quick". The crates.io name `rask` is taken (an abandoned toy Scheme, 2020), so the
crate is published under another name (e.g. `rask-cli`, exact name left open) while the
binary is `rask`.

## Goals (in priority order)

1. Tasks are defined in KDL (v2).
2. Tasks and their inputs (flags, options, arguments) can be chosen interactively;
   everything can also be given up front on the command line.
3. Tasks declare inputs, and input values control what the task executes.
4. Works well for both humans and coding agents.
5. Git hooks integration.
6. Clean log output when tasks run in parallel (design deferred; see below).
7. Scaffolding of config for well-known commands.

## Non-goals (v1)

- Task dependencies (wanted eventually, not in v1).
- Running multiple tasks from one CLI invocation (`rask lint fmt`). Not wanted.
- Passing changed files into tasks (hook `changed` filter is a condition only; see below).
- Windows support and config backward compatibility guarantees.

## Anti-goals

- Inventing a bespoke template syntax.
- Hidden rules a reader cannot see from the lines in front of them.
- Prompting when nobody can answer: rask must never block on interactive input when
  run by an agent or from a git hook.

## Approaches considered

| | Go | Rust (**chosen**) |
|---|---|---|
| KDL v2 | community libs only (gokdl2, go2kdl); maturity unclear | official `kdl` crate, v2 by default, good diagnostics |
| Templates | `text/template` stdlib, matches original sketch exactly | no stdlib engine; candidates include minijinja, tera, handlebars, gtmpl (Go-template port, poorly maintained) |
| Interactive UI | Charm (huh/bubbletea/lipgloss), excellent | inquire / ratatui, adequate |

Zig and TypeScript/Bun were dropped: Zig lacks mature KDL v2 and template libraries;
TS/Bun is weaker for single-binary distribution and startup latency (matters for hooks).

The author chose **Rust**. Later, the syntax discussion removed the need for a template
engine (see "Template engine" below).

## Configuration

File: `rask.kdl` (KDL v2). This is a POC: the syntax may change freely later.

```kdl
task lint desc="run lint command" {
  run "npx oxlint"
}

task fmt desc="format files" {
  flag write desc="overwrite files"
  option config string default=#null desc="path to config file"
  option mode string default="check" desc="run mode" {
    choices check fix
  }
  arg paths string variadic=#true default="src/" desc="files to format"

  run "npx oxfmt" {
    opt "--overwrite" if=write
    opt "--config" (var)config
    pos (var)paths
  }
}

task test desc="run tests" {
  flag release desc="test in release mode"
  flag nocapture desc="show test output"
  arg filter string default=#null desc="test name filter"

  run "cargo test" {
    opt "--release" if=release
    pos (var)filter
    opt "--" "--nocapture" if=nocapture
  }
}

hook pre-commit parallel=#true {
  call lint
  call fmt "src/" write=#true config="oxfmt.json"
  changed "**/*.{js,jsx,ts,tsx}"
}
```

- `rask fmt --write --config oxfmt.json a.ts b.ts` runs
  `npx oxfmt --overwrite --config oxfmt.json a.ts b.ts`.
- `rask fmt` runs `npx oxfmt src/`.

### Syntax principles (agreed)

- Readability first, especially of a few lines seen in a PR diff: everything that affects
  what runs must be visible locally, with no action-at-a-distance rules. Each line should
  say what it is on its own (fixed node names, not user-chosen names as node names).
- Writing ease means "hard to get wrong" (regular structure, invalid states
  unrepresentable, errors that suggest the fix), not brevity. Simple tasks must stay one
  line.
- Use KDL's own features (node nesting, properties, type annotations, `#null`,
  multi-line strings) rather than string templating.

### Task inputs (decided)

Declared one per line, before `run` (inputs → behavior reading order). Inputs (the
interface) are kept separate from `run` (the body); declaring inputs inline in `run` was
tried and found less readable.

| Node | CLI form | Notes |
|---|---|---|
| `flag <name> desc=...` | `--name` | Boolean switch. No type, no default: always off unless given. A default-on behavior is expressed with an inverse name (e.g. `flag no-cache`). |
| `option <name> <type> [default=...] desc=...` | `--name <value>` | Named, takes a value. |
| `arg <name> <type> [default=...] [variadic=#true] desc=...` | positional | Positional, takes a value. |

Shared rules for `option` and `arg`:

- Types: `string`, `int`.
- No `default` → required. `default=<value>` → optional with that value.
  `default=#null` → optional, and when omitted every `opt`/`pos` that references it is
  dropped from the command. There is no `required` property.
- `choices` child node lists allowed values (KDL properties cannot hold lists); the
  interactive UI shows them as a selection.

Ordering constraints for `arg` (config errors, inherent to positional parsing): optional
args must come after required ones; a variadic arg must be last.

Flags, options and args share one name space per task (a name may be declared once).

### `run` (decided)

- `run "<base command>"`, optionally with children that append to the command **in written
  order** (no reordering), so dynamic parts can sit between the command and trailing parts.
- `opt <values>... [if=<flag> | unless=<flag>]` — command-side option(s), e.g. `opt "--overwrite" if=write`,
  `opt "--config" (var)config`.
- `pos <values>... [if=<flag> | unless=<flag>]` — command-side positional value(s), e.g. `pos (var)paths`.
- Naming rule: full words (`flag`/`option`/`arg`) are rask's inputs; abbreviations
  (`opt`/`pos`) are what is passed to the command. Command-side `opt` covers both rask
  flags and options because, to the command, both are dash-prefixed options.
- Behavior (identical for `opt` and `pos`):
  - `(var)<name>` references an input (KDL type annotation; no template engine).
  - if any referenced input is `#null` (omitted optional), the whole node is dropped;
  - `if=<flag>` includes the node only when that flag is set; `unless=<flag>` only when it
    is not (see the `unless=` design; a node takes at most one of them);
  - a variadic input expands to one argv element per value;
  - every appended value is shell-quoted.
- Multiple `run` nodes run sequentially and stop at the first failure (parallel-by-default
  was considered and withdrawn). Parallel `run` within a task is future work.

### Template engine and escape hatches (decided: none in v1)

No template engine and no environment-variable passing of inputs in v1. Cases that
structure cannot express (pipes combined with conditionals, etc.) are simply not
supported in v1. `upon` is the author's candidate if an engine is ever added; passing
`--`-trailing raw arguments through to the command is another possible future escape hatch.

### Hooks (decided)

- `hook <git-hook-name> parallel=<bool> { ... }` — for git hooks only, not a general
  task-grouping mechanism.
- Children `call <name> <arg values>... <flag-or-option>=<value>...` list tasks to run,
  mirroring the CLI (`rask fmt src/ --write --config oxfmt.json`).
- `changed "<glob>"` is a **condition**: if no staged file matches, the hook is skipped.
  Matching does not narrow what the tasks operate on. (Passing files to tasks is future work.)
- `rask hook install` writes a shim into `.git/hooks/<name>` that calls
  `rask hook run <name>`.

## CLI behavior

- `rask <task> [args...] [--flag] [--option value]...` runs a task (no `run` subcommand;
  this is a deliberate ergonomic point).
- rask's own commands are ordinary subcommands (`rask init`, `rask hook install`, ...); hook management is grouped under the single noun `hook` (`hook install`, `hook run`) (decided by the author).
  When a task name collides with a built-in (decided by the author):
  - `rask <name>` prints a warning to stderr and runs the **built-in**;
  - the global `--task` option forces task resolution: `rask --task <name>`.
  - The behavior may later differ between humans and agents (e.g. erroring instead of
    running the built-in in non-TTY runs, so unattended runs never "succeed" doing the
    wrong thing). Not in v1.
  - Built-in names are not final (e.g. `init` may become `scaffold` to reduce collisions).
- `rask` with no task:
  - **Human (TTY):** interactive UI — pick a task, then fill in its inputs.
  - **Agent / non-TTY:** print the task list as JSON to **stderr** and exit non-zero.
    The JSON includes task name, desc, and every flag/option/arg (kind, name, type,
    default, required, variadic, choices, desc), enough to construct a valid invocation.
- Human vs agent detection is by TTY, with an explicit override flag
  (e.g. `--no-interactive` / `--json`).

## Log output (deferred)

Out of scope for the initial plan. The author wants to think through sequential and
parallel output separately before deciding. Notes from the discussion, as input only:

- Leading idea for TTY: live progress per task while running; when done, show output of
  failed tasks. A way to see output of successful tasks must remain (opt-in vs. opt-out
  undecided).
- Leading idea for non-TTY (agent, hook): buffer each task's output and print it grouped,
  in completion order, without color/spinners.

Until then, the builder should use the simplest output that does not interleave lines
from parallel tasks.

## Scaffolding (decided in part)

Two modes:

1. Inspect the project (`package.json`, `Cargo.toml`, ...) and generate tasks for detected
   well-known tools.
2. Generate config for tools the user names explicitly (e.g. oxlint).

**Undecided by the author:** whether both modes share one subcommand. Lowest priority;
built last.

## Designer's calls (correctable)

- Config is discovered by searching upward from cwd for `rask.kdl`; tasks run with the
  config file's directory as cwd.
- The base command string is executed via `sh -e -c` (appended values are quoted), so
  multi-line strings act as fail-fast scripts.
- `--dry-run` prints the exact command(s) a task would run with the given inputs. This
  answers "what exactly runs?" better than any syntax can.
- `run` children reject wrong names with a fix suggestion (e.g. `option` inside `run` →
  "did you mean `opt`?"). No KDL v1 detection or hints (decided by the author).
- A `(var)` reference to an undeclared input, or `if=`/`unless=` naming a non-flag, is a
  config error.
- Parallel hook execution runs all tasks to completion even if one fails; the hook exits
  non-zero if any failed.
- `changed` is evaluated against staged files (`git diff --cached --name-only`); in v1 it
  is only meaningful for `pre-commit`, and using it on other hooks is a config error.
- Hooks always resolve their `call` entries as tasks (never built-ins).
- In the agent JSON listing, a task whose name collides with a built-in shows its
  invocation with `--task`.
- `rask hook install` refuses to overwrite an existing non-rask hook without `--force`.
- Config errors are reported with source spans (via the `kdl` crate's miette diagnostics).

## Future ideas (not in v1)

- A config check command that validates `rask.kdl` (including tasks shadowing built-ins).

## Open (author's call)

- Whether scaffolding's two modes share one subcommand.
- crates.io crate name (binary is `rask`).

## Left to the builder

- Crate choices for interactive UI, progress display, process management (e.g. inquire,
  indicatif, tokio vs. threads).
- JSON schema field names and exact exit code for the agent listing.
- Initial set of scaffold presets.
