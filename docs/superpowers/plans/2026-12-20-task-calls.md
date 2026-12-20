# Task Calls Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Let a task call other tasks (`task <name> <args>... <input>=<value>...` as a child of `task`), mixed with `run` in written order.

**Architecture:** The parser stores a task's `run`s and calls as ordered `Step`s, validates calls fully at load time, and rejects call cycles. `render::plan` resolves a task into a `Plan` tree (env lines, commands, and nested plans for calls); `render::dry_run` prints it, and `exec::run_plan` runs it, passing the caller's variables down as the callee's inherited environment. `cli` and `hooks` switch to plans.

**Tech Stack:** Rust 2024, `kdl` 6, `shell-words`, `assert_cmd`/`predicates`/`tempfile` in tests. No new dependencies.

**Spec:** `docs/superpowers/specs/2026-12-20-task-calls-design.md`

## Global Constraints

- No new crates; MSRV stays `rust-version = "1.87"`.
- `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings` and `cargo test --locked` pass after every task.
- Commit messages follow Conventional Commits and end with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.
- Docs and code comments in English.
- No deduplication: a task called twice runs twice. Nothing is named `depends`/`needs`.
- A call always resolves to a task, never a built-in.

## Review Focus

1. A callee's `default=` sees a value set by the caller's `env` and skips its `(cmd)` — Task 3 test `callee_default_sees_caller_value`.
2. A callee's `env` does not leak to the caller's later steps, both when running and when the `--dry-run` output is pasted into `sh` — Task 3 test `callee_env_does_not_leak`, Task 2 test `dry_run_call_env_does_not_leak`.
3. A failing callee stops the caller's later steps and its exit code becomes rask's — Task 3 test `callee_failure_stops_caller`.
4. A task called from a parallel hook keeps its calls' output inside its own block — Task 3 test `parallel_hook_captures_called_tasks_output`.
5. A call to a task named like a built-in (`hook`) runs the task — Task 3 test `calls_task_named_like_builtin`.

---

### Task 1: Parse and validate calls

**Files:**
- Modify: `src/config/mod.rs` (rename `HookTask` → `TaskCall`, `HookValue` → `CallValue`; `Task.runs` → `Task.steps`)
- Modify: `src/config/parse.rs` (`task`, `document`, `hook_task` → `call`, `check_hook`)
- Modify: `src/invocation.rs` (`from_hook` → `from_call`), `src/render.rs` (iterate `task.runs()`), `src/hooks.rs` (renames only)
- Test: `tests/config_calls.rs` (new); update `tests/config_run.rs`, `tests/config_env.rs`, `tests/invocation.rs`

**Interfaces:**
- Produces (in `rask::config`):
  ```rust
  pub struct TaskCall { pub task: String, pub args: Vec<String>, pub props: Vec<(String, CallValue)> }  // was HookTask
  pub enum CallValue { Bool(bool), Text(String) }                                                    // was HookValue
  pub enum Step { Run(Run), Call(TaskCall) }   // derive Debug, Clone
  // Task: `runs: Vec<Run>` is replaced by `pub steps: Vec<Step>` (written order), plus
  impl Task { pub fn runs(&self) -> impl Iterator<Item = &Run>; pub fn calls(&self) -> impl Iterator<Item = &TaskCall>; }
  // Hook.tasks: Vec<TaskCall>
  ```
- Produces (in `rask::invocation`): `pub fn from_call(task: &Task, call: &TaskCall) -> Result<Provided, UsageError>` (the renamed `from_hook`, same behavior).

