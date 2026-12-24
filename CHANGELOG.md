# Changelog

All notable changes to Puzzle are listed here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html). Before 1.0.0, a minor version may change behaviour.

## 0.3.0 - 2026-12-24

### Added

- `puzzle lint` finds broken links with the new preset `links`, which `puzzle init` switches on: `link-heading` for `#id` links to a heading the document does not have, with the heading that was probably meant, and `link-file` for relative paths that do not exist. `puzzle lint --external` also asks with `curl` whether the URLs answer (`link-url`).
- `[[lint.forbid]]` lists words, or regular expressions, that must not appear, each with a message and a severity. `[lint] allow` lists the ones no rule reports.
- Every lint rule takes `severity = "warning"`. Warnings are shown and do not change the exit code.
- `[[lint.overrides]]` sets rules for the files that match its globs. The comments `<!-- puzzle-lint-disable [rule...] -->`, `<!-- puzzle-lint-enable [rule...] -->` and `<!-- puzzle-lint-disable-line [rule...] -->` switch rules off inside a document; `--fix` leaves such text as it is.
- The preset `en` checks English text: spelling (`en-spelling`, with American and British word lists built in), a word written twice (`en-repeated-word`) and `a` or `an` before the wrong sound (`en-article`).
- `puzzle lint --json` prints the findings as `puzzle-lint/v1` JSON.
- `puzzle review` opens a document in the browser and takes comments on the selected text, in paragraphs, tables, code, alerts, figures and footnotes. The comments follow their text when the document changes, and the page also lists the lint findings. For a coding agent, `puzzle review list --json` gives the comments with their source lines, or with the element of the design model that a generated table row or diagram shows; `puzzle review reply` answers, and `puzzle review wait` waits for the next comment. `puzzle --skill review` prints the page about it.
- `[review] dir` names the directory of the comments, `.puzzle/_review` by default. `puzzle clean` does not remove it.
- `puzzle update` installs the latest release over a `puzzle` that an installer script installed. `--check` only says whether there is one, with exit code 1 if so.

## 0.2.2 - 2026-12-22

### Fixed

- Bold code is bold on every machine. Intel One Mono was bundled in Regular only, so without its Bold installed, bold code was drawn in Regular with no diagnostic. The Bold of the same version (1.5.0) is now bundled too.

## 0.2.1 - 2026-12-22

### Added

- Noto Sans CJK JP and Noto Sans Mono CJK JP (Regular and Bold) are bundled, so the `blueprint`, `datasheet` and `report` designs build without any font installed. `formal` and `classic` still take Noto Serif CJK JP from the system or from `[fonts] dirs`. The binary grows by about 40 MB.
- `PUZZLE_DRAWIO` names the draw.io executable of one machine and replaces `[tools] drawio`. It is read from the environment, then from a `.env` file in the workspace, which `puzzle watch` follows and `puzzle init` lists in `.gitignore`. On Windows, where the executable is `draw.io.exe`, this avoids a copy or a shim named `drawio.exe`.

### Changed

- Building from source needs a clone made with Git LFS, which holds the Japanese fonts. Without them the build stops and says to run `git lfs pull`.

## 0.2.0 - 2026-12-21

### Added

