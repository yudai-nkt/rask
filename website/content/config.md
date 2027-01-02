---
title: Configuration
description: Every node of rask.kdl — task, group, hook, inputs, run, arg, env, call, changed — and the rules they share.
weight: 20
---

rask reads `rask.kdl` from the current directory or the nearest parent. The file is
[KDL v2](https://kdl.dev). At the top level it holds `task`, `group` and `hook` nodes.

```text
task <name>                   a task, run as rask <name>
├── flag, opt, pos            its command-line inputs
│   └── choices               the values an opt or pos accepts
├── env                       an environment variable for its commands
├── run "<command>"           a command to run
│   └── arg                   words appended to the command
└── call <task>               another task to run
group <name>                  tasks under a shared first word
└── task <name>
hook <git-hook>               tasks to run from a git hook
├── call <task>
└── changed "<glob>"
```

## task

```text
task <name> [desc="..."] {
  flag | opt | pos ...
  env ...
  run | call ...
}
```

A task, run as `rask <name>`, or as `rask <group> <name>` inside a [group](#group).

| Argument | Meaning |
|---|---|
| `name` | What is typed after `rask`. It cannot contain `.`, and it must be unique among top-level tasks and groups. |

| Property | Meaning | If omitted |
|---|---|---|
| `desc` | Shown in `--help`, in the picker and in the [structured output](structured-output.md). | No description. |

| Child | Meaning |
|---|---|
| [`flag`](#flag), [`opt`](#opt), [`pos`](#pos) | The task's command-line inputs. |
| [`env`](#env) | An environment variable for the task's commands. |
| [`run`](#run) | A step: a command to run. |
| [`call`](#call) | A step: another task to run. |

- A task needs at least one `run` or `call`.
- Steps run in written order and stop at the first one that fails; the task's exit
  status is that step's.
- Only the steps depend on their order: every `env` applies before the first step,
  wherever it is written.
- All inputs of a task share one namespace: no two inputs can have the same name.

## group

```text
group <name> [desc="..."] {
  task <name> { ... }
  ...
}
```

Tasks under a shared first word, run as `rask <group> <task>`.

| Argument | Meaning |
|---|---|
| `name` | The first word of its tasks' commands. It cannot contain `.`, and a group and a top-level task cannot share a name. |

| Property | Meaning | If omitted |
|---|---|---|
| `desc` | Shown in `rask <group> --help`. | No description. |

| Child | Meaning |
|---|---|
| [`task`](#task) | A task of the group. At least one. |

- A group holds only `task` nodes. It has no inputs, `env` or steps of its own, and
  groups cannot be nested.
- A [`call`](#call) names a task in a group as `<group>.<task>`; inside the group, the
  bare `<task>` means the task of the same group.
- A task in a group can call only tasks of the same group.

## hook

```text
hook <git-hook-name> [parallel=#true] {
  call <task> ...
  changed "<glob>"
}
```

Tasks to run from a git hook. See [`rask hook install`](cli.md#rask-hook-install) and
[`rask hook run`](cli.md#rask-hook-run).

| Argument | Meaning |
|---|---|
| `git-hook-name` | One of git's hooks (`pre-commit`, `pre-push`, `commit-msg`, ...). Each hook may be declared once. |

| Property | Meaning | If omitted |
|---|---|---|
| `parallel` | `#true`: run the tasks at the same time. Each task's output is printed in one piece under a `==> <task>` header when it finishes. | The tasks run one after another. |

| Child | Meaning |
|---|---|
| [`call`](#call) | A task to run. |
| [`changed`](#changed) | Skip the hook unless a staged file matches a glob (`pre-commit` only). |

- All the tasks run even if one fails. The hook fails (exit status 1) if any of its
  tasks failed.
- Calls in a hook are written from the top level, so a task in a group is
  `call <group>.<task>`.
- The values given to a hook's calls are checked when the hook runs; see
  [errors](#errors).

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
- A flag is never a value: `(var)` cannot name it. Commands use it through
  [`if=` and `unless=`](#conditions).

## opt

```text
opt <name> <type> [default=<value>] [desc="..."] {
  choices <value>...
}
```

A value given by name: `--name <value>` or `--name=<value>`.

| Argument | Meaning |
|---|---|
| `name` | The opt's name: `--name` on the command line. |
| `type` | `string` or `int`. An `int` opt rejects values that are not integers. |

| Property | Meaning | If omitted |
|---|---|---|
| `default` | A value makes the opt optional, with that value. `#null` makes it optional with no value; see [left-out values](#left-out-values). | The opt is required. |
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

A positional value.

| Argument | Meaning |
|---|---|
| `name` | The pos's name, used to refer to it and shown in `--help`. |
| `type` | `string` or `int`. An `int` pos rejects values that are not integers. |

| Property | Meaning | If omitted |
|---|---|---|
| `default` | As on [`opt`](#opt). A variadic pos's default is a single value. | The pos is required. |
| `variadic` | `#true`: the pos takes one or more values. | One value. |
| `desc` | Shown in `--help` and the picker. | No description. |

| Child | Meaning |
|---|---|
| [`choices`](#choices) | The values the pos accepts. |

- `pos` inputs are filled in the order they are declared.
- Required `pos` inputs must come before optional ones.
- A variadic `pos` must be the last `pos`.

## choices

```text
choices <value>...
```

A child of [`opt`](#opt) or [`pos`](#pos) that limits it to the listed values. The
picker offers them as a list.

| Argument | Meaning |
|---|---|
| `value`... | The accepted values, each a string or an int matching the input's type. |

- A `default` must be one of the choices.

## run

```text
run "<command>" {
  arg ...
}
```

A step that runs a command.

| Argument | Meaning |
|---|---|
| `command` | One command string, run with `sh -e -c` from the directory that holds `rask.kdl`. It is passed to the shell as written, so pipes, `&&` and globs work in it. |

`run` takes no properties.

| Child | Meaning |
|---|---|
| [`arg`](#arg) | Words appended to the command. |

- The children's words are appended to the command in written order.

## arg

```text
arg <value>... [if=<flag> | unless=<flag>]
```

A child of [`run`](#run) that appends words to the command.

| Argument | Meaning |
|---|---|
| `value`... | One or more [values](#values), each appended as one word. |

| Property | Meaning | If omitted |
|---|---|---|
| `if` | Keep the node only when this flag of the task is set; see [conditions](#conditions). | Always kept. |
| `unless` | Keep the node only when this flag of the task is not set; see [conditions](#conditions). | Always kept. |

`arg` has no children.

- Every appended value is shell-quoted: a value with spaces stays one argument.
- A variadic `pos` expands to one word per value.
- If any `(var)` in the node refers to an input with no value, the whole node is dropped;
  see [left-out values](#left-out-values).

## env

```text
env <NAME> <value> [if=<flag> | unless=<flag>]
env <NAME> default=<value> [if=<flag> | unless=<flag>]
```

An environment variable for the task's commands, including the tasks it calls.

| Argument | Meaning |
|---|---|
| `NAME` | The variable's name: letters, digits and `_`, not starting with a digit. A variable may be declared once per task. |
| `value` | The [value](#values) to set. Give either this or `default=`, not both. |

| Property | Meaning | If omitted |
|---|---|---|
| `default` | A [value](#values) set only when the variable is not already set or is empty. | The variable is always set. |
| `if` | Set the variable only when this flag of the task is set; see [conditions](#conditions). | Always set. |
| `unless` | Set the variable only when this flag of the task is not set; see [conditions](#conditions). | Always set. |

`env` has no children.

- Wherever it is written in the task, `env` applies before the first step.
- Lines are applied in written order, so a later `(cmd)` sees the variables set before
  it.
- A called task gets the caller's variables; what it sets with `env` stays inside that
  call.
- If the `(var)` value refers to an input with no value, the line is dropped; see
  [left-out values](#left-out-values).

## call

```text
call <task> [<pos value>...] [<flag>=#true|#false] [<opt>=<value>]
```

A step that runs another task, as if it were typed on the command line with these inputs.

| Argument | Meaning |
|---|---|
| `task` | The task to run. A task in a group is `<group>.<task>`, or the bare `<task>` from inside the same group; see [group](#group). |
| `pos value`... | Values for the called task's `pos` inputs, in order. Those left out take their defaults; required ones must be given. |

| Property | Meaning | If omitted |
|---|---|---|
| `<flag>=#true` or `#false` | Sets a flag of the called task. | The flag is not set. |
| `<opt>=<value>` | Sets an `opt` of the called task; a string or an int. | The opt's default; a required opt must be given. |

`call` has no children.

- The called task must exist and the properties must name its flags and opts.
- In a task, the call must give the called task's required inputs. In a hook, the values
  are checked when the hook runs; see [errors](#errors).
- A task cannot call itself, directly or through other tasks.
- The called task gets the caller's environment variables; what it sets with `env` stays
  inside it.

## changed

```text
changed "<glob>"
```

A child of [`hook`](#hook) that skips the hook when no staged file matches the glob. Only
in `pre-commit`.

| Argument | Meaning |
|---|---|
| `glob` | A glob such as `**/*.rs`, matched against paths relative to the directory of `rask.kdl`. |

`changed` takes no properties and has no children.

## Values

A value in [`arg`](#arg) or [`env`](#env) is one of:

| Value | Gives | In `arg` | In `env` |
|---|---|---|---|
| a string or an int | That value. | yes | yes |
| `(var)<name>` | The value of an `opt` or `pos` input of the task. | yes | yes, except a variadic `pos` |
| `(cmd)"<command>"` | The standard output of a shell command, with trailing newlines removed. If the command fails, the task fails. In `default=`, it runs only when the value is needed. | no | yes |

- `(var)` cannot name a flag.

## Conditions

`if=<flag>` keeps an [`arg`](#arg) or [`env`](#env) node only when the flag is set;
`unless=<flag>` only when it is not.

- A node takes at most one of `if` and `unless`.
- The flag must be a flag of the task.

## Left-out values

The `default` property of an [`opt`](#opt) or [`pos`](#pos) decides what happens when it
is not given:

| `default` | The input is | When it is left out |
|---|---|---|
| not set | required | In a terminal, rask asks for the value; otherwise it fails with `missing required input: <name>`. |
| `default=<value>` | optional | It has that value. |
| `default=#null` | optional | It has no value: every `arg` or `env` that refers to it with `(var)` is dropped. |

## Errors

- Mistakes in the file — an unknown node, a reference to an undeclared input, a call to
  a task that does not exist — are reported when rask loads it, before anything runs,
  with their location in the file. Every mistake is reported at once, except when the
  file is not valid KDL: then only its syntax errors are reported.
- The exceptions are in hooks: the input values of a hook's calls and the `changed` glob
  are checked when the hook runs.
- [`rask doctor`](cli.md#rask-doctor) reports all of these, the hook ones included,
  without running anything.