- [ ] **Step 1: Write the failing tests in `tests/config_calls.rs`**

  Use an `err(src)` helper as in `tests/config_env.rs`, and a `shape(&Step) -> String` helper: `Run(r)` → `format!("run {}", r.base)`, `Call(c)` → `format!("task {} {:?} {:?}", c.task, c.args, c.props)`. Message substrings are exact copy:
  - `parses_calls_in_order`: `task a { run "x" }`, `task b { flag f; arg p string default="d"; run "y" }`, `task c { run "one"; task a; task b "v" f=#true; run "two" }` → shapes of `c` are `run one`, `task a [] []`, `task b ["v"] [("f", Bool(true))]`, `run two`.
  - `accepts_task_with_only_calls`: `task a { run "x" }` + `task c { task a }` parses.
  - `accepts_call_to_task_defined_later`: `task c { task a }` before `task a { run "x" }` parses.
  - `accepts_diamond`: `a { task b; task c }`, `b { task d }`, `c { task d }`, `d { run "x" }` parses.
  - `rejects_task_without_steps`: `task a { flag f }` → "task `a` has no `run` or `task`".
  - `rejects_unknown_called_task`: `task c { task nope }` → "task `c` calls unknown task `nope`".
  - `rejects_unknown_input_in_call`: `task b { run "y" }` + `task c { task b x=#true }` → "task `b` has no flag or option `x`".
  - `rejects_missing_required_arg_in_call`: `task b { arg p string; run "y" }` + `task c { task b }` → contains "`task b`" and "missing required input: p".
  - `rejects_bad_value_in_call`: `task b { option n int; run "y" }` + `task c { task b n="x" }` → contains "`x` is not an int (for `n`)".
  - `rejects_self_call`: `task a { task a }` → "task `a` calls itself: a → a".
  - `rejects_indirect_cycle`: `a { task b }`, `b { task c }`, `c { task a }` → "task `a` calls itself: a → b → c → a".

  Update existing tests: `tests/config_run.rs` uses `.runs()` instead of `.runs`; `tests/config_env.rs::unknown_task_node_lists_env` expects "expected `flag`, `option`, `arg`, `env`, `run` or `task`"; `tests/invocation.rs::converts_hook_entry` calls `from_call`.

- [ ] **Step 2: Run the tests to verify they fail**

  Run: `cargo test --locked --test config_calls`
  Expected: compile error (`Step` not found).

- [ ] **Step 3: Implement**

  - Renames above, updating every use in `src/`.
  - `task()`: a `"task"` arm parses the child with the renamed `call()` (was `hook_task`) and pushes `Step::Call`; `"run"` pushes `Step::Run`. Unknown-node message: "unknown node `{other}` in task; expected `flag`, `option`, `arg`, `env`, `run` or `task`". Empty check: "task `{name}` has no `run` or `task`".
  - `document()`: keep each task's node; after all tasks and hooks are parsed, for every task check each call (paired with its `task` child node for the span):
    - unknown task → "task `{caller}` calls unknown task `{callee}`";
    - property checks shared with `check_hook` (extract a `check_call` used by both; hook messages stay as they are);
    - then `invocation::from_call(callee, call).and_then(|p| invocation::resolve(callee, p))`; an error becomes "`task {callee}`: {error}" at the call's span. Hooks keep their current validation.
  - Cycle check, after the call checks: iterative three-color DFS over the call graph (unvisited / on stack / done), starting from tasks in file order. Reaching an on-stack task is a cycle; the error is at the call that closes it: "task `{t}` calls itself: {path}", where `t` is the on-stack task reached and `path` is the stack from `t` to the current task plus `t`, joined with " → " (e.g. `a → b → c → a`). Reaching a done task is fine, so a diamond passes.

- [ ] **Step 4: Run the tests to verify they pass**

  Run: `cargo test --locked`
  Expected: all pass, including existing suites.

- [ ] **Step 5: Commit**

  ```bash
  git add src tests
  git commit -m "feat(config): parse task calls inside tasks"
  ```

### Task 2: Plans and `--dry-run`

**Files:**
- Modify: `src/render.rs`
- Modify: `src/cli.rs` (`execute`, dry-run branch)
- Test: `tests/render.rs` (extend), `tests/cli_calls.rs` (new)

