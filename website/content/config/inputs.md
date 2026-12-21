---
title: Inputs
description: The flag, option and arg nodes — a task's command-line interface — and choices.
weight: 20
---

Inputs are a task's command-line interface: `flag`, `option` and `arg`. By convention
they come first in the task.

```kdl
task fmt desc="format files" {
  flag write desc="overwrite files"
  option config string default=#null desc="path to a config file"
  option mode string default="check" desc="run mode" {
    choices check fix
  }
  arg paths string variadic=#true default="src/" desc="files to format"

  run "fmt-tool" {
    opt "--overwrite" if=write
    opt "--config" (var)config
    opt "--mode" (var)mode
    pos (var)paths
  }
}
```

`rask fmt --write --config fmt.json a.ts b.ts` runs
`fmt-tool --overwrite --config fmt.json --mode check a.ts b.ts`, and `rask fmt` runs
`fmt-tool --mode check src/`.

| Node | On the command line | Takes |
|---|---|---|
| `flag <name>` | `--name` | nothing: a switch, off unless given |
| `option <name> <type>` | `--name <value>` | a value |
| `arg <name> <type>` | a positional value | a value |

Flags, options and args share one namespace per task: no two inputs of a task can have
the same name. How a task uses its inputs is described with the nodes that refer to them:
[`opt` and `pos`](run.md), [`env`](env.md).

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
  [`opt`, `pos`](run.md#conditions-if-and-unless) and [`env`](env.md).

## option

```text
option <name> <type> [default=<value>] [desc="..."] {
  choices <value>...
}
```

A value given by name: `--name <value>`.

| Argument | Meaning |
|---|---|
| `name` | The option's name: `--name` on the command line. |
| `type` | `string` or `int`. An `int` option rejects values that are not integers. |

| Property | Meaning | If omitted |
|---|---|---|
| `default` | A value makes the option optional, with that value. `#null` makes it optional with no value; see [when a value is left out](#when-a-value-is-left-out). | The option is required. |
| `desc` | Shown in `--help` and the picker. | No description. |

| Child | Meaning |
|---|---|
| [`choices`](#choices) | The values the option accepts. |

## arg

```text
arg <name> <type> [default=<value>] [variadic=#true] [desc="..."] {
  choices <value>...
}
```

A positional value. Args are filled in the order they are declared.

| Argument | Meaning |
|---|---|
| `name` | The arg's name, used to refer to it and shown in `--help`. |
| `type` | `string` or `int`. An `int` arg rejects values that are not integers. |

| Property | Meaning | If omitted |
|---|---|---|
| `default` | As on `option`. A variadic arg's default is a single value. | The arg is required. |
| `variadic` | `#true`: the arg takes one or more values. | One value. |
| `desc` | Shown in `--help` and the picker. | No description. |

| Child | Meaning |
|---|---|
| [`choices`](#choices) | The values the arg accepts. |

- Required args must come before optional ones.
- A variadic arg must be the last arg.

## choices

```text
choices <value>...
```

A child of `option` or `arg` that limits it to the listed values. The picker offers them
as a list.

| Argument | Meaning |
|---|---|
| `value`... | The accepted values, each a string or an int matching the input's type. |

- A `default` must be one of the choices.

```kdl
option mode string default="check" {
  choices check fix
}
```

## When a value is left out

The `default` property of an option or arg decides what happens when it is not given:

| `default` | The input is | When it is left out |
|---|---|---|
| not set | required | In a terminal, rask asks for the value; otherwise it fails with `missing required input: <name>`. |
| `default=<value>` | optional | It has that value. |
| `default=#null` | optional | It has no value: every `opt`, `pos` or `env` that refers to it is dropped. |

`option config string default=#null` with `opt "--config" (var)config` passes
`--config <path>` only when `--config` is given.
