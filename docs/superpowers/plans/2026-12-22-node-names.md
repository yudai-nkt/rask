# Node Names Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Rename the input nodes `option` → `opt` and `arg` → `pos`, and replace `run`'s `opt`/`pos` children with one `arg` child.

**Architecture:** A rename in the parser (`src/config/parse.rs`), the model (`src/config/mod.rs`), the JSON listing (`src/listing.rs`) and the clap mapping (`src/invocation.rs`), plus every test and the repository's `rask.kdl`. Behavior other than names does not change.

**Tech Stack:** Rust 2024, kdl 6, clap 4.

**Spec:** `docs/superpowers/specs/2026-12-22-node-names-design.md`

## Global Constraints

- Inputs: `flag`, `opt`, `pos`. `run`'s child: `arg`.
- Old names get no migration hint: they fail as any unknown node does.
- JSON listing `"kind"`: `"flag" | "opt" | "pos"`.
- Website and README are not touched (they go to the docs PR #24). Past specs and plans under `docs/superpowers/` are not touched.
- Use ast-grep or the LSP for code search, not grep.

## Review Focus

Old names need no tests of their own: they take the generic unknown-node path. Covered by
existing tests: dropping `arg "--config" (var)config` with `#null`
(`render::drops_null_and_false_pieces`), clap usage for each input kind.

---

### Task 1: Input nodes `opt` and `pos`

**Files:**
- Modify: `src/config/mod.rs` (`InputKind`, doc comments), `src/config/parse.rs` (input parsing and messages below), `src/invocation.rs`, `src/listing.rs`, `src/doctor/lints.rs` (if it names `InputKind` variants)
- Modify: every test that declares inputs (`tests/common/mod.rs` and the `tests/*.rs` files using `option`/`arg` inside a task), `rask.kdl`

**Interfaces:**
- Produces: `enum InputKind { Flag, Opt, Pos }` (replacing `Option`, `Arg`).

Message changes (old → new; labels likewise):

| Old | New |
|---|---|
| ``unknown node `x` in task; expected `flag`, `option`, `arg`, `env`, `run` or `call` `` | ``unknown node `x` in task; expected `flag`, `opt`, `pos`, `env`, `run` or `call` `` |
| `` `variadic` is only allowed on `arg` `` / label `` only allowed on `arg` `` | `` `variadic` is only allowed on `pos` `` / `` only allowed on `pos` `` |
| `` variadic arg `p` must be the last arg `` / `` arg after variadic `p` `` | `` variadic pos `p` must be the last pos `` / `` pos after variadic `p` `` |
| `` required arg `a` cannot follow optional arg `b` `` / `` required arg after optional `b` `` | `` required pos `a` cannot follow optional pos `b` `` / `` required pos after optional `b` `` |
| `` option `k` takes a string or int `` | `` opt `k` takes a string or int `` |
| `` task `t` has no flag or option `k` `` / `` not a flag or option of `t` `` | `` task `t` has no flag or opt `k` `` / `` not a flag or opt of `t` `` |
| `` `(var)x` does not refer to a declared option or arg `` | `` `(var)x` does not refer to a declared opt or pos `` |
| label `a flag, not an option or arg` / `a variadic arg` | `a flag, not an opt or pos` / `a variadic pos` |
| `arg values must be strings or ints` / `a boolean arg value` (positional values of `call`) | `pos values must be strings or ints` / `a boolean pos value` |

- [ ] **Step 1: Update the tests to the new input names**

In every test KDL source and in `tests/common/mod.rs`, write task-level `option` as `opt` and `arg` as `pos` (only task children; `run`'s `opt`/`pos` stay for Task 2). Update asserted messages per the table, and `tests/cli_listing.rs` kinds to `"opt"`/`"pos"`.

- [ ] **Step 2: Run the suite and see it fail**

Run: `cargo test --no-fail-fast 2>&1 | grep -E "^test result|FAILED"`
Expected: failures in the config and CLI tests (unknown node `opt`/`pos` in task).

- [ ] **Step 3: Rename in the code**

`InputKind::{Opt, Pos}`; the parser matches `"flag" | "opt" | "pos"`; messages per the table; `listing.rs` kinds `"opt"`/`"pos"`; doc comments that name the nodes. Update `rask.kdl` task-level `option`/`arg`.

- [ ] **Step 4: Run the suite, clippy and the repo config**

Run: `cargo test --no-fail-fast 2>&1 | grep -E "^test result|FAILED"; cargo clippy --all-targets -q; cargo run -q -- doctor`
Expected: all pass, no clippy output, `no problems found`.

- [ ] **Step 5: Commit**

```bash
git commit -am "refactor!: rename input nodes option and arg to opt and pos"
```

### Task 2: `run`'s child `arg`

**Files:**
- Modify: `src/config/mod.rs` (remove `PieceKind` and `Piece::kind`; doc comments), `src/config/parse.rs` (`piece`), `src/lib.rs`/re-exports if they name `PieceKind`
- Modify: every test using `opt`/`pos` inside `run` (including `tests/common/mod.rs`, `tests/config_run.rs`), `rask.kdl`

**Interfaces:**
- Consumes: `InputKind::{Flag, Opt, Pos}` from Task 1.
- Produces: `struct Piece { values: Vec<PieceValue>, cond: Option<Cond> }` (no `kind`).

- [ ] **Step 1: Update the tests to `arg`**

Replace `run`'s `opt`/`pos` children with `arg` in every test source. In `tests/config_run.rs` drop the `PieceKind` import and the two `pieces[..].kind` assertions. The "needs at least one value" message becomes `` `arg` needs at least one value ``.

- [ ] **Step 2: Run the suite and see it fail**

Run: `cargo test --no-fail-fast 2>&1 | grep -E "^test result|FAILED"`
Expected: failures (unknown node `arg` in `run`, and a compile error on `PieceKind` until Step 3).

- [ ] **Step 3: Rename in the code**

`piece` accepts only `"arg"`; other names fail with ``unknown node `x` in `run`; expected `arg` ``. Remove `PieceKind`. Update `rask.kdl`'s `run` children.

- [ ] **Step 4: Run the suite, clippy and the repo config**

Same command as Task 1 Step 4. Expected: all pass, no clippy output, `no problems found`; `cargo run -q -- --dry-run fmt sh --check` prints `shfmt --indent 2 --diff scripts`.

- [ ] **Step 5: Commit**

```bash
git commit -am "refactor!: replace run's opt and pos with arg"
```
