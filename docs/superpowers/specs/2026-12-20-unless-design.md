# `unless=` — design

Date: 2026-12-20
Status: approved

## Intent

Let a piece of a command, or an `env` line, apply only when a flag is **not** set. The
motivating case is shfmt: writing needs `-w` and checking needs `-d`, and with `-d -w`
together shfmt writes the files while reporting the diff. So `rask fmt sh --check` must drop
`-w`, which `if=` cannot express.

```kdl
task sh desc="format shell scripts" {
  flag check desc="only check formatting; do not write"
  run "shfmt" {
    opt "-d" if=check
    opt "-w" unless=check
    pos "scripts"
  }
}
```

## Goals

- `unless=<flag>` on `opt`, `pos` and `env`, wherever `if=<flag>` is allowed: the node
  applies only when that flag is off.

## Non-goals and anti-goals

- No expressions: no `(not)`, `and`/`or`, or comparisons. One fixed property name, one flag.
- No `unless=` on `call` (calls have no conditions at all).

## Approaches considered

| | Form | Verdict |
|---|---|---|
| A | `unless=<flag>` | **Chosen**: each line states its own condition; no operator. |
| B | `if=(not)<flag>` | Rejected: `(var)`/`(cmd)` say what a value is; `(not)` would be an operator and invites `(and)`/`(or)`. |
| C | `opt "-d" if=check else="-w"` | Rejected: a property holds one value, so `else=` cannot carry several values. |

## Behavior (designer's calls, correctable)

- `unless=` takes a flag name, checked like `if=`: it must name a flag of the task
  (error "`unless=<name>` must name a flag").
- A node with both `if=` and `unless=` is a config error ("use either `if=` or `unless=`,
  not both").
- `--dry-run` shows the result, as for `if=`: the piece or `export` line is present or
  absent.
- The main design's `run` section and the task env design mention `unless=` next to `if=`.

## Left to the builder

- The model change (e.g. the condition carries whether it is negated) and error wording
  beyond the two messages above.