**Interfaces:**
- Consumes: `Step`, `TaskCall`, `CallValue`, `Task::runs`, `invocation::from_call` (Task 1).
- Produces (in `rask::render`):
  ```rust
  pub struct Plan { pub env: Vec<EnvLine>, pub steps: Vec<PlanStep> }         // Debug, Clone, PartialEq, Eq
  pub enum PlanStep { Cmd(String), Call { label: String, plan: Plan } }
  /// The task's env lines and steps with these values; calls resolved recursively.
  pub fn plan(config: &Config, task: &Task, values: &Values) -> Result<Plan, UsageError>
  /// A call as it would be typed after `rask`: name, args (shell-quoted), then props in
  /// written order (`#true` → `--k`, `#false` omitted, text → `--k <quoted>`).
  pub fn call_label(call: &TaskCall) -> String
  /// `--dry-run` output lines for a plan.
  pub fn dry_run(plan: &Plan) -> Vec<String>
  ```
  `render(task, values)` keeps its signature (commands of the task's own `run`s, in order).

- [ ] **Step 1: Write the failing tests**

  In `tests/render.rs`, `mod calls`:
  - `call_label_reads_like_cli`: `task fmt check=#true` → `fmt --check`; `task t "a b" n=3 w=#false` → `t 'a b' --n 3`.
  - `plan_nests_calls_in_order`: `task a { env X "1"; run "x" }`, `task c { run "one"; task a; run "two" }` → `plan(c)` equals `Plan { env: [], steps: [Cmd("one"), Call { label: "a", plan: Plan { env: [X=1 non-default Text], steps: [Cmd("x")] } }, Cmd("two")] }`.

  In `tests/cli_calls.rs`:
  - `dry_run_expands_calls`: config
    ```kdl
    task fmt { flag check; run "cargo fmt" { opt "--check" if=check } }
    task pin { env T default=(cmd)"gh auth token"; run "pinact run" }
    task check { env CI "1"; task fmt check=#true; task pin; run "echo done" }
    ```
    `rask --dry-run check` stdout is exactly
    `export CI=1\n# fmt --check\ncargo fmt --check\n# pin\n(\nexport T="${T:-$(gh auth token)}"\npinact run\n)\necho done\n`.
  - `dry_run_call_env_does_not_leak`: `task inner { env A "in"; run "true" }`, `task outer { task inner; run #"printf %s "${A-unset}""# }`; run the whole `--dry-run outer` output with `sh -c "unset A; <output>"` → stdout `unset`.

- [ ] **Step 2: Run the tests to verify they fail**

  Run: `cargo test --locked --test render --test cli_calls`
  Expected: compile error (`plan` not found).

- [ ] **Step 3: Implement**

  - `plan`: env from `render_env`; steps from `task.steps`, rendering each `Run` as `render` does today (extract a per-run helper) and each call by resolving the callee with `from_call` + `resolve` and recursing.
  - `dry_run`: the plan's `export_line`s, then per step: `Cmd` → the command; `Call` → `# {label}`, then the callee's lines, wrapped in `(` and `)` lines when the callee plan's own `env` is non-empty.
  - `cli::execute` gains a `config: &Config` parameter (both callers have it), builds the plan (an error is reported like a resolve error, exit 2) and the dry-run branch prints `dry_run(&plan)`. The run branch is unchanged in this task (it may keep using `render_env`/`render`).

- [ ] **Step 4: Run the tests to verify they pass**

  Run: `cargo test --locked`
  Expected: all pass.

- [ ] **Step 5: Commit**

  ```bash
  git add src/render.rs src/cli.rs tests/render.rs tests/cli_calls.rs
  git commit -m "feat: expand task calls in --dry-run"
  ```

### Task 3: Run plans in tasks and hooks; dogfood `check`

**Files:**
- Modify: `src/exec.rs`, `src/cli.rs` (run branch), `src/hooks.rs`
- Modify: `rask.kdl`
- Test: `tests/cli_calls.rs`, `tests/hooks_run.rs`