- The design model: YAML files under `model/`, entered at `model/index.yaml` (with `sources` globs and optional product `variants`), hold requirements, tests, hardware, software, memory, OpenAPI/AsyncAPI protocols with `x-puzzle-*` extensions and binary frames, parameters, events, a glossary, hazards and user-defined records. Puzzle loads them into one graph of elements and links, checks ids, link targets and kinds, intra-domain references and variants, and reports every mistake with `E_MODEL_*` (and `W_MODEL_*` in `puzzle model check`), including unknown keys, bad references, invalid matrices, coverage and quality rules, and CJK radicals or `TODO(` in text. OpenAPI and AsyncAPI files stay standard documents; their additions all sit under `x-puzzle-*`.
- A `model` fence in a Markdown source expands to tables and diagrams generated from the model: generic `table` and `trace` views, and views for requirements, tests (`test-items`, `test-cases`, `test-coverage`), hardware (`io-map`, `nets`, `bus-map`, `connector`, `block-diagram`), software (`components`, `component-diagram`, `interfaces`, `tasks`, `state-diagram`, `state-table`), memory (`memory-map`, `regions`, `register-map`, `registers`), protocols (`operations`, `operation`, `messages`, `schema`, `frame`, `frame-table`), parameters, events, the glossary and `fmea`. Views take their arguments in YAML, accept `columns`, `table` directives, `variant` and diagram captions, and write the existing GFM table, `mermaid`, `memorymap`, `registermap` and `packet` fences. A broken model fails only the targets that use a `model` fence, and the files the model read are build inputs.
- `puzzle model` commands: `check` (prints errors and warnings), `export` (`puzzle-model-export/v1` JSON for scripts and coding agents, including resolved test bases, references, coverage rows and suite quality), `show` (one element and its links, as text or JSON), `ids` (gives missing test items the next free id and rewrites the files) and `schema` (JSON Schemas for every model file, frame, view and the export). `puzzle --skill model` prints the design model reference page.
- `puzzle lint` reads the glossary's `avoid` words into a prh dictionary written to `.puzzle/model/glossary.prh.yml` and added after the configured prh dictionaries; a term's `avoid` words are replaced with its `term`. An error in a glossary file fails the lint.

## 0.1.8 - 2026-12-10

### Added

- `puzzle --skill` prints a skill for coding agents: a complete `SKILL.md` with the workspace layout, the work loop (`format`, `lint`, `build`, `verify`), the gotchas no command reveals, and pointers to `puzzle --help`, `puzzle schema` and `puzzle theme`. It works anywhere, needs no workspace, and names the version that wrote it, so a copy saved with `puzzle --skill > .agents/skills/puzzle/SKILL.md` shows when it is stale.
- `puzzle --skill <topic>` prints one reference page: `getting-started`, `writing`, `diagrams`, `configuration`, `commands`, `themes`, `lint` or `migrating`. The pages are the documentation in `docs/`, embedded in the binary and adapted for an agent: links to other pages become pointers to `puzzle --skill <topic>`, and images become their descriptions. An unknown topic, or `--skill` with a subcommand, is `E_USAGE`.
- Four more component styles, chosen like the alert, code and table styles. `[theme.heading] style` picks one of eight heading looks (`rule`, `underline`, `panel`, `number`, `chapter`, `block`, `side`, `plain`); the first five are what the five designs drew, so each design keeps its own as its default. `[theme.caption] style` picks the figure caption (`label`, `plain`, `left`, `strip`), `[theme.quote] style` the block quote (`native`, `bar`, `indent`, `mark`, `box`) and `[theme.list] style` the bullet and numbered lists (`native`, `dot`, `dash`, `square`, `plain`). `native` is the design's own quote or list, which the PDF and the HTML drew differently before. Every style works in every design and colour theme, in both outputs, with `[numbering]`, the table of contents and its page numbers, the running headers, the PDF bookmarks, the HTML heading anchors, and a heading that always stays on the page of the paragraph after it. A profile without the keys renders every design as before. The keys are valid in per-target overlays too, and an unknown name is `E_THEME_STYLE_UNKNOWN`.
- `[theme.heading] chapter-break` says whether a chapter starts a new page, in the PDF and when the HTML is printed (`true` in every design but `@puzzle/datasheet`), and `[theme.caption] position` puts a figure caption `below` (the default) or `above` its figure, in the PDF and the HTML.
- `puzzle theme list` shows the four new groups and each design's defaults for all seven, `theme show` prints a design's default heading, caption, quote and list style, and `theme use` takes `--heading`, `--caption`, `--quote` and `--list`.

### Changed

- Headings, figure captions, quotes and lists are drawn by shared Typst components `themes/_shared/typst/components/{heading,caption,quote,list}.typ` and by `themes/_shared/html/components.css`; the designs supply sizes, spacing and the colours of their numbers and captions. With the default styles the PDF pages and the HTML of every design are unchanged: the rendered pages and screenshots of a sample with chapters, sections down to the fifth level, figures, quotes and nested lists are identical to those of 0.1.7.

## 0.1.7 - 2026-12-10

### Added

