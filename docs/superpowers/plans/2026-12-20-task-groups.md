# Task groups Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** `group fmt { task rust {...} }` runs as `rask fmt rust`, and tasks/hooks call tasks with `call` (`call fmt.rust`, or `call rust` inside the group).

**Architecture:** `Config.tasks` stays one flat list; each `Task` gains `group: Option<String>` (`None` = the unnamed root group), and a task's full name in config form is `fmt.rust` (names cannot contain `.`, so the string is unambiguous). `TaskCall.task` holds the callee's resolved full name; `Config::task(&str)` accepts full names, so existing lookups keep working. The CLI resolves a group as the first word, and `rask` / `rask fmt` share one "choose from these tasks" path.

**Tech Stack:** Rust 2024 (MSRV 1.87), `kdl` v2, clap, serde_json.

**Spec:** `docs/superpowers/specs/2026-12-20-task-groups-design.md`

## Global Constraints

- `task` always defines, `call` always calls; a `task` child of a task or hook is a config error that suggests `call`. No backward compatibility.
- The first value of `call` is the whole task name: `lint`, or `fmt.rust`, unquoted; every later value is an argument.
- Names resolve from the caller's group, downward only. In a group, only same-group tasks can be called.
- Groups: top level only, children are only `task`, at least one; no inputs, `env` or steps; no nesting.
- Task and group names cannot contain `.`. Group and root task names share one namespace.
- `rask fmt` alone = `rask` alone limited to the group. The CLI form (`fmt rust`) is shown to people typing (JSON invocation, picker, `--dry-run` comments); config errors use `fmt.rust`.
- Code-discovery rule for this repo: no `grep`/`rg`; use LSP or `ast-grep`. GNU `sed` (`sed -i`, no `''`).

## Review Focus

1. A group task and a root task with the same leaf name (`lint` and `fmt.lint`): `call lint` inside `fmt` must reach `fmt.lint`, and `rask lint` the root one.
2. A cycle through group tasks reports full names (`fmt.a → fmt.b → fmt.a`).
3. `rask --task <group> <task> ...` (forced resolution when the group is named like a built-in) runs the task with its inputs.
4. A hook calling a group task with props: load-time prop checks and a parallel hook's captured output both work.
5. A misplaced global after a group task (`rask fmt rust --dry-run`) suggests `rask --dry-run fmt rust`.

Each has a named test in the owning task below.

---

### Task 1: `call` replaces `task` as the call node

**Files:**
- Modify: `src/config/parse.rs` (`hook`, `task`, `call`, `call_nodes`, messages), `src/config/mod.rs` (doc comments)
- Modify: every test config that writes a call: `tests/common/mod.rs` (`SPEC_EXAMPLE` hook), `tests/config_calls.rs`, `tests/config_hooks.rs`, `tests/cli_calls.rs`, `tests/hooks_*.rs`, `tests/render.rs`, `tests/invocation.rs`, and any other test whose KDL has a `task` child inside `task`/`hook`
- Modify: `rask.kdl` (`check` task and hooks), `README.md` if it shows a call, `docs/superpowers/specs/2026-12-18-rask-design.md` (Configuration example, Hooks section: `task` children → `call`), `docs/superpowers/specs/2026-12-20-task-calls-design.md` (add a line under Status: "Call syntax superseded: calls are written `call <name>` (see task groups design).")
- Test: `tests/config_calls.rs`, `tests/config_hooks.rs`

**Interfaces:**
- Produces: node name `call` in tasks and hooks; no change to `TaskCall`, `Step`, `Hook`.

