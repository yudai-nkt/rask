---
title: run
description: The run node and its arg children — the commands a task runs and the words appended to them.
weight: 30
---

`run` is a step that runs a command. Its `arg` children append words to the command,
built from the task's inputs.

```kdl
task sh desc="format shell scripts" {
  flag check desc="only check formatting; do not write"

  run "shfmt" {
    arg "--diff" if=check
    arg "--write" unless=check
    arg "scripts"
  }
}
```

`rask sh` runs `shfmt --write scripts`; `rask sh --check` runs `shfmt --diff scripts`.

## run

```text
run "<command>" {
  arg <value>... [if=<flag> | unless=<flag>]
}
```

| Argument | Meaning |
|---|---|
| `command` | One command string, run with `sh -e -c` from the directory that holds `rask.kdl`. It is passed to the shell as written, so pipes, `&&` and globs work in it. |

`run` takes no properties.

| Child | Meaning |
|---|---|
| [`arg`](#arg) | Words for the command: options such as `--check`, or positional values such as file names. |

- The children's words are appended to the command in written order.
- A task may have several `run` nodes. They run one after another and stop at the first
  failure.

## arg

```text
arg <value>... [if=<flag> | unless=<flag>]
```

Appends words to the command, such as `--check`, `--config <path>` or file names.

| Argument | Meaning |
|---|---|
| `value`... | One or more [values](#values), each appended as one word. |

| Property | Meaning | If omitted |
|---|---|---|
| `if` | Keep the node only when this flag of the task is set. | Always kept. |
| `unless` | Keep the node only when this flag of the task is not set. | Always kept. |

A node takes at most one of `if` and `unless`; see
[conditions](#conditions-if-and-unless).

## Values

Each value of an `arg` is one of:

| Value | Appends |
|---|---|
| a string or an int | That value. |
| `(var)<name>` | The value of an `opt` or `pos` input of the task. A variadic `pos` expands to one word per value. |

- Every appended value is shell-quoted: a value with spaces stays one argument.
- If any `(var)` in a node refers to an input left out with `default=#null`, the whole
  node is dropped. See [when a value is left out](inputs.md#when-a-value-is-left-out).
- `(var)` cannot name a flag. A flag is never a value: to pass a flag through to the
  command, write `arg "--flag" if=<flag>`.

## Conditions: if and unless

`if=<flag>` keeps the node only when the flag is set; `unless=<flag>` only when it is not.
A node takes at most one of them, and it must name a flag of the task.

```kdl
run "cargo test" {
  arg "--release" if=release
}
```
