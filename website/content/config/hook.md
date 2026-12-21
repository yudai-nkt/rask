---
title: hook
description: The hook node — tasks to run from a git hook, optionally in parallel or only when matching files are staged.
weight: 70
---

A hook runs tasks from a git hook.

```kdl
group fmt {
  task rust {
    flag check
    run "cargo fmt" { opt "--check" if=check }
  }
}

task lint { run "cargo clippy -- -D warnings" }

hook pre-commit parallel=#true {
  call fmt.rust check=#true
  call lint
  changed "**/*.rs"
}
```

## hook

```text
hook <git-hook-name> [parallel=#true] {
  call <task> ...
  changed "<glob>"
}
```

| Argument | Meaning |
|---|---|
| `git-hook-name` | One of git's hooks (`pre-commit`, `pre-push`, `commit-msg`, ...). Each hook may be declared once. |

| Property | Meaning | If omitted |
|---|---|---|
| `parallel` | `#true`: run the tasks at the same time. Each task's output is printed in one piece under a `==> <task>` header when it finishes. | The tasks run one after another. |

| Child | Meaning |
|---|---|
| [`call`](call.md) | A task to run. |
| [`changed`](#changed) | Skip the hook unless a staged file matches a glob (`pre-commit` only). |

- The tasks run all of them even if one fails. The hook fails (exit status 1) if any of
  its tasks failed.
- Calls in a hook are written from the top level, so a task in a group is
  `call fmt.rust`.
- When rask loads the file it checks that each called task exists and that the
  properties name its flags and options. The values themselves (a missing required
  input, a value that is not an int or not one of the choices) are checked when the hook
  runs; [`rask doctor`](../cli.md#checking-raskkdl) checks them beforehand.

## changed

```text
changed "<glob>"
```

Skips the hook when no staged file matches the glob. Only in `pre-commit`.

| Argument | Meaning |
|---|---|
| `glob` | A glob such as `**/*.rs`, matched against paths relative to the directory of `rask.kdl`. Checked when the hook runs, and by `rask doctor`. |

## Installing hooks

`rask hook install` writes a small script for each hook into the repository's hooks
directory (honoring `core.hooksPath`). The script runs `rask hook run <name>`, so `rask`
must be on the `PATH` when git runs the hook. Install refuses to overwrite a hook it did
not write; `--force` overwrites it. See [git hooks](../cli.md#git-hooks) on the command
line page.
