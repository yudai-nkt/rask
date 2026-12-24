# Home page hero

## Intent

The docs site stays minimal: no landing page. Only the home page's first view gets a small
hero that looks good. The documentation (the current home content) starts right below it.

## Goals

- A hero at the top of the home page, above the existing content.
- A recording of rask's picker in the hero, showing the task to inputs to command flow.
- Light and dark modes, like the rest of the site.

## Non-goals

- Landing-page sections such as features, testimonials or a comparison.
- A hero on any page other than the home page.
- Recordings checked into the repository.

## Anti-goals

- A hero that pushes the documentation below a long scroll.
- Script on the page. The site has none today.
- Motion that ignores `prefers-reduced-motion`.

## Approaches

Three layouts were mocked up
(https://claude.ai/artifact/2DtedaY8iqH3AGBSsvQTS5):

- **A: headline only.** A large two-line headline, the install command and a "Get started"
  link. It is the quietest of the three, but shows nothing of rask itself.
- **B: code first.** A one-line headline, then `rask.kdl` and its terminal output in one
  panel.
- **C: terminal.** A centred headline over a large picker screen.

**Chosen:** C, the terminal. The user first chose B's layout with C's content, then switched
to C's layout as well after seeing it at desktop width: the hero is centred, the headline
breaks over two lines, and the recording sits below it. The user then asked for a smaller
headline, less space above it and a smaller recording, so the whole hero fits in the first
view at 1280×800.

For the panel, the format had to be an animated WebP or an animated SVG. The user chose an
animated WebP, recorded with VHS and converted with ffmpeg from WebM. The options weighed:

- **VHS, then ffmpeg to WebP (chosen).** The tape scripts every keystroke, so CI drives the
  picker the same way on every run. Charm maintains VHS, and v2 needs no browser or ttyd.
  The result is a raster: the same on every screen, larger than SVG.
- **A scripted asciinema cast (autocast), then an SVG converter (asg, svg-term-cli).**
  Small and sharp, but autocast has had one release (0.1.0, 2023). An SVG in an `<img>`
  cannot use the site's fonts, so the text falls back to the viewer's monospace font.
- **Recorders such as termtosvg-ng, termsvg or ttysvg.** They record a person typing, so
  CI would need a separate driver such as expect to work the picker.
- Upstream VHS has no SVG output; only the agentstation/vhs fork does.

WebM is the intermediate rather than GIF, so the colours are not cut to GIF's 256-colour
palette before the WebP is encoded.

A `<video>` was the alternative to an image: it is smaller, but it needs script to honour
reduced motion. A `<picture>` can switch to a still image with a media query alone.

## Design

**Hero** (`website/layouts/home.html`, styles in `website/assets/style.css`), centred in the
48rem column:

- `<h1>`: "A task runner configured in KDL", at 2.5rem on two lines ("A task runner" /
  "configured in KDL"), with "KDL" underlined in the accent colour. It replaces today's
  visually hidden `<h1>`.
- A line below: "For humans and coding agents."
- The install command `cargo install rask-cli` in a bordered box with a `$` prompt (no copy
  button, since the page has no script), and a "Get started" link to `getting-started.md`.
- The recording, centred and at most 36rem wide, in a frame with rounded corners and a
  shadow:
  `<picture><source media="(prefers-reduced-motion: reduce)" srcset="…still…"><img …animated…></picture>`.
  The `<img>` has `width`/`height` so nothing shifts as it loads. Its `alt` describes the
  flow.

**Recording.**

- Tape: `website/demo/hero.tape`, recorded in the repository root against the repository's
  own `rask.kdl`. The user chose this over a separate demo file for now.
- Flow:
  1. Type `rask --dry-run`.
  2. In the picker, type `fm` and choose `fmt rust`.
  3. Answer `y` to `--check`.
  4. The output `cargo fmt --check` is shown.
  5. Hold for a beat, and loop.
- Terminal colours: Everforest Dark in both site modes.
- Font: Maple Mono, chosen by the user. Its rounded forms match Nunito, the site's and the
  wordmark's typeface. It is set in the tape and installed in CI, so local and CI
  recordings match. The ligature-free cut, Maple Mono NL, is used, so `--` in `--dry-run`
  and `--check` stays two hyphens.
- Output:
  - VHS renders `website/demo/hero.webm`, an intermediate file, git-ignored. It stays out
    of `website/static/`, which is published, and out of `target/`, which is Cargo's.
  - ffmpeg encodes the animated `hero.webp` (looping) and the still `hero-still.webp`,
    the final frame, into `website/static/demo/`, which is git-ignored. Nothing generated
    is committed.
- A task `docs demo` in `rask.kdl` builds rask, runs VHS, and runs ffmpeg twice, as
  `run` lines; no wrapper script.
- Tooling:
  - VHS is pinned in `aqua.yaml`. VHS v2 needs no ttyd or browser.
  - ffmpeg is installed outside aqua: Homebrew locally, apt in CI if the runner lacks it.
  - Maple Mono NL: `brew install --cask font-maple-mono-nl` locally; in CI, a pinned release
    archive from GitHub, checked against its sha256.

**CI** (`.github/workflows/docs.yaml`): the build job already builds rask and installs aqua.
It runs `rask docs demo` before `rask docs build`, so the recording ships in the Pages
artifact. The workflow's `paths` filter does not cover `src/`, so a change to rask's picker
reaches the recording on the next site change, as the rest of the site already does.

**Without a recording** (a fresh clone running `rask docs serve`): the hero renders without
the panel. `home.html` checks for the file (`os.FileExists`) and leaves the `<picture>` out,
so there is no broken image.

**Home content** (`website/content/_index.md`) is left as it is. The Markdown copy and
llms.txt read it, so it keeps rask's one-line description, and the change does not
conflict with #24, which edits the same file. The user may revisit this at review.

## Left to the builder

- Frame size, font size and typing speed in the tape:
  - Width 1200 at font size 24 and padding 24: shown at 36rem (576px), the text is about
    11.5px, at about 2× density, and the picker's whole task list fits on one page.
  - Height: measured from the picker's rows in a first recording, plus padding.
  - Length about 10 s, enough for the flow at a normal pace. Size about 500 KB, a guide
    for an image in the first view, to revisit once the real size is known.
- How the hero stacks on narrow screens.
- The exact `alt` text.
- How `docs demo` makes the tape run this checkout's rask locally. CI already puts
  `target/debug` on `PATH`.
