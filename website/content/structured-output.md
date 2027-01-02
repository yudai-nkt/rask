---
title: Structured output
description: The task list rask prints for programs when no task is given — when it is printed, and its format.
weight: 40
---

```text
rask [--no-interactive]
rask [--no-interactive] <group>
```

The list of tasks, for programs, printed by [`rask`](cli.md#rask) when no task is given
and rask does not prompt.

- It is printed instead of the picker when stdin or stderr is not a terminal, or with
  `--no-interactive`.
- With a group, it lists only that group's tasks.
- It is JSON, on stderr. rask then exits with status 2.
- Keys are printed in alphabetical order; their order carries no meaning.

## Example

For a group `fmt` with a task `rust` that has a flag `check`:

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

## Tasks

`tasks` is a list of tasks, in the order they are declared.

| Key | Value |
|---|---|
| `name` | The task as typed after `rask`: `fmt rust` for the task `rust` in the group `fmt`. |
| `desc` | The task's `desc`, or `null`. |
| `invocation` | The command that runs the task. It uses `rask --task` when the name matches a built-in command. |
| `inputs` | The task's inputs, in the order they are declared. |

## Inputs

| Key | Value |
|---|---|
| `kind` | `flag`, `opt` or `pos`. |
| `name` | The input's name. |
| `cli` | How the input is written on the command line: `--check`, `--config <config>`, `<paths>...`. |
| `type` | `string` or `int`; `null` for a flag. |
| `required` | Whether the input must be given; `false` for a flag. |
| `default` | `false` for a flag. For an `opt` or `pos`, its default value as a string (also for an `int` input), a list of one string for a variadic `pos`, or `null` when it has none. |
| `variadic` | Whether the input takes one or more values. |
| `choices` | The values the input accepts, or `[]` for any value. |
| `desc` | The input's `desc`, or `null`. |
