# Documentation restructure Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Split the docs into Guide (Installation, Getting started, Recipes) and Reference (Configuration, CLI) plus a standalone Why KDL?, with Reference pages that describe each node and command plainly.

**Architecture:** Hugo site under `website/`. The seven `content/config/*.md` pages become one `content/config.md`; `content/cli.md` is rewritten per command; explanatory text moves to `content/getting-started.md`. Guide and Reference exist only as `menus.main` groups in `website/hugo.toml`. Long pages get an in-page table of contents from Hugo's `.TableOfContents`.

**Tech Stack:** Hugo v0.172 (Goldmark, Chroma, embedded link render hook), plain CSS in `website/assets/style.css`.

**Spec:** `docs/superpowers/specs/2026-12-29-docs-restructure-design.md`

## Global Constraints

- URLs stay as they are: `/install/`, `/getting-started/`, `/recipes/`, `/config/`, `/cli/`, `/why-kdl/`.
- `/config/<node>/` pages are removed without redirects (no `aliases`).
- Guide and Reference are menu groups only; not URL prefixes or Hugo sections.
- "Why KDL?" is a plain header link, not a dropdown. `content/why-kdl.md` is unchanged.
- Reference entries: syntax, argument/property/child tables, rules; at most one minimal KDL snippet each; no narrative, no advice, no "running X runs Y".
- A rule shared by several nodes is written once in a shared section and linked.
- Committed docs in English. Commits follow Conventional Commits (`docs:` for content).
- Never use `grep`/`rg` in this repository without the user's permission; use the link checker below or Python to inspect files.

## Review Focus

- A link or anchor in any page (HTML and the `.md` copies) that points at a removed page or a renamed heading: every internal link must resolve. Covered by the link checker in every task.
- Content lost in the move: every rule in the old `config/*.md` and `cli.md` must appear in the new Reference (or, for advice/examples, in Getting started). Each Reference task diffs the old headings/rules against the new page.
- Heading anchors colliding on the long pages (`Values` under several nodes today): each anchor on `/config/` and `/cli/` must be unique. Checked by the link checker's duplicate-id check.
- Narrow screens: the header with two dropdowns plus Why KDL? and the in-page TOC must work in the popover menu. Checked by eye at 375 px in Task 5.
- `llms.txt` and `llms-full.txt` listing the new page set (no `config/<node>.md` entries). Checked in Task 5.

---

### Task 0: Link checker (scratch, not committed)

**Files:**
- Create: `.superpowers/check-links.py` (ignored by git)

**Interfaces:**
- Produces: `python3 .superpowers/check-links.py website/public` → exit 0 and prints `ok: <n> links` when every internal `href` in every `*.html` resolves to an existing file and, if it has a `#fragment`, to an element `id` on that page; exits 1 listing each broken link otherwise. Also exits 1 when a page has duplicate `id`s.

- [ ] **Step 1:** Write the script (stdlib only: `html.parser`, `pathlib`, `urllib.parse`). Resolve hrefs relative to the page; strip the site base path `/rask/`; ignore external and `mailto:` links.
- [ ] **Step 2:** Run `cargo run -q -- docs build && python3 .superpowers/check-links.py website/public`.
  Expected: `ok: ...` on today's site. If it reports problems, they are pre-existing: note them in the ledger and keep them out of later tasks' failures.

### Task 1: Configuration reference on one page

**Files:**
- Create: `website/content/config.md`
- Delete: `website/content/config/` (all eight files)
- Modify: `website/hugo.toml` (`menus.main`), every page linking into `config/…` (`cli.md`, `recipes.md`, `getting-started.md`, `_index.md`, `why-kdl.md` if any)

**Interfaces:**
- Produces: anchors on `/config/`: `#task`, `#group`, `#hook`, `#flag`, `#opt`, `#pos`, `#choices`, `#run`, `#arg`, `#env`, `#call`, `#changed`, `#values`, `#conditions`, `#left-out-values`, `#errors`. Later tasks link to these.
- Produces: `menus.main` with identifiers `guide` (Installation, Getting started, Recipes), `reference` (Configuration → `/config`, CLI → `/cli`), and a plain `/why-kdl` entry, in that order.

- [ ] **Step 1:** Change links first (the failing test): rewrite every `config/<page>.md#x` and `config/index.md#x` link in the other pages to `config.md#<new anchor>` per the list above. Build and run the checker.
  Expected: FAIL, the new anchors do not exist yet.
- [ ] **Step 2:** Write `config.md` (front matter `title: Configuration`, a `description`, no `weight` needed beyond ordering): one sentence on where `rask.kdl` is found and that it is KDL v2; the node tree from the old `config/_index.md`; then one `##` per node in the order above, then the shared `##` sections Values, Conditions, Left-out values, Errors. Carry over every rule and table from the old pages; drop opening examples, "`rask sh` runs …" sentences and advice (keep them in a scratch note for Task 3). Delete `content/config/`.
- [ ] **Step 3:** Update `menus.main` as in Interfaces. Build and run the checker.
  Expected: `ok`. Also check: no `/config/task/` etc. in `website/public`.
