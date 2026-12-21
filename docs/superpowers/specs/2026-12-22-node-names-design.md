# Node names: `flag`, `opt`, `pos`, `arg`

Status: approved

## Intent

`opt` and `pos` inside `run` behave identically; only their names differ. Two ways to write
the same thing is a duplication to remove. While renaming, the input names are reconsidered
too, so that every name is short and says what it is.

## Decision

| Role | Before | After |
|---|---|---|
| Input: a switch without a value | `flag` | `flag` |
| Input: a named value (`--name <value>`) | `option` | `opt` |
| Input: a positional value | `arg` | `pos` |
| A word appended to a `run` command | `opt`, `pos` | `arg` |

```kdl
task test desc="run tests" {
  flag release
  pos filter string default=#null

  run "cargo test" {
    arg "--release" if=release
    arg (var)filter
  }
}
```

- Inputs take the names of what they are on rask's command line (an option, a positional
  value); `run`'s children are the command's arguments.
- `arg` behaves exactly as `opt`/`pos` do today: values (literal or `(var)`), `if=`/`unless=`,
  the whole node dropped when a `(var)` input is `#null`, variadic expansion, shell quoting,
  written order.
- `(var)` stays a per-value annotation: one node may mix literal and `(var)` values
  (`arg "--config" (var)config`), and they are dropped together.

## Approaches considered

1. One child node for `run` (chosen), with the input names revised alongside.
2. A child node named `-`: shortest, but hard to name in docs and errors, and visually
   clashes with `--option` values.
3. Unconditional words on `run` itself, conditional ones as children: cannot interleave
   unconditional and conditional words (`cargo test --release <filter> -- --nocapture`).
4. Templates in the command string: rejected in the original design (no template engine).

Splitting nodes by literal versus `(var)` was rejected: a node that mixes both must be
dropped as a whole.

Names considered for the run child: `add`, `append`, `with`, `pass` (too generic), `word`,
`argv`, `token`, `cmdarg`. Freeing `arg` by renaming the inputs gave the most descriptive set.

## Non-goals

- No migration hints: old names are plain errors (`unknown node`), like any other unknown
  node.
- No synopsis of the command in `rask <task> --help` (a separate idea).
- No change to behavior other than the names.

## Scope

- Parser, model names where they spell the node (`InputKind::Option`/`Arg`, `PieceKind`),
  error messages that name nodes (`declared option or arg`, `` `variadic` is only allowed on
  `arg` ``, `` `option` needs a type ``, ...), `rask doctor` help text, tests, and the
  repository's `rask.kdl`.
- `PieceKind` goes away: there is one kind of piece.
- The JSON listing (`rask --no-interactive`) follows the new names:
  `"kind": "flag" | "opt" | "pos"`.
- Docs (website and README) go to the docs PR (#24), merged at release. Past design docs
  under `docs/superpowers/specs/` are left as written.

## Left to the builder

Exact wording of each renamed error message, following the new names.
