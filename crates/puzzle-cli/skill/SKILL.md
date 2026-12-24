---
name: puzzle
description: Puzzle (the `puzzle` CLI) builds Markdown workspaces into PDF and HTML. Use when writing or editing documents in a workspace with a build-targets.toml, building PDF or HTML, adding diagrams or tables, changing the profile or theme, fixing [E_...] or [W_...] diagnostics, reviewing a document with the user, or migrating a version 1 profile.
---

# Puzzle

Written by puzzle {{version}}. When `puzzle --version` says otherwise, regenerate this file with `puzzle --skill > .agents/skills/puzzle/SKILL.md`.

## Orient

A workspace is the directory that holds `build-targets.toml`. Run commands there, or pass `--cwd <dir>`; parent directories are not searched.

- `build-targets.toml`: one `[[targets]]` entry per document, with an `id` and a `root`.
- `config/build-profile.toml`: settings shared by every document. A target may add an overlay file, and a document's front matter overrides both.
- `<root>/src/index.md`: the document. Other files join it through `[include](path)` lines.
- `<root>/assets/resources/`: the sources of drawings, `drawio/*.drawio` and `wavedrom/json/*.json`.
- Design data, when the workspace has any, is kept in `model/index.yaml` and the YAML files it lists, outside every target.
- `<root>/assets/generated/`, `.puzzle/` and `dist/`: written by the build. Change the source and rebuild.

## Work loop

Leave out `--target` to take every enabled target.

1. Find the target: read `build-targets.toml`. Done when you hold its `id` and the files under `<root>/src/` to edit.
2. Edit the sources. Write headings without numbers and start included files at H2.
3. `puzzle format --target <id>`. It rewrites each source into one canonical form, so expect a diff beyond your edit: table columns re-aligned, blank lines normalised, `*em*` as `_em_`, `__b__` as `**b**`, Setext headings as `#` headings, trailing spaces dropped, CRLF as LF, bullets set to `[format] list-marker`, ordered lists renumbered, and section numbers written. Code blocks, front matter and HTML blocks stay as written. Done when it exits 0.
4. `puzzle lint --target <id>`. It checks the prose and the links; `--fix` repairs what it can, and `--json` prints the findings as JSON. Done when it exits 0.
5. `puzzle build --target <id> --format all`. Diagnostics print on stderr as `file:line:column [CODE] message`, and a target with an error writes no output. Done when it exits 0 and every warning is fixed or reported to the user as not yours.
6. `puzzle verify --target <id>`. It rebuilds the PDF and checks it, including at least two pages. Done when it exits 0.
7. Finish when `puzzle format --target <id> --check` and `puzzle lint --target <id>` exit 0 on the final sources.

## Gotchas

- The first H1 is the document title and H2 is a chapter. Without an H1 the build stops with `E_DOC_TITLE_MISSING`.
- Section numbers are generated: a number typed in a heading is replaced at build time, and `puzzle format` writes the numbers into the source.
- A line that holds only an image is a numbered figure, and its alt text is the caption. Image paths are relative to the file that holds them. Tables get no number or caption.
- The build draws `<root>/assets/resources/wavedrom/json/<name>.json` to `<root>/assets/generated/wavedrom/<name>.svg`, which does not exist before the first build. From `src/index.md` the image path is `../assets/generated/wavedrom/<name>.svg`. A `.drawio` source works the same way under `drawio/`.
- A block quote that opens with `[!NOTE]`, `[!TIP]`, `[!IMPORTANT]`, `[!WARNING]` or `[!CAUTION]` is an alert.
- A comment such as `<!-- pdf-table: compact -->` above a table sets how that table is laid out; blank lines may sit between them, and several comments stack. A lone `---` is a page break.
- Raw HTML is limited to a few inline tags and the block elements `<table>` and `<img>`. Any other block is `E_DOC_HTML_UNSUPPORTED`.
- `@` and `$` are plain text: there are no cross references and no math.
- Diagrams are fences: `mermaid`, `packet`, `registermap`, `memorymap`, `dipsw` and `apidoc`; their aliases and the routing of `mermaid` fences are on the diagrams page. A fence that cannot be drawn stops the build with `E_DSL_RENDER`.
- Design data is the YAML under `model/`; it is the original. Tables and diagrams come from it through `model` fences, so do not copy them into the Markdown. After changing the data, run `puzzle model check`.
- The fonts of the `blueprint`, `datasheet` and `report` designs are bundled. Noto Serif CJK JP, which `formal` and `classic` use, comes from the system or from `[fonts] dirs`. A missing font is `E_FONT_MISSING`.
- When draw.io is not on `PATH` as `drawio` (`E_TOOL_DRAWIO`), set `PUZZLE_DRAWIO=<path of the executable>` in the workspace's `.env`, not in the shared profile.
- `[theme] id` picks the design, `[theme] colors` the colour theme, and tables such as `[theme.heading]`, `[theme.list]` and `[theme.alert]` the component styles of headings, captions, quotes, lists, alerts, code blocks and tables (`puzzle theme list` shows every one). The three choices are independent.
- Front matter holds the document's own values (`doc-id`, `version`, `date`, `revisions`, `features`) and overrides the profile for the settings both have (`author`, `confidential`, `watermark`, `stamps`, `cover-theme`, `cover-seed`, `color-theme`).

## Look it up

- `puzzle --help` and `puzzle <command> --help`: commands and flags.
- `puzzle schema profile` and `puzzle schema targets`: every configuration key with its type, default and limits.
- `puzzle model schema <kind>`: the JSON Schema of a design data file (`model`, `requirements`, `test`, `hardware`, `software`, `memory`, `parameters`, `events`, `glossary`, `hazards`, `records`, `frame`, `view`, `export`).
- `puzzle model show <ID>`: one element of the design data with its links.
- `puzzle theme list` and `puzzle theme show <id>`: the designs, colour themes and component styles, and their defaults.
- `puzzle theme use <id> --colors <name> --alert <name>`: changes the design, colour theme or component styles by writing the profile; `puzzle theme use --help` lists every option.

## Reference pages

Print a page when its condition holds:

- `puzzle --skill getting-started`: creating a workspace or adding a document.
- `puzzle --skill writing`: front matter keys, includes, figures, alerts, tables, inline HTML.
- `puzzle --skill diagrams`: writing a diagram fence or a WaveDrom or draw.io file, or fixing a `PKT_E*`, `WG_E*` or `BM_E*` diagnostic.
- `puzzle --skill configuration`: setting a profile key or an overlay, or fixing an `E_CONFIG_*` diagnostic.
- `puzzle --skill commands`: options, exit codes or the exact behaviour of a command.
- `puzzle --skill themes`: choosing a design, colour theme, cover or component style.
- `puzzle --skill lint`: choosing lint rules, allowed or forbidden words or dictionaries, switching a rule off for a file or a line, or reading a lint finding.
- `puzzle --skill review`: letting the user comment on a document in the browser, or handling the comments (`puzzle review list`).
- `puzzle --skill model`: writing data under `model/` or a `model` fence, or fixing an `E_MODEL_*` diagnostic.
- `puzzle --skill migrating`: an `E_CONFIG_VERSION` diagnostic or a version 1 profile; run `puzzle migrate --dry-run` first.
