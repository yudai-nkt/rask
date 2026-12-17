# rask — design

Date: 2026-12-18
Status: draft (awaiting approval)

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
2. Tasks, flags and arguments can be chosen interactively; everything can also be given
   up front on the command line.
3. Tasks declare flags, and flag values control what the task executes.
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

- Inventing a bespoke template syntax. rask uses an existing engine's syntax verbatim.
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

The author chose **Rust**. The template engine is **undecided** and is the author's call;
rask will follow whichever engine's syntax verbatim.

## Configuration

File: `rask.kdl` (KDL v2).

```kdl
task lint desc="run lint command" {
  run "npx oxlint"
}

task fmt desc="run format command" {
  run "npx oxfmt {{ if .write }}--overwrite{{ end }}"  // syntax depends on template engine (undecided)
  flags {
    write bool #false desc="overwrite files"
  }
}

hook pre-commit parallel=#true {
  task lint
  task fmt write=#true
  changed "**/*.{js,jsx,ts,tsx}"
}
```

### Tasks (decided)

- `task <name> desc="..." { ... }`.
- `run "<command template>"` — the command string is rendered by the template engine
  (undecided) with flag values in scope, then executed.
- `flags { <name> <type> <default> desc="..." }` — positional type and default.
  `desc` on flags is the designer's proposal (used by the interactive UI and JSON listing).

### Positional arguments

**Undecided by the author.** The API for positional args is not designed yet.

### Hooks (decided)

- `hook <git-hook-name> parallel=<bool> { ... }` — for git hooks only, not a general
  task-grouping mechanism.
- Children `task <name> <flag>=<value>...` list tasks to run, with flag values.
- `changed "<glob>"` is a **condition**: if no staged file matches, the hook is skipped.
  Matching does not narrow what the tasks operate on. (Passing files to tasks is future work.)
- `rask hooks install` writes a shim into `.git/hooks/<name>` that calls
  `rask hook run <name>`.

## CLI behavior

- `rask <task> [--flag[=value]]...` runs a task.
- `rask` with no task:
  - **Human (TTY):** interactive UI — pick a task, then fill in its flags.
  - **Agent / non-TTY:** print the task list as JSON to **stderr** and exit non-zero.
    The JSON includes task name, desc, and each flag's name/type/default/desc, enough for
    an agent to construct a valid invocation.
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
- Rendered commands are executed via `sh -c`.
- A task may have multiple `run` nodes; in v1 they run sequentially and stop at the first
  failure (decided by the author). Parallel `run` execution within a task is future work.
- Flag types in v1: `bool`, `string`, `int`. Bool flags: `--write` sets true,
  `--write=false` sets false. Others: `--name=value` or `--name value`.
- Undefined template variables are errors, to catch typos (if the chosen engine supports it).
- Parallel hook execution runs all tasks to completion even if one fails; the hook exits
  non-zero if any failed.
- `changed` is evaluated against staged files (`git diff --cached --name-only`); in v1 it
  is only meaningful for `pre-commit`, and using it on other hooks is a config error.
- `rask hooks install` refuses to overwrite an existing non-rask hook without `--force`.
- Config errors are reported with source spans (via the `kdl` crate's miette diagnostics).

## Open (author's call)

- Template engine.
- crates.io crate name (binary is `rask`).

## Left to the builder

- Crate choices for interactive UI, progress display, process management (e.g. inquire,
  indicatif, tokio vs. threads).
- JSON schema field names and exact exit code for the agent listing.
- Initial set of scaffold presets.
