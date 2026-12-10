---
name: puzzle
description: Puzzle (the `puzzle` CLI) builds Markdown workspaces into PDF and HTML. Use when writing or editing documents in a workspace with a build-targets.toml, building PDF or HTML, adding diagrams or tables, changing the profile or theme, fixing [E_...] or [W_...] diagnostics, or migrating a version 1 profile.
---

# Puzzle

Written by puzzle {{version}}. When `puzzle --version` says otherwise, regenerate this file with `puzzle --skill > .agents/skills/puzzle/SKILL.md`.

## Orient

A workspace is the directory that holds `build-targets.toml`. Run commands there, or pass `--cwd <dir>`; parent directories are not searched.

- `build-targets.toml`: one `[[targets]]` entry per document, with an `id` and a `root`.
- `config/build-profile.toml`: settings shared by every document. A target may add an overlay file, and a document's front matter overrides both.
- `<root>/src/index.md`: the document. Other files join it through `[include](path)` lines.
- `<root>/assets/resources/`: the sources of drawings, `drawio/*.drawio` and `wavedrom/json/*.json`.
- `<root>/assets/generated/`, `.puzzle/` and `dist/`: written by the build. Change the source and rebuild.

## Work loop

Leave out `--target` to take every enabled target.

1. Find the target: read `build-targets.toml`. Done when you hold its `id` and the files under `<root>/src/` to edit.
2. Edit the sources. Write headings without numbers and start included files at H2.
3. `puzzle format --target <id>`. It writes the section numbers and normalises lists. Done when it exits 0.
4. `puzzle lint --target <id>`. It checks Japanese prose; `--fix` repairs what it can. Done when it exits 0.
5. `puzzle build --target <id> --format all`. Diagnostics print on stderr as `file:line:column [CODE] message`, and a target with an error writes no output. Done when it exits 0 and every warning is fixed or reported to the user as not yours.
6. `puzzle verify --target <id>`. It rebuilds the PDF and checks it, including at least two pages. Done when it exits 0.
7. Finish when `puzzle format --target <id> --check` and `puzzle lint --target <id>` exit 0 on the final sources.

## Gotchas

- The first H1 is the document title and H2 is a chapter. Without an H1 the build stops with `E_DOC_TITLE_MISSING`.
- Section numbers are generated: a number typed in a heading is replaced at build time, and `puzzle format` writes the numbers into the source.
- A line that holds only an image is a numbered figure, and its alt text is the caption. Image paths are relative to the file that holds them, so from `src/index.md` a generated SVG is `../assets/generated/wavedrom/name.svg`. Tables get no number or caption.
- A block quote that opens with `[!NOTE]`, `[!TIP]`, `[!IMPORTANT]`, `[!WARNING]` or `[!CAUTION]` is an alert.
- A comment such as `<!-- pdf-table: compact -->` right above a table sets how that table is laid out. A lone `---` is a page break.
- Raw HTML is limited to a few inline tags and the block elements `<table>` and `<img>`. Any other block is `E_DOC_HTML_UNSUPPORTED`.
- `@` and `$` are plain text: there are no cross references and no math.
- Diagrams are fences: `mermaid`, `packet`, `registermap`, `memorymap`, `dipsw` and `apidoc`. A fence that cannot be drawn stops the build with `E_DSL_RENDER`.
- Japanese fonts come from the system or from `[fonts] dirs`. A missing font is `E_FONT_MISSING`.
- `[theme] id` picks the design, `[theme] colors` the colour theme, and `[theme.alert]`, `[theme.code]` and `[theme.table]` the component styles. The three choices are independent.
- Front matter keys such as `doc-id`, `version`, `date`, `author`, `watermark`, `color-theme` and `revisions` override the profile for that document.

## Look it up

- `puzzle --help` and `puzzle <command> --help`: commands and flags.
- `puzzle schema profile` and `puzzle schema targets`: every configuration key with its type, default and limits.
- `puzzle theme list` and `puzzle theme show <id>`: the designs, colour themes and component styles, and their defaults.

## Reference pages

Print a page when its condition holds:

- `puzzle --skill getting-started`: creating a workspace or adding a document.
- `puzzle --skill writing`: front matter keys, includes, figures, alerts, tables, inline HTML.
- `puzzle --skill diagrams`: writing a diagram fence or a WaveDrom or draw.io file, or fixing a `PKT_E*`, `WG_E*` or `BM_E*` diagnostic.
- `puzzle --skill configuration`: setting a profile key or an overlay, or fixing an `E_CONFIG_*` diagnostic.
- `puzzle --skill commands`: options, exit codes or the exact behaviour of a command.
- `puzzle --skill themes`: choosing a design, colour theme, cover or component style.
- `puzzle --skill lint`: choosing lint rules or dictionaries, or reading a lint finding.
- `puzzle --skill migrating`: an `E_CONFIG_VERSION` diagnostic or a version 1 profile; run `puzzle migrate --dry-run` first.
