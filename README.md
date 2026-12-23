# Puzzle

[![CI](https://github.com/sotola122/Puzzle/actions/workflows/ci.yml/badge.svg)](https://github.com/sotola122/Puzzle/actions/workflows/ci.yml)
[![Latest release](https://img.shields.io/github/v/release/sotola122/Puzzle)](https://github.com/sotola122/Puzzle/releases/latest)
[![License: Apache-2.0](https://img.shields.io/badge/license-Apache--2.0-blue)](LICENSE-APACHE)

Puzzle builds Markdown workspaces into formal technical documents: PDF through an embedded Typst engine, and self-contained HTML. One binary does the whole job, including the diagrams, with no browser and no Node.js.

<p>
  <img src="docs/images/sample-cover.png" alt="Cover page with a geometric pattern, a watermark and a stamp table" width="32%">
  <img src="docs/images/sample-diagram.png" alt="Body page with a section heading, a list, a diagram with a numbered caption and a footnote" width="32%">
  <img src="docs/images/sample-table.png" alt="Body page with an error-code table with inline code and a caution box with its icon" width="32%">
</p>

These pages come from [`fixtures/sample`](fixtures/sample), a short specification written in Japanese. Build it with `puzzle build` from that directory.

## Features

- One or more documents per workspace, written as Markdown split across files with `[include](path)` lines.
- Diagrams and tables drawn from text by bundled renderers: Mermaid flowcharts, sequence, state, class, ER and XY charts, swimlanes, packet layouts, register maps, memory maps, interface specification tables (`apidoc`) and WaveDrom timing diagrams. Draw.io drawings are exported through the draw.io desktop application.
- A PDF layout set by one of five bundled designs, chosen with `[theme] id`: `blueprint` (a cover with one of seven geometric patterns), `formal` (the conservative style of a Japanese design document: a title page with a document control table, serif text, ruled tables), `datasheet` (a coloured bar on every page, a two-column feature list, dense tables), `report` (a full-bleed dark title page and large chapter numbers) and `classic` (a framed page, a drawing-style title block, 第N章 headings). Every design has running headers and footers, a watermark, a confidentiality mark, a table of contents, a revision history, and numbered sections and figures, and an HTML output in the same style.
- Eight colour themes (`blue`, `navy`, `teal`, `green`, `orange`, `charcoal`, `burgundy`, `mono`), chosen with `[theme] colors` and independent of the design: any design in any palette, with `mono` for printing in greyscale.
- A self-contained HTML file for every document, with CSS and images embedded.
- Japanese and English text in the same document.
- `puzzle lint`: 35 Japanese prose rules with automatic fixes for many of them, English spelling, broken links, and the words your repository allows or forbids. `puzzle format` formats the Markdown sources.
- `puzzle watch`: rebuilds on change and serves a live preview.
- `puzzle review`: opens a document in the browser, takes comments on its text, and gives them to a coding agent with the source lines. The answers show up on the page.
- Reproducible output: the same sources, fonts and version give the same PDF, and `SOURCE_DATE_EPOCH` fixes the creation date.

## Install

Linux and Windows on x86_64. On Linux:

```sh
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/sotola122/Puzzle/releases/latest/download/puzzle-cli-installer.sh | sh
```

Other ways, including Windows and [mise](https://mise.jdx.dev/), are in [docs/install.md](docs/install.md).

## Quick start

```sh
mkdir my-docs && cd my-docs
puzzle init            # creates build-targets.toml, config/ and docs/src/index.md
$EDITOR docs/src/index.md
puzzle build           # writes dist/docs/docs.pdf
puzzle build --format all   # PDF and HTML
puzzle watch           # rebuilds on change, preview at http://127.0.0.1:8000/
```

[Getting started](docs/getting-started.md) walks through the files `puzzle init` creates.

## For coding agents

`puzzle --skill` prints a skill for coding agents, written for the installed version. Save it where your agent reads skills:

```sh
mkdir -p .agents/skills/puzzle
puzzle --skill > .agents/skills/puzzle/SKILL.md
```

`puzzle --skill <topic>` prints one reference page; the skill says when to read each.

## Documentation

| Page | What it covers |
| --- | --- |
| [Installing Puzzle](docs/install.md) | Installer scripts, mise, manual download, building from source |
| [Getting started](docs/getting-started.md) | Workspace layout, first build, several documents in one workspace |
| [Writing documents](docs/writing.md) | The Markdown dialect: front matter, includes, figures, alerts, tables, inline HTML |
| [Diagrams](docs/diagrams.md) | Mermaid, packet, register map, memory map, `apidoc`, WaveDrom and draw.io |
| [Configuration](docs/configuration.md) | `build-targets.toml`, the build profile, overlays, environment variables, JSON Schema |
| [Commands](docs/commands.md) | Every subcommand, its options and exit codes |
| [Themes](docs/themes.md) | The five designs, the eight colour themes, title pages, fonts and HTML stylesheets |
| [Linting](docs/lint.md) | The rules, presets, options, links, allowed and forbidden words, prh dictionaries, `--fix`, `--json` |
| [Reviewing](docs/review.md) | Commenting on a document in the browser, and how an agent reads and answers the comments |
| [Migrating](docs/migrating.md) | Converting a profile version 1 workspace with `puzzle migrate` |
| [Changelog](CHANGELOG.md) | What changed in each release |

## Requirements

- Fonts. Puzzle bundles Inter, Intel One Mono, Noto Sans CJK JP and Noto Sans Mono CJK JP. Only the `formal` and `classic` designs need another: install Noto Serif CJK JP on the system, or put the font files in a directory listed under `[fonts] dirs`. A missing font stops the build with `E_FONT_MISSING`.
- Draw.io, only if a document has `.drawio` files: the [draw.io desktop application](https://github.com/jgraph/drawio-desktop/releases). Tested with draw.io 26.2.15 and 32.8.0. If it is not on `PATH` as `drawio`, set `PUZZLE_DRAWIO` in the workspace's `.env`. On Linux without a display, Puzzle runs it through `xvfb-run` when that is installed.
- A dictionary for the part-of-speech lint rules, only if you enable them. See [Linting](docs/lint.md).

## Status and versioning

Puzzle is at version 0.x. Versions follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html), and before 1.0.0 a minor version may change behaviour. [CHANGELOG.md](CHANGELOG.md) lists every change, and releases are on the [Releases page](https://github.com/sotola122/Puzzle/releases).

## License

Puzzle is licensed under the Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE)).

Ported and vendored code keeps its own copyright notices, which are collected in [NOTICE](NOTICE). The diagram layout uses `elk-layout`, which is under the Eclipse Public License 2.0; release archives carry its text as `EPL-2.0.txt`. Release archives also contain `THIRD-PARTY.html`, the licences of every Rust crate linked into the binary.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the work by you, as defined in the Apache-2.0 license, shall be licensed as above, without any additional terms or conditions.