- Component styles, a third choice beside the design and the colour theme. `[theme.alert] style` picks one of seven alert looks (`bar`, `box`, `strip`, `tint`, `tab`, `card`, `minimal`), `[theme.code] style` one of six code block looks (`box`, `bar`, `soft`, `plain`, `header`, `dark`) and `[theme.table] style` one of four table looks (`rule`, `grid`, `zebra`, `band`). Every style works in every design, colour theme, and in both outputs; each design names a default for each, the look it had, so a profile without the keys is unchanged. The keys are valid in per-target overlays too, which merge them key by key. An unknown name is `E_THEME_STYLE_UNKNOWN` and lists the valid names. The JSON Schema enumerates the names.
- `[theme.code] line-numbers` numbers the lines of a code block in the PDF and the HTML with every style (the HTML needed one `<span>` per line, which `puzzle-html` now writes), and `language-label` shows the language of a block in a corner of it. The `dark` code style derives its syntax colours from the palette's syntax roles by lightening each only as far as needed to reach 4.5:1 on the dark ground.
- `puzzle theme list` shows the component styles as three groups, `theme show` a design's default styles, and `theme use` takes `--alert`, `--code` and `--table`.

### Fixed

- WaveDrom diagrams follow a document's front matter `color-theme`. They were drawn before the document was read, so a document that chose its own colour theme got WaveDrom figures in the profile's. A build now draws the WaveDrom SVGs a document shows in that document's colours, into `.puzzle/<id>/diagrams/wavedrom/`, and points the document's image lines there. `assets/generated/wavedrom/<name>.svg` is still written, in the colours of the profile, as `puzzle assets` draws it.
- Diagrams no longer carry colours that belong to no palette. The `accent`, `fixed` and `muted` regions of a memory map and its gaps were fixed greys, the fills of WaveDrom's data boxes (wave characters `2` to `9`) were wavedrom's pastels, the transport chips, the response and parameter statuses and the example block of an `apidoc` table in HTML were fixed hues, and an XY chart with several series drew them in a red hue in a greyscale palette. They are now mixes of the palette's colours, and in the `mono` colour theme every colour of every diagram, SVG and HTML, is a grey.

### Changed

- The palette that draws the diagrams carries the colour theme's alert colours and code fill. In an `apidoc` table in HTML, `2xx` and `Required` take the `tip` colour, `3xx` and `Optional` the `note` colour, `4xx` the `warning` colour and `5xx` the `caution` colour; each transport chip is a tint of one of the palette's colours; an example sits on a wash of the `code` colour instead of a dark block; and the text uses the document's body and code fonts instead of `system-ui`.
- With the default (blue) colour theme the drawings change a little: the memory map regions are tints of the palette's colours (`accent` of the accent, `note`, `warn` and `error` of the `tip`, `warning` and `caution` colours, `fixed` and `muted` of `mute`) and the gaps between them a faint wash of `mute`; the data boxes of a WaveDrom diagram are tints of the palette; the apidoc HTML has the colours above. Mermaid, packet, register map, DIP switch and the SVG of `apidoc` are as before.
- The shared Typst components `themes/_shared/typst/components/` and the shared stylesheet `themes/_shared/html/components.css` draw alerts, code blocks and tables; the designs supply sizes and spacing. With the default styles the PDF pages and the HTML of every design are unchanged, with these exceptions: an alert taller than 100 mm now flows across pages in `@puzzle/classic`, `@puzzle/datasheet` and `@puzzle/report` (it moved to the next page whole before), an alert in `@puzzle/classic` (`tab`) now has its tab on the box, with no gap; code lines that are numbered (`@puzzle/blueprint`, `@puzzle/formal`) are laid out as a number column and a code column, so a wrapped line continues under the code, empty lines carry their number, and a token with no break point is cut at the frame; and the HTML page has an extra `<style>` element and `data-alert`, `data-code` and `data-table` attributes on `<main>`.

## 0.1.6 - 2026-12-09

### Added

