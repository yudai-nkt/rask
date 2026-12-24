---
title: Why KDL?
description: What KDL is, why rask is configured in it, and the same tasks written in TOML and YAML for comparison.
weight: 50
---

## KDL in a minute

Below is a minimal [KDL](https://kdl.dev) document showcasing what rask finds useful:

```kdl
parent arg0 (type-annotation)arg1 /- arg2 key=value {
  child #"raw string supported: e.g., " an \"#
  child """
  multiline
  string
  """
}
```

In short, a document

- has zero or more nodes, each of which has a string name, optionally followed by variadic number of arguments, key-value properties, and child nodes,
- has slashdash comments, which comment out the next component only,
- lets a node or a value carry a type annotation, a parenthesized name prefixed to it,
- supports raw strings and multi-line strings, and
- allows duplicated node names.

For more information, see KDL's [overview](https://kdl.dev/#overview) and [specification](https://kdl.dev/spec).

## Why it fits rask

A task runner's configuration is mostly commands and the words that go into them. KDL
lets each of those be one node, so the file reads top to bottom as what will run:

- **The first word says what a line is.** `flag`, `run`, `opt`, `call`: the kind of every
  line is the node name, not a key among others or a `type:` field.
- **Order is kept.** A task's steps, the words of a command and positional args all
  depend on order. KDL children are ordered and may repeat, so several `run` and `call`
  steps, or several `opt` words, are written one after another.
- **Arguments and properties are different things.** The value of a node goes in
  arguments (`opt "--diff"`); what modifies it goes in properties (`if=check`).
- **References are values, not string syntax.** `(var)paths` is a value annotated as a
  reference to an input. There is no `${...}` to escape, and rask can check every
  reference when it loads the file.
- **`#null` exists.** `default=#null` makes an input optional with no value at all;
  TOML has no null.
- **No surprises from indentation or implicit types.** A misplaced space does not move
  a line into another block, and `no` is a string, not a boolean.

These points share one root. TOML and YAML describe data as tables: every value sits under
a key, and a key appears once in its table, so a sequence has to become a list of small
tables. KDL describes a tree of nodes, where each node is a name with values, and nodes of
the same name may follow one another in order. A task runner's configuration is a
sequence of commands and their words, which is a tree of nodes rather than a table.

## The same tasks in TOML and YAML

Here are two tasks in `rask.kdl`: a formatter with a check mode, and a `check` task that
calls it and then runs the tests.

```kdl
task fmt desc="format shell scripts" {
  flag check desc="only check formatting; do not write"
  arg paths string variadic=#true default="scripts" desc="files to format"

  run "shfmt" {
    opt "--diff" if=check
    opt "--write" unless=check
    pos (var)paths
  }
}

task check desc="run every check" {
  call fmt check=#true
  run "cargo test"
}
```

rask reads only KDL. The TOML and YAML below are the most direct translations we could
write, to show what the same information looks like in each.

In TOML, inputs and steps need arrays of tables to keep their order, and each step needs
a key to say whether it is a `run` or a `call`:

```toml
[tasks.fmt]
desc = "format shell scripts"

[[tasks.fmt.inputs]]
flag = "check"
desc = "only check formatting; do not write"

[[tasks.fmt.inputs]]
arg = "paths"
type = "string"
variadic = true
default = "scripts"
desc = "files to format"

[[tasks.fmt.steps]]
run = "shfmt"
words = [
  { opt = "--diff", if = "check" },
  { opt = "--write", unless = "check" },
  { pos = { var = "paths" } },
]

[tasks.check]
desc = "run every check"

[[tasks.check.steps]]
call = "fmt"
with = { check = true }

[[tasks.check.steps]]
run = "cargo test"
```

In YAML, the structure is in the indentation, and the same lists become lists of maps:

```yaml
tasks:
  fmt:
    desc: format shell scripts
    inputs:
      - flag: check
        desc: only check formatting; do not write
      - arg: paths
        type: string
        variadic: true
        default: scripts
        desc: files to format
    steps:
      - run: shfmt
        words:
          - opt: --diff
            if: check
          - opt: --write
            unless: check
          - pos: { var: paths }
  check:
    desc: run every check
    steps:
      - call: fmt
        with:
          check: true
      - run: cargo test
```

What the comparison shows:

- **Length.** A node holds a command and its modifiers on one line, while a table spreads
  them over a line per key, so the TOML and YAML tend to run longer for the same content.
- **Where a step starts.** In KDL every step is one line that starts with `run` or
  `call`. In TOML each step is a `[[tasks.<name>.steps]]` header whose kind is found in
  the keys below it; in YAML it is a `-` whose kind is the first key.
- **The command line.** `run "shfmt" { opt "--diff" if=check ... }` keeps a command and
  its words together, in order. TOML and YAML need a separate `words` list of small maps.
- **Keeping the shape in your head.** TOML repeats the full path
  (`tasks.fmt.steps`) for every entry; YAML depends on getting each indentation level
  right, and a quoting slip such as `default: no` turns a string into a boolean in
  YAML 1.1 parsers.

TOML and YAML are more widely known, and their editor support is broader. rask makes up
for that with its error messages: a mistake in `rask.kdl` is reported with its location
before anything runs (see [Configuration](config/index.md)).