**Interfaces:**
- Consumes: `render::{Plan, PlanStep, plan}` (Task 2).
- Produces (in `rask::exec`), replacing `run_task` / `run_task_captured` (remove them; update all callers):
  ```rust
  /// Runs a plan with the terminal's stdin/stdout/stderr; stops at the first non-zero exit code, which is returned.
  pub fn run_plan(plan: &Plan, cwd: &Path) -> io::Result<i32>
  /// Same, with everything (including calls' output and env errors) merged into one captured buffer.
  pub fn run_plan_captured(plan: &Plan, cwd: &Path) -> io::Result<(i32, Vec<u8>)>
  ```
  A call's plan runs with the caller's evaluated variables as its starting list: `eval_env` takes the inherited list, its `default=` check looks there before `std::env::var_os`, and the callee's own lines are applied on top. Nothing the callee sets is visible to the caller afterwards.

- [ ] **Step 1: Write the failing tests**

  In `tests/cli_calls.rs` (assert on real runs):
  - `runs_steps_in_written_order`: `task a { run "echo a" }`, `task c { run "echo one"; task a; run "echo two" }` → `rask c` stdout `one\na\ntwo\n`.
  - `runs_task_twice_when_called_twice`: `task c { task a; task a }` → `a\na\n`.
  - `callee_failure_stops_caller`: `task a { run "exit 3" }`, `task c { task a; run "touch after" }` → exit code 3, `after` does not exist.
  - `caller_env_reaches_callee`: `task a { run #"printf %s "$A""# }`, `task c { env A "c"; task a }` → `c`.
  - `callee_default_sees_caller_value`: `task a { env A default=(cmd)"touch ran; echo a"; run #"printf %s "$A""# }`, `task c { env A "c"; task a }` → `c`, and `ran` does not exist.
  - `callee_env_does_not_leak`: `task a { env A "a"; run "true" }`, `task c { task a; run #"printf %s "${A-unset}""# }` → `unset`.
  - `callee_uses_its_own_defaults`: `task a { option m string default="d"; run "echo" { pos (var)m } }`; `task c { task a }` → `d`; `task c2 { task a m="x" }` → `x`.
  - `calls_task_named_like_builtin`: `task hook { run "echo h" }`, `task c { task hook }` → `rask c` prints `h`.

  In `tests/hooks_run.rs`:
  - `parallel_hook_captures_called_tasks_output`: `task a { run "echo a" }`, `task b { task a; run "echo b" }`, `task x { run "echo x" }`, `hook pre-push parallel=#true { task b; task x }` → `rask hook run pre-push` stdout contains `==> b\na\nb\n`.

- [ ] **Step 2: Run the tests to verify they fail**

  Run: `cargo test --locked --test cli_calls --test hooks_run`
  Expected: the new run tests fail (calls are not run); existing ones pass.

- [ ] **Step 3: Implement `run_plan` / `run_plan_captured`; switch `cli::execute` and `hooks::run_hook` to plans**

  `hooks::Job` becomes `Result<Plan, String>`, built with `render::plan`.

- [ ] **Step 4: Run the tests to verify they pass**

  Run: `cargo test --locked`
  Expected: all pass.

- [ ] **Step 5: Dogfood**

  - In `rask.kdl`, after `sg`:
    ```kdl
    task check desc="run all checks" {
      task fmt check=#true
      task lint
      task test
      task sg
    }
    ```
  - Run `rask --dry-run check` with the freshly built binary (local cargo may leave `target/debug/rask` stale; use the binary the tests run if so).
    Expected: `# fmt --check`, `cargo fmt --check`, `# lint`, the clippy command, `# test`, `cargo test --locked`, `# sg`, the two ast-grep commands.
  - Run: `cargo fmt --check && cargo clippy --all-targets --locked -- -D warnings && cargo test --locked`
    Expected: all succeed.

- [ ] **Step 6: Commit**

  ```bash
  git add src/exec.rs src/cli.rs src/hooks.rs rask.kdl tests/cli_calls.rs tests/hooks_run.rs
  git commit -m "feat: run task calls in tasks and hooks"
  ```
