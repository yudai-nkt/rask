---
title: Coding agents
description: How a coding agent finds the tasks of a rask.kdl and runs them — the structured output, inputs that fail at once, --dry-run — and this documentation as Markdown.
weight: 40
---

An agent uses the same `rask.kdl` as people. Outside a terminal, rask never prompts: it
describes its tasks in [structured output](structured-output.md) and fails at once when
an input is missing or wrong. This page uses the project of
[Getting started](getting-started.md).

## Finding the tasks

Run `rask` with no task:

```console
$ rask
```

In an agent's shell, which is not a terminal, rask prints its tasks as structured output
on stderr instead of showing a picker, and exits with status 2. Each task says how to run
it and what inputs it takes (trimmed):

```json
{
  "tasks": [
    {
      "desc": "run tests",
      "inputs": [
        {
          "choices": [],
          "cli": "--release",
          "default": false,
          "desc": "test in release mode",
          "kind": "flag",
          "name": "release",
          "required": false,
          "type": null,
          "variadic": false
        },
        {
          "choices": [
            "error",
            "warn",
            "info",
            "debug"
          ],
          "cli": "--log <log>",
          "default": "warn",
          "desc": "log level while testing",
          "kind": "opt",
          "name": "log",
          "required": false,
          "type": "string",
          "variadic": false
        }
      ],
      "invocation": "rask test",
      "name": "test"
    }
  ]
}
```

`rask fmt` lists only the tasks of the group `fmt`. If the agent's shell is a terminal,
`rask --no-interactive` gives the same output.

## Running a task

The `invocation` of a task, followed by its inputs as their `cli` shows them, runs it:

```console
$ rask test --release --log debug
```

A missing required input is not asked for: rask stops before running anything and exits
with status 2. For a task with a required `opt env`:

```text
rask: missing required input: env
```

A value outside the `choices` stops it the same way:

```text
rask: `trace` is not allowed for `log` (choices: error, warn, info, debug)
```

## Checking before running

`--dry-run` before the task name prints the commands instead of running them:

```console
$ rask --dry-run test --release parse
export RUST_LOG=warn
cargo test --release parse
```

## This documentation

Every page of this site is also published as Markdown. [llms.txt](https://yudai-nkt.github.io/rask/llms.txt) lists
them, and [llms-full.txt](https://yudai-nkt.github.io/rask/llms-full.txt) has all of them in one file.

Reference: [structured output](structured-output.md), [rask](cli.md#rask),
[dry-run output](cli.md#dry-run-output), [exit status](cli.md#exit-status).