- [ ] **Step 1: Write the failing tests** (in `tests/config_calls.rs`; convert this file's existing configs to `call` first)

```rust
#[test]
fn rejects_task_node_as_call_in_task() {
    let m = err("task a { run \"x\" }\ntask c { task a }").message;
    assert!(m.contains("unknown node `task` in task; to call a task, write `call`"), "{m}");
}

#[test]
fn rejects_task_node_as_call_in_hook() {
    let m = err("task a { run \"x\" }\nhook pre-commit { task a }").message;
    assert!(m.contains("unknown node `task` in hook; to call a task, write `call`"), "{m}");
}

#[test]
fn rejects_call_without_name() {
    assert!(err("task c { call }").message.contains("`call` needs a task name"));
}
```

Update expectations in this file: `rejects_task_without_steps` expects "task `a` has no `run` or `call`"; `rejects_missing_required_arg_in_call` expects "`call b`".

- [ ] **Step 2: Run to verify they fail**

Run: `cargo test --test config_calls`
Expected: FAIL (calls written `call` are unknown nodes; new messages absent).

- [ ] **Step 3: Implement in `src/config/parse.rs`**

- task children: `"call"` → `Step::Call`; `"task"` → error above; generic message "unknown node `{other}` in task; expected `flag`, `option`, `arg`, `env`, `run` or `call`"; empty task "task `{name}` has no `run` or `call`".
- hook children: `"call"`; `"task"` → error above; generic "unknown node `{other}` in hook; expected `call` or `changed`".
- `call()`: "`call` needs a task name"; `check_task_calls` prefix "`call {callee}`: {e}"; `call_nodes` filters `"call"`.

- [ ] **Step 4: Convert all remaining test configs, `rask.kdl`, README and specs** (list under Files). `--dry-run` output does not change.

- [ ] **Step 5: Verify**

Run: `cargo test && cargo clippy --all-targets --locked -- -D warnings && cargo fmt --check && cargo run -q -- --dry-run check`
Expected: all pass; the dry run prints the `check` expansion as before.

- [ ] **Step 6: Commit**

```bash
git add -A src tests rask.kdl README.md docs/superpowers/specs
git commit -m "feat!: call tasks with \`call\` instead of \`task\`"
```

### Task 2: `group` in the config

**Files:**
- Modify: `src/config/mod.rs`, `src/config/parse.rs`, `src/render.rs` (`call_label`)
- Test: create `tests/config_groups.rs`; `tests/render.rs`

**Interfaces:**
- Consumes: Task 1's `call` node.
- Produces:
  ```rust
  pub struct Config { pub tasks: Vec<Task>, pub groups: Vec<Group>, pub hooks: Vec<Hook> }
  pub struct Group { pub name: String, pub desc: Option<String> }
  impl Config {
      /// `lint` or `fmt.rust`.
      pub fn task(&self, full_name: &str) -> Option<&Task>;
      pub fn group(&self, name: &str) -> Option<&Group>;
      /// Tasks of a group in written order (`None`: the root group's own tasks).
      pub fn tasks_in(&self, group: Option<&str>) -> Vec<&Task>;
  }
  // Task gains `pub group: Option<String>`; `name` stays the leaf name.
  impl Task {
      pub fn full_name(&self) -> String; // "fmt.rust" / "lint"
      pub fn cli_name(&self) -> String;  // "fmt rust" / "lint"
  }
  // TaskCall.task: the callee's resolved full name ("fmt.rust" for `call rust` inside `fmt`).
  // render::call_label starts with the callee's CLI words ("fmt rust --check").
  ```
  `config.tasks` keeps every task (root and group) in written order.

- [ ] **Step 1: Write the failing tests** in `tests/config_groups.rs` (helpers `ok`/`err` as in `config_calls.rs`)

```rust
const FMT: &str = r#"group fmt desc="formatters" {
  task rust desc="format Rust" { flag check; run "cargo fmt" { opt "--check" if=check } }
  task sh { run "shfmt" }
}
"#;

#[test]
fn parses_group_tasks() {
    let cfg = ok(FMT);
    let rust = cfg.task("fmt.rust").unwrap();
    assert_eq!(rust.group.as_deref(), Some("fmt"));
    assert_eq!(rust.cli_name(), "fmt rust");
    assert_eq!(cfg.group("fmt").unwrap().desc.as_deref(), Some("formatters"));
    assert_eq!(cfg.tasks_in(Some("fmt")).len(), 2);
    assert!(cfg.task("rust").is_none());
}

#[test]
fn calls_group_task_from_root() {
    let cfg = ok(&format!("{FMT}task check {{ call fmt.rust check=#true }}"));
    assert_eq!(cfg.task("check").unwrap().calls().next().unwrap().task, "fmt.rust");
}

#[test]
fn calls_sibling_by_short_name() {
    let cfg = ok("group g { task a { run \"x\" }\n task b { call a } }");
    assert_eq!(cfg.task("g.b").unwrap().calls().next().unwrap().task, "g.a");
}

// Review Focus 1
#[test]
fn short_name_in_group_prefers_sibling_over_root() {
    let cfg = ok("task lint { run \"root\" }\ngroup g { task lint { run \"g\" }\n task b { call lint } }");
    assert_eq!(cfg.task("g.b").unwrap().calls().next().unwrap().task, "g.lint");
    assert_eq!(cfg.task("lint").unwrap().group, None);
}

#[test]
fn hook_calls_group_task_with_props() {
    ok(&format!("{FMT}hook pre-commit {{ call fmt.rust check=#true }}"));
    assert!(err(&format!("{FMT}hook pre-commit {{ call fmt.rust nope=#true }}"))
        .message.contains("task `fmt.rust` has no flag or option `nope`"));
}

// Review Focus 2
#[test]
fn reports_cycle_with_full_names() {
    let m = err("group g { task a { call b }\n task b { call a } }").message;
    assert!(m.contains("task `g.a` calls itself: g.a → g.b → g.a"), "{m}");
}

#[test]
fn rejects_errors() {
    for (src, want) in [
        ("group g { }", "group `g` has no tasks"),
        ("group g { run \"x\" }", "unknown node `run` in group; expected `task`"),
        ("group g { group h { task a { run \"x\" } } }", "groups cannot be nested"),
        ("task a.b { run \"x\" }", "task names cannot contain `.`"),
        ("group a.b { task c { run \"x\" } }", "group names cannot contain `.`"),
        ("task g { run \"x\" }\ngroup g { task a { run \"x\" } }", "`g` is defined more than once"),
        ("group g { task a { run \"x\" } }\ngroup g { task b { run \"x\" } }", "`g` is defined more than once"),
        ("group g { task a { run \"x\" }\n task a { run \"y\" } }", "task `g.a` is defined more than once"),
        (&format!("{FMT}task c {{ call fmt }}"), "`fmt` is a group; call one of its tasks, e.g. `call fmt.rust`"),
        (&format!("{FMT}task c {{ call fmt sh }}"), "`fmt` is a group; call one of its tasks, e.g. `call fmt.sh`"),
        (&format!("{FMT}task c {{ call fmt.nope }}"), "task `c` calls unknown task `fmt.nope`"),
        (&format!("{FMT}task c {{ call a.b.c }}"), "`a.b.c` is not a task name; write `task` or `group.task`"),
        ("group g { task a { run \"x\" }\n task b { call g.a } }", "inside group `g`, write `call a`"),
        ("group h { task z { run \"x\" } }\ngroup g { task b { call h.z } }", "a task in group `g` can only call tasks in `g`"),
        ("task lint { run \"x\" }\ngroup g { task b { call lint } }", "task `g.b` calls unknown task `lint` (a task in group `g` can only call tasks in `g`)"),
    ] {
        let m = err(src).message;
        assert!(m.contains(want), "{src}\n→ {m}");
    }
}
```

In `tests/render.rs` `mod calls`, add `call_label_uses_cli_words`: for `{FMT}task c { call fmt.rust check=#true }`, `render::call_label(call) == "fmt rust --check"`.

- [ ] **Step 2: Run to verify they fail**

Run: `cargo test --test config_groups --test render`
Expected: FAIL to compile (`group`, `tasks_in`, `cli_name` missing).

- [ ] **Step 3: Implement**

- `document()`: top-level `group` → parse its `task` children with `group: Some(name)` and append them to `tasks`; unknown top-level node message "unknown node `{other}`; expected `task`, `group` or `hook`". Duplicate rules: task–task at root keeps "task `x` is defined more than once"; any clash involving a group → "`x` is defined more than once"; within a group → "task `g.a` is defined more than once".
- `name_arg` callers for `task`/`group` reject `.` with the messages above.
- Call resolution (after all tasks are known, inside `check_hook` / `check_task_calls`, rewriting `TaskCall.task` to the full name before prop checks): the caller's group is `None` for hooks and root tasks. Messages in the table above; the "e.g." suggestion uses the call's first arg when it names a task of that group, else the group's first task. Existing messages for root-only configs stay unchanged.
- `check_cycles`: index by `full_name()`; path shows full names.
- `call_label`: first words are the callee's CLI words (`task.split('.')`).

- [ ] **Step 4: Verify**

Run: `cargo test && cargo clippy --all-targets --locked -- -D warnings`
Expected: all pass.

- [ ] **Step 5: Commit**

```bash
git add src tests
git commit -m "feat(config): add task groups"
```

### Task 3: groups on the command line

**Files:**
- Modify: `src/cli.rs`, `src/listing.rs`, `src/interactive.rs`, `src/invocation.rs` (`task_command` bin name), `src/hooks.rs` if a lookup needs it
- Modify: `README.md` (a short "Groups" example: the `fmt` group and `rask fmt rust`)
- Test: create `tests/cli_groups.rs`; adjust `tests/interactive.rs` for the new `choose_task` signature

**Interfaces:**
- Consumes: Task 2's `Config::{task, group, tasks_in}`, `Task::{full_name, cli_name}`.
- Produces:
  ```rust
  // listing.rs
  pub fn listing(tasks: &[&Task]) -> serde_json::Value; // name = cli_name(), invocation "rask fmt rust" (or "rask --task hook rust" when the first word is a built-in)
  // interactive.rs
  pub fn choose_task(tasks: &[&Task], p: &mut dyn Prompter) -> Result<usize, PromptError>; // index into `tasks`; label "fmt rust — format Rust"
  ```
  `rask` alone passes every task (`config.tasks`, flat); `rask fmt` alone passes `config.tasks_in(Some("fmt"))`.

- [ ] **Step 1: Write the failing tests** in `tests/cli_groups.rs`, using the same harness as `tests/cli_calls.rs` (config written to a temp dir, `main_with` or the binary, non-interactive). Config: the `FMT` group from Task 2 with `run "echo rust"` / `run "echo sh"` style commands, plus `group hook { task x { run "echo x" } }` where a built-in clash is needed.

| Test | Invocation | Expect |
|---|---|---|
| `runs_group_task` | `fmt rust --check` | exit 0, stdout from the rust task with `--check` applied |
| `dry_run_group_task` | `--dry-run fmt rust --check` | stdout `cargo fmt --check\n` |
| `dry_run_call_comment_uses_cli_words` | `--dry-run check` (`check` calls `fmt.rust check=#true`) | stdout contains `# fmt rust --check` |
| `group_alone_lists_its_tasks_as_json` | `fmt` | exit 2; stderr JSON `tasks` has exactly names `fmt rust`, `fmt sh`; invocation `rask fmt rust` |
| `root_listing_includes_group_tasks` | (none) | exit 2; JSON names include `fmt rust` |
| `group_help_lists_tasks` | `fmt --help` | exit 0; stdout contains `formatters`, `rust`, `format Rust` |
| `unknown_task_in_group` | `fmt nope` | exit 2; stderr `rask: group \`fmt\` has no task \`nope\`; its tasks: rust, sh` |
| `group_named_like_builtin_warns` | `hook install` with group `hook` | stderr contains "`hook` is both a group and a built-in command" (built-in runs) |
| `forced_group_task_runs` (Review Focus 3) | `--task hook x` | exit 0, stdout `x` |
| `misplaced_global_after_group_task` (Review Focus 5) | `fmt rust --dry-run` | stderr contains `rask --dry-run fmt rust` |
| `parallel_hook_captures_group_task_output` (Review Focus 4) | `hook run pre-commit` with `hook pre-commit parallel=#true { call fmt.sh }` | output contains the sh task's echo |

Also in `tests/interactive.rs`: `choose_task` over `config.tasks_in(Some("fmt"))` returns the picked index; labels start with `fmt rust`.

- [ ] **Step 2: Run to verify they fail**

Run: `cargo test --test cli_groups --test interactive`
Expected: FAIL (`rask: unknown task \`fmt\``, signature mismatch).

- [ ] **Step 3: Implement in `src/cli.rs`**

Resolve words before parsing task args: if `config.group(words[0])` exists, then no second word → group-alone path (the `no_task` logic generalised over `&[&Task]`); `-h`/`--help` → print the group's `desc` and a task list (`name  desc`), exit 0; a task name → run `fmt.<name>` with the remaining words; anything else → the unknown-task-in-group error. Otherwise the existing root-task path. `warn_if_shadowed` checks root tasks and groups (message "`{name}` is both a group and a built-in command; running the built-in (use `rask --task {name} …` for the group)" for groups). `misplaced_global` and `task_command`'s `bin_name` use `cli_name()`.

- [ ] **Step 4: Verify**

Run: `cargo test && cargo clippy --all-targets --locked -- -D warnings && cargo fmt --check`
Expected: all pass.

- [ ] **Step 5: Commit**

```bash
git add src tests README.md
git commit -m "feat: run group tasks as \`rask <group> <task>\`"
```