- The colours of code follow the colour theme. Each palette has ten syntax roles (`syntax-comment`, `syntax-keyword`, `syntax-string`, `syntax-number`, `syntax-function`, `syntax-type`, `syntax-variable`, `syntax-attribute`, `syntax-operator`, `syntax-invalid`), each at least 4.5:1 against the palette's code fill (the `mono` palette's are greys), and `puzzle theme show` prints them. The highlight theme is made from the palette at build time for both the PDF and the HTML, so changing `[theme] colors` recolours the code and a design no longer ships a `highlight.tmTheme`. With its default palette each design keeps the highlight it had, except: `@puzzle/blueprint` comments, keywords and variables are a little darker to reach 4.5:1 (`#6a737d`, `#d73a49` and `#22863a` became `#656e78`, `#c53443` and `#1e7a34`), `@puzzle/report` comments and keywords likewise (`#7a7f87` and `#c2501f` became `#666a71` and `#b2481b`), `@puzzle/classic`'s `invalid` is grey (it was dark red) and its numbers `#1f1f1f` (they were `#141414`), and operators now have their own colour instead of the keyword colour in every design.
- Three more bundled designs: `@puzzle/datasheet` (a coloured bar with the product name and part number on every page, no cover, a two-column feature list, dense tables), `@puzzle/report` (a full-bleed dark title page, large chapter numbers, section numbers beside a thin rule) and `@puzzle/classic` (a frame on every page, a drawing-style title block, 第N章 chapter headings, Mincho text). Each has its own HTML stylesheet.
- Colour themes, independent of the design. `[theme] colors = "<name>"` picks a palette (`blue`, `navy`, `teal`, `green`, `orange`, `charcoal`, `burgundy` or `mono`, the last for printing in greyscale) for any design, and `color-theme` in a document's front matter picks one for that document. The palette gives a colour to every role the designs use (ink, accent, rule, surface, code, tint, the alert colours and more); `[theme] accent` and `accent2` still replace its accent colours. Each design names a default palette, so a profile without `colors` looks as before. An unknown name is `E_THEME_COLORS_UNKNOWN`. The diagrams are drawn in the document's palette.
- `puzzle theme list` lists the designs and the colour themes apart, `puzzle theme show <colour theme>` prints the colour of each role, and `puzzle theme use --colors <name>` sets `[theme] colors`.
- `features` in the front matter, a list of short statements. `@puzzle/datasheet` shows it as a two-column list on the first page; the other designs ignore it.
- A second bundled theme, `@puzzle/formal`, next to `@puzzle/blueprint`. It is the conservative style of a Japanese design document: a title page with a document control table (one column per `stamps` entry, with rows for the name, the date and a seal box), the confidentiality mark and the watermark, a revision history table (版 / 日付 / 内容 / 担当) on its own page, a table of contents with dotted leaders, numbered headings with a rule under each chapter title, a running header and a `page / total` footer, full-grid tables with a light header shade, bordered code and alert boxes, and black and one dark navy ink only, so it prints well in black and white. Its text is Noto Serif CJK JP with Noto Sans CJK JP headings, both read from the system. It has its own HTML stylesheet in the same style. Change `[theme] id` to switch; `puzzle theme list` and `puzzle theme show` list both themes.
- A theme can have one fixed title page instead of patterns. `@puzzle/formal` has `standard`, and `[cover] theme` accepts that name. The cover themes of a profile belong to its theme, so a profile that pins `mosaic` fails with `E_COVER_UNKNOWN` and a hint once `[theme] id` names another theme.
- A revision in the front matter may have an `author`. A 担当 column of the revision history shows it: always in `@puzzle/formal`, and in `@puzzle/blueprint` and in HTML only when some revision has one.

### Changed

- The designs write no colour of their own: `@puzzle/blueprint` and `@puzzle/formal` now read every colour from the roles of the colour theme, in Typst and in CSS. `theme.toml` names `default-colors` instead of a `[colors]` table. With the default palettes the look is as before: the body pages of `@puzzle/blueprint` differ by at most 2 of 255 in a colour channel, and the greys of its cover now follow the `ink` and `mute` roles.
- `@puzzle/formal` and `@puzzle/classic` take the heading font for all small print, so a design uses only the families its `theme.toml` lists.
- The revision history of every theme is headed 版 / 日付 / 内容 (it was 発行日 in `@puzzle/blueprint`).
- The fonts and the alert icons the bundled themes share moved from `themes/blueprint/` to `themes/_shared/`; a theme's `theme.toml` lists what it mounts in `shared`. `typst/cover.typ` and `typst/cover-kit.typ` are no longer required of a theme.

