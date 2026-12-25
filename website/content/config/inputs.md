---
title: Inputs
description: The flag, opt and pos nodes — a task's command-line interface — and choices.
weight: 20
---

Inputs are a task's command-line interface: `flag`, `opt` and `pos`. By convention
they come first in the task.

```kdl
task fmt desc="format files" {
  flag write desc="overwrite files"
  opt config string default=#null desc="path to a config file"
  opt mode string default="check" desc="run mode" {
    choices check fix
  }
  pos paths string variadic=#true default="src/" desc="files to format"

  run "fmt-tool" {
    arg "--overwrite" if=write
    arg "--config" (var)config
    arg "--mode" (var)mode
    arg (var)paths
  }
}
```

`rask fmt --write --config fmt.json a.ts b.ts` runs
`fmt-tool --overwrite --config fmt.json --mode check a.ts b.ts`, and `rask fmt` runs
`fmt-tool --mode check src/`.

| Node | On the command line | Takes |
|---|---|---|
| `flag <name>` | `--name` | nothing: a switch, off unless given |
| `opt <name> <type>` | `--name <value>` | a value |
| `pos <name> <type>` | a positional value | a value |

All inputs of a task share one namespace: no two inputs of a task can have
the same name. How a task uses its inputs is described with the nodes that refer to them:
[`arg`](run.md), [`env`](env.md).

## flag

```text
flag <name> [desc="..."]
```

A switch, off unless `--name` is given.

| Argument | Meaning |
|---|---|
| `name` | The flag's name: `--name` on the command line. |

| Property | Meaning | If omitted |
|---|---|---|
| `desc` | Shown in `--help` and the picker. | No description. |

- A flag has no type, no default and no children.
- For a behavior that is on by default, name the flag for turning it off (for example
  `flag no-cache`).
- A flag is never a value. Commands use it through `if=` and `unless=` on
  [`arg`](run.md#conditions-if-and-unless) and [`env`](env.md).

## opt

```text
opt <name> <type> [default=<value>] [desc="..."] {
  choices <value>...
}
```

A value given by name: `--name <value>`.

| Argument | Meaning |
|---|---|
| `name` | The opt's name: `--name` on the command line. |
| `type` | `string` or `int`. An `int` opt rejects values that are not integers. |

| Property | Meaning | If omitted |
|---|---|---|
| `default` | A value makes the opt optional, with that value. `#null` makes it optional with no value; see [when a value is left out](#when-a-value-is-left-out). | The opt is required. |
| `desc` | Shown in `--help` and the picker. | No description. |

| Child | Meaning |
|---|---|
| [`choices`](#choices) | The values the opt accepts. |

## pos

```text
pos <name> <type> [default=<value>] [variadic=#true] [desc="..."] {
  choices <value>...
}
```

A positional value. `pos` inputs are filled in the order they are declared.

| Argument | Meaning |
|---|---|
| `name` | The pos's name, used to refer to it and shown in `--help`. |
| `type` | `string` or `int`. An `int` pos rejects values that are not integers. |

| Property | Meaning | If omitted |
|---|---|---|
| `default` | As on `opt`. A variadic pos's default is a single value. | The pos is required. |
| `variadic` | `#true`: the pos takes one or more values. | One value. |
| `desc` | Shown in `--help` and the picker. | No description. |

| Child | Meaning |
|---|---|
| [`choices`](#choices) | The values the pos accepts. |

- Required `pos` inputs must come before optional ones.
- A variadic `pos` must be the last `pos`.

## choices

```text
choices <value>...
```

A child of `opt` or `pos` that limits it to the listed values. The picker offers them
as a list.

| Argument | Meaning |
|---|---|
| `value`... | The accepted values, each a string or an int matching the input's type. |

- A `default` must be one of the choices.

```kdl
opt mode string default="check" {
  choices check fix
}
```

## When a value is left out

The `default` property of an `opt` or `pos` decides what happens when it is not given:

| `default` | The input is | When it is left out |
|---|---|---|
| not set | required | In a terminal, rask asks for the value; otherwise it fails with `missing required input: <name>`. |
| `default=<value>` | optional | It has that value. |
| `default=#null` | optional | It has no value: every `arg` or `env` that refers to it is dropped. |

`opt config string default=#null` with `arg "--config" (var)config` passes
`--config <path>` only when `--config` is given.