- [ ] **Step 4:** Content check: list every `##`/`###` heading and every table row key of the deleted pages (`git show HEAD:website/content/config/<f>.md`), and confirm each is in `config.md` or in the scratch note for Task 3.
- [ ] **Step 5:** Commit `docs: put the configuration reference on one page`.

### Task 2: CLI reference per command

**Files:**
- Modify: `website/content/cli.md`, links into `cli.md#…` elsewhere

**Interfaces:**
- Produces: anchors on `/cli/`: `#rask`, `#rask-doctor`, `#rask-hook-install`, `#rask-hook-run`, `#options`, `#dry-run-output`, `#json-task-list`, `#exit-status`.

- [ ] **Step 1:** Rewrite links to `cli.md#…` in other pages (including `config.md`'s Errors section) to the new anchors. Build and run the checker. Expected: FAIL.
- [ ] **Step 2:** Rewrite `cli.md`: `title: Command line`, `linkTitle: CLI` kept. Synopsis block, then `## rask` (task, group task, `--task`, no task: picker in a terminal, JSON otherwise, missing required input), `### Options` table under it, `## rask doctor`, `## rask hook install`, `## rask hook run`, then `## --dry-run output` (format as rules), `## JSON task list` (schema), `## Exit status`. Example output blocks only where they show a format (`--help`, doctor output, JSON). Explanatory sentences go to the scratch note for Task 3.
- [ ] **Step 3:** Build and run the checker. Expected: `ok`.
- [ ] **Step 4:** Content check against `git show HEAD~:website/content/cli.md` as in Task 1 Step 4.
- [ ] **Step 5:** Commit `docs: describe the CLI one command at a time`.

### Task 3: Getting started as one walkthrough

**Files:**
- Modify: `website/content/getting-started.md`

**Interfaces:**
- Consumes: the anchors from Tasks 1–2; the scratch note of moved examples and advice.

- [ ] **Step 1:** Pick one hypothetical project (builder's call; a small Rust or mixed repo fits the existing examples). Write sections in this order, each growing the same `rask.kdl`: A first task; Inputs; Environment; Calling tasks; Groups; Hooks; Checking the file (`rask doctor`, `--dry-run`). Include the picker / running without a task in "A first task" or "Inputs". Every item of the scratch note lands in some section. Each section ends with links to the reference entries it uses.
- [ ] **Step 2:** Every KDL block in the page must load: paste the final `rask.kdl` into a temp dir and run `cargo run -q -- doctor` there. Expected: `no problems found`. Every `--dry-run` output shown must match `cargo run -q -- --dry-run <task>` in that dir.
- [ ] **Step 3:** Build and run the checker. Expected: `ok`.
- [ ] **Step 4:** Commit `docs: walk through one project in getting started`.

### Task 4: Recipes as reverse lookup

**Files:**
- Modify: `website/content/recipes.md`

- [ ] **Step 1:** Rephrase each `##` as what the reader wants to do (e.g. "Run a formatter in check mode"); keep the content; end each recipe with links to the reference entries it relies on.
- [ ] **Step 2:** Build and run the checker. Expected: `ok`.
- [ ] **Step 3:** Commit `docs: phrase recipes as tasks to look up`.

### Task 5: Navigation, table of contents, home and llms.txt

**Files:**
- Modify: `website/layouts/_partials/doc.html`, `website/layouts/baseof.html` (only if the menu markup needs it), `website/assets/style.css`, `website/hugo.toml` (`[markup.tableOfContents]`), `website/content/_index.md`

- [ ] **Step 1:** In-page TOC on Getting started, Recipes, Configuration and CLI from `.TableOfContents` (`startLevel = 2`, `endLevel = 2`), opt-in by a front matter param (e.g. `toc: true`). Placement and narrow-screen behaviour follow the site's style (builder's call).
- [ ] **Step 2:** Breadcrumb and pager in `doc.html`: with no section left they render nowhere. Ruling for the builder: remove the dead code, or drive both from the page's `menus.main` parent; ledger the choice.
- [ ] **Step 3:** `_index.md` "Documentation" list: group under Guide / Reference / Why KDL?, with `config.md`; fix the outdated "a page per node" and "from crates.io" descriptions.
- [ ] **Step 4:** Build and run the checker. Expected: `ok`. Check `website/public/llms.txt` lists exactly install, getting-started, recipes, config, cli, why-kdl (order of the menu). View the header and a long page at desktop width and at 375 px (`rask docs serve`) and confirm the dropdowns, the Why KDL? link and the TOC work in both.
- [ ] **Step 5:** Commit `docs: add Guide and Reference navigation and page contents`.