## 0.1.5 - 2026-12-08

### Fixed

- `puzzle migrate` recognises the technical-blue theme of a version 1 profile by its id, whatever the scope in front of it (any scope but `local`), and writes `[theme] id = "@puzzle/blueprint"`. Other `@<scope>/<id>` themes are not copied, and a note says so. Its messages show only the theme id and never the scope.
- `NOTICE` carries the full MIT permission notice for the ported libraries, the Octicons icons and the lint rule data, and states that the vendored WaveDrom code is used under Apache-2.0. The third-party licence page says where `EPL-2.0.txt` is in a release archive. `docs/install.md` pins the version examples to 0.1.5.
- With `[tables] directives = false`, a `<!-- pdf-table: ... -->` comment is ignored without checking its names, as `docs/writing.md` says. A misspelt name used to be reported as an error even though the comment had no effect.
- A `<!-- pdf-table: ... -->` comment above an `html` fence now applies to the first table in the fence, as it does above a raw HTML table. It used to be dropped.
- Rounding the column widths of a table with very many columns no longer gives one column a negative width. The remainder is now spread over the columns one unit at a time instead of being taken from the widest one.
- `puzzle format --section-numbers add` and `update` take a document's first H1 as its title and every later H1 as a chapter, as the build does. An included file that begins with an H1 used to be numbered as if the H1 were not there, so its sections were written one chapter behind what the build shows. Such an H1 now gets a number (`# 3. Part`) and counts as a chapter. The title is left alone. `remove` takes the same walk, so it strips the number of such an H1 in an included file too and leaves only the document's own title alone; a file that no document includes is still handled alone.
- `puzzle format` no longer repeats the work for every place a file is included. A file included many times, or a ladder of files that each include the next twice, was numbered again at every place, so the time grew with the number of places and not the number of files; each file is now numbered once and every later place only advances the numbers. Includes nested deeper than 64 files fail the document with `E_DOC_PARSE` and its include line, instead of exhausting the stack.
- `puzzle format` checks the depth of includes also where a file is included again: a deep file that was numbered under a shallow include and is included again under a deep one now fails the document with `E_DOC_PARSE`, whichever route comes first, instead of passing. A document whose walk failed (too deep, an overflow, a missing or circular include) now leaves every file it includes unwritten, whichever target holds the file and wherever it stands in the walk. A file that another, valid target holds, and a shared file outside every target's folder, used to be numbered for that target or on their own and written with numbers that disagree with the build.
- `puzzle format` no longer overflows a counter. A ladder of shared includes with more than `u32::MAX` sections used to wrap or panic; it now fails the document with `E_DOC_PARSE` (`more sections than a section number can count`) and writes nothing. A file included again is checked as numbering it again would be, also at the levels that a shallower heading resets (`###` and then `##`): it used to pass when only the shallowest level fitted.
- An alert taller than a page no longer overflows the page. Alerts up to 100 mm tall still stay on one page; a taller one flows across pages, with its title kept with the first lines of the text and the coloured rule drawn on every page.
- Rebuilt draw.io 26 labels no longer end a wrapped line wider than the label's box: the space between two words now counts toward the line's width, and is dropped only where the line breaks.

### Changed

- The HTML stylesheet of `@puzzle/blueprint` is written anew to follow the PDF layout: the header block, contents, headings, tables, alerts, code, figures and footnotes match the PDF's colours and rules. Code blocks in HTML have no line numbers.

## 0.1.4 - 2026-12-07

### Added

- `dipsw` fences draw DIP switch settings as a table: one row per setting, a cell per switch showing ON, OFF or don't-care, then the meaning and an optional note. The `title:` line is the figure caption, as for `packet`, `registermap` and `memorymap`.

### Fixed

