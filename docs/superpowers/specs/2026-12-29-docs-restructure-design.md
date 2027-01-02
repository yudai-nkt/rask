# Documentation restructure: Guide and Reference

## Intent

The Configuration and CLI pages are meant as reference but read as guides: worked examples
with explanations at the top of each page, advice on how to write things, and topics such as
"Running without a task" instead of one entry per command. A reference should describe each
node and each command on its own, plainly and exhaustively, and nothing else. Explanation and
worked examples belong in a guide.

The site is reorganised into two sections, Guide and Reference, shown in the header, plus
"Why KDL?" on its own.

## Goals

- Reference: every `rask.kdl` node and every `rask` command described individually, with
  syntax, arguments, properties, children and rules only: no tutorials, no advice.
- Guide: installation, a getting-started walkthrough that follows one hypothetical project,
  and task-oriented recipes.
- Existing URLs kept.

## Non-goals

- New features or behaviour changes in rask.
- New pages beyond those listed here (e.g. comparisons with other task runners).
- Changing how code blocks show prompts (shelved separately).

## Anti-goals

- Reference entries that explain *why* or *how to use*, or open with a story example.
- The same rule written out under several nodes instead of once in a shared section.
- Breaking existing links, in particular `https://yudai-nkt.github.io/rask/install/` in
  the README that is published to crates.io, PyPI and npm.
- Changing URLs that the restructure does not require.

## Structure

```
Guide ▾                    Reference ▾          Why KDL?
  Installation               Configuration
  Getting started            CLI
  Recipes
```

URLs stay as they are. Only the per-node configuration pages go away, because their
content moves into one page.

| Page | URL | Source |
|---|---|---|
| Installation | `/install/` | `content/install.md` |
| Getting started | `/getting-started/` | `content/getting-started.md` |
| Recipes | `/recipes/` | `content/recipes.md` |
| Configuration | `/config/` | `content/config.md` (replaces the `content/config/` section) |
| CLI | `/cli/` | `content/cli.md` |
| Why KDL? | `/why-kdl/` | `content/why-kdl.md` (unchanged) |

Guide and Reference are menu groups only; they are not URL prefixes or Hugo sections.

"Why KDL?" is a plain header link, not a dropdown. If more pages of its kind appear later,
it becomes a third section with a name of its own; that is not decided now.

The per-node pages `/config/<node>/` (task, inputs, run, env, call, group, hook) are removed
without redirects.

## Approaches

**Reference granularity.**
A — one page per node or command (`/config/opt/`): most literal reading of
"individually", Markdown copies per node. B — two pages, one heading per node or command:
everything in view on one page, no page-hopping. **Chosen: B.**

**Getting started.**
A — one page, headings for each stage of the hypothetical project: one continuous story,
one Markdown file for agents, long (~300 lines). B — one page per stage: short pages and
the existing prev/next pager, but a larger Guide dropdown and pages that cannot be read
out of order. **Chosen: A.**

**Naming.** "Task definition" was considered for the configuration reference; rejected
because `hook` is not a task. **Chosen: Configuration.**

## Reference: Configuration

One `##` heading per node, in this order: `task`, `group`, `hook`, `flag`, `opt`, `pos`,
`choices`, `run`, `arg`, `env`, `call`, `changed`. Each entry holds, as applicable:

- the syntax block;
- tables of arguments, properties (with "If omitted") and children;
- rules as bullets (ordering constraints, what is rejected);
- at most one minimal KDL snippet showing the syntax, without narrative.

After the nodes, shared sections that entries link to instead of repeating:

- **Values**: strings, ints, `(var)<name>`, `(cmd)`; quoting; what is allowed where.
- **Conditions**: `if=` and `unless=`.
- **Left-out values**: `default` not set / `default=<value>` / `default=#null`, and the
  dropping of nodes that refer to a null input.
- **Errors**: when mistakes are reported (load time vs. hook run time), stated as rules.

The page opens with one sentence on where `rask.kdl` is found and the node tree (the
current `text` tree from `config/_index.md`).

## Reference: CLI

One `##` heading per command: `rask` (running a task, a task in a group, `--task`, running
without a task, the picker), `rask doctor`, `rask hook install`, `rask hook run`. Then
shared sections: **Options** (the table of `rask`'s own options, under `rask`),
**`--dry-run` output** (its format as rules), **JSON task list** (schema), **Exit status**.

## Guide

- **Installation**: the current page, moved.
- **Getting started**: one hypothetical project whose `rask.kdl` grows section by section:
  a first task; inputs; environment; calling tasks; groups; hooks; checking the file
  (`rask doctor`, `--dry-run`). It absorbs what leaves the reference: the opening examples
  and their explanations, advice (e.g. naming a flag for turning a behaviour off), the
  picker and running without a task, reading `--dry-run`. Each section links to the
  reference entries it uses.
- **Recipes**: reverse lookup. Headings phrased as what the reader wants to do; each recipe
  links to the reference entries it relies on. Content stays close to today's.

## Navigation and layout

- `menus.main` in `hugo.toml`: Guide and Reference as dropdowns, Why KDL? as a link.
- Breadcrumb and prev/next pager (`_partials/doc.html`) work per Hugo section; with the
  `config/` section gone, no page has them. Whether they follow the menu groups instead is
  left to the builder.
- An in-page table of contents (from the page's `##` headings) on the long pages:
  Getting started, Recipes, Configuration and CLI. Where it sits (side or top) and how it
  behaves on narrow screens is left to the builder, following the site's existing style.
- The home page's "Documentation" list, `llms.txt` and the Markdown copies follow the new
  pages (`/config.md` replaces `/config/index.md` and `/config/<node>.md`).
- All in-content links (`config/run.md#arg`, `cli.md#checking-raskkdl`, …) are rewritten
  to the new pages and anchors.

## Left to the builder

- Wording of every entry, within the rules above.
- The hypothetical project used in Getting started.
- Exact recipe headings.
- The table of contents' look.
