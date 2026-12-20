# Documentation site — design

Date: 2026-12-20
Status: approved

## Intent

A place to learn how to use rask, read by humans and by coding agents. A side benefit is
dogfooding: building and serving the site become rask tasks in this repository.

## Goals

- A static site built with Hugo, from `website/`, with no external theme: the layouts and
  CSS live in the repository.
- Pages (first version):

  ```
  /                   what rask is, a short example, install
  /getting-started/   write a first rask.kdl and run it
  /config/            rask.kdl reference: task, flag/option/arg, run (opt/pos,
                      if=/unless=, (var)/(cmd)), env, call, group, hook
  /cli/               CLI: arguments, --dry-run, the picker, JSON listing, exit codes
  /recipes/           worked examples: fmt/lint groups, a check task, a pre-commit hook
  ```

  Reference-heavy; one tutorial page.
- For agents, through Hugo output formats:
  - `/llms.txt`: an index of the pages (title, URL, description), per llmstxt.org;
  - a Markdown copy of each page at the page's URL plus `.md` (e.g. `/config.md` for
    `/config/`), from the page's source (`ugly = true` on that output format);
  - `/llms-full.txt`: all pages' Markdown concatenated.
- KDL code blocks highlighted at build time (Hugo's Chroma has a KDL lexer), styled by
  classes in the site's own CSS.
- The docs describe the latest release. The site is published from `main`; the docs for a
  release are updated on `main` right before it is tagged, so `main` does not document
  unreleased behavior for long.
- Hugo is installed through `aqua.yaml`, like the other tools.

## Non-goals

- No external theme, no Hugo Modules, no Node.js.
- No full-text search in the first version (Pagefind is the likely later addition).
- No per-version docs: the site shows the latest release only.
- No publishing from release tags.
- No checking that the KDL examples in the docs parse. Worth doing later (it may need a
  rask command that validates a config); out of scope here.
- No agent skill (`SKILL.md`); a thin one that points to the site may follow separately.

## Decisions

- **Directory:** `website/`. The existing `docs/` holds development documents (specs,
  plans, release steps) and stays as is.
- **rask tasks:** a `docs` group in `rask.kdl` with `serve` (local preview) and `build`
  (production build). `check` does **not** call `docs build`: building is not a check.
  The pre-commit hook does not run it either.
- **CI and publishing:** one workflow, `.github/workflows/docs.yaml`, triggered only by
  changes that can affect the build: `website/**`, any files outside `website/` that the
  build reads (e.g. logo assets, if mounted), `aqua.yaml`, `aqua-checksums.json`,
  `rask.kdl` and the workflow file itself.
  - On pull requests it runs `rask docs build` with rask built from the commit (as
    `ci.yaml` does), so a broken site is found before merge.
  - On pushes to `main` it builds the same way and deploys to GitHub Pages
    (`actions/upload-pages-artifact` + `actions/deploy-pages`, environment
    `github-pages`). The base URL (`https://yudai-nkt.github.io/rask/`) comes from
    `actions/configure-pages` rather than being hard-coded.
  - `release.yaml` is unchanged.
  - Pages must be set to "GitHub Actions" as its source once, by hand. The default
    deployment rule of the `github-pages` environment (default branch only) fits as is.
- **Release steps:** `docs/releasing.md` gains a step before the version bump: update the
  site for the release on `main`. It also notes the one-time Pages setting.
- **First content:** the first version of the site documents v0.2.0.
- **Look:** plain and readable, designer's call: a single column of prose with a page list
  for navigation, light and dark schemes via `prefers-color-scheme`, the existing logo
  (`assets/logo/`) in the header and as the favicon, and the brand green `#96F570` as an
  accent. No JavaScript is needed for any of it.

## Left to the builder

- Hugo's configuration and template layout, the exact `hugo` command lines in the tasks,
  and how the logo files reach the site (mount, copy or reference).
- The wording of the pages, using the specs in `docs/superpowers/specs/` and the README as
  sources; the reference must match the behavior of the current release.
- The CSS and the Chroma style (one light and one dark palette).