- `puzzle format --section-numbers add` and `update` number the sections of a document in the order the build does, across the files its index includes, instead of starting again at 1 in every file. An included section file that begins with `## 2.` is no longer rewritten to `## 1.`; `--check` and `--dry-run` report only the files whose numbers differ from the build's.
- Several `<!-- pdf-table: ... -->` comments stacked above one table now all apply. The last one used to replace the earlier ones, so `compact` from one comment and `landscape` from the next reached the table alone or not at all. Blank lines inside the stack and before the table are allowed; any other block, text or comment ends the stack, and directives above that break do not apply to the table below. When `allow-break` and `keep-together` are both named, the table stays on one page, as in the TypeScript predecessor.

## 0.1.3 - 2026-12-07

### Added

- Alert titles show an icon for their kind in PDF and HTML: an information circle for a note, a light bulb for a tip, a speech bubble for important, a warning triangle for a warning and a stop sign for caution. The icons are GitHub Primer Octicons (MIT), stored in the theme, so a theme can replace them.

### Fixed

- `puzzle format --section-numbers update` and `remove` no longer eat numbers that belong to the title, such as `3.4 GHz` in an H4. They remove only numbers in the heading's level shape (`1.` for H2, `1.2.` for H3, with or without the final dot as `[numbering] style` says), and remove all of them, so `## 1. 1. Overview` becomes `## Overview`. Running them twice gives the same result as running them once. The build removes source numbers by the same rule.
- Draw.io labels keep every line with draw.io 26. draw.io 26 cuts multi-line and wrapped HTML labels to one line ending in `...` in the text that Typst draws; Puzzle now rebuilds those labels from the HTML label. Exports made with draw.io 32 are unchanged.
- Long inline code such as `sensor_reading_cache` no longer stretches the justified Japanese line before it. Inline code can now break after `_ . / : -` and between a lowercase and a capital letter. Copied or extracted text still gives the identifier whole.
- Inline code in a table cell is set at the cell's text size, with the same light fill as in body text. It was larger than the cell text.
- PDF tables narrower than the page are now as wide as the text area, so the rule under a table matches its top rule.

### Changed

- A section number in the other `[numbering] style` is now part of the title: with `style = "1"`, `update` turns `## 1. Overview` into `## 1 1. Overview`. To switch styles, run `puzzle format --section-numbers remove` before changing `[numbering] style`.
- Code blocks are set in a light grey box with a thin border and a line-number column, and they break across pages. Inline code gets the same light fill. The HTML theme matches.
- PDF table columns are sized by their content, like a browser's automatic table layout, instead of in near-equal shares. Short codes such as IDs stay on one line, and prose columns get the remaining width. Tables that fit the page keep their natural widths. Short katakana words no longer split inside a cell.
- The draw.io export cache is rebuilt once, because the export revision changed.

## 0.1.2 - 2026-12-07

### Fixed

- Draw.io drawings export with both draw.io 26.x and 32.x. Puzzle no longer passes `--theme` or `--page-index`, which mean different things or do not exist in 26.x. It takes the light colours from the SVG itself and exports each page of a multi-page drawing on its own.
- A failed draw.io export now reports draw.io's exit status and the last lines of its output instead of only "wrote no SVG".

## 0.1.1 - 2026-12-06

### Fixed

- The Linux binary runs on glibc 2.35 and later. The 0.1.0 binary needed glibc 2.43 and did not start on older systems such as Ubuntu 22.04 and 24.04.

## 0.1.0 - 2026-12-06

First release. Binaries for Linux x86_64 and Windows x86_64.

### Added

- `puzzle build` builds each target of a workspace into PDF, through an embedded Typst engine, and into a self-contained HTML file.
- Bundled diagram and table renderers: Mermaid flowcharts and sequence, state and class diagrams, packet layouts, register maps, memory maps, interface specification tables and WaveDrom timing diagrams. Draw.io drawings are exported with the draw.io desktop application.
- The bundled theme `@puzzle/blueprint`: covers with seven geometric patterns, running headers and footers, a watermark, a confidentiality mark, a table of contents and a revision history.
- `puzzle lint` with 35 Japanese prose rules, `puzzle format` and `puzzle unnumber`.
- `puzzle init`, `migrate`, `assets`, `watch` (live preview), `verify`, `clean`, `theme` and `schema`.
