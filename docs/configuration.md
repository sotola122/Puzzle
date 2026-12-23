# Configuration

Two files configure a workspace: `build-targets.toml` lists the documents, and `config/build-profile.toml` holds the settings they share. A document can override parts of the profile with an overlay file, and its front matter overrides both ([Writing documents](writing.md#front-matter)).

Keys are written in kebab-case. An unknown key, a value of the wrong type or a value out of range is an error (`E_CONFIG_SCHEMA`) that names the key and the line. Where a text value is described as "empty means off", the empty string `""` switches the feature off, for example `watermark = ""`.

## build-targets.toml

```toml
[defaults]
profile = "config/profiles/internal.toml"

[[targets]]
id = "handbook"
root = "handbook"

[[targets]]
id = "manual"
root = "manual"
profile = "config/profiles/public.toml"
output = "release/user-manual.pdf"

[[targets]]
id = "draft"
root = "drafts"
enabled = false
```

| Key | Meaning |
| --- | --- |
| `[[targets]]` | One entry per document. At least one is required |
| `id` | Name of the target: lowercase letters, digits and `-`. Used by `--target` and in default output paths. Must be unique |
| `root` | Directory of the document, relative to the workspace. The source is `<root>/src/index.md` |
| `profile` | An overlay file for this target, a path inside `config/` |
| `output` | PDF path relative to the workspace: no `..`, ending in `.pdf`. Default `dist/<id>/<id>.pdf`. Two targets cannot share an output |
| `enabled` | `false` skips the target. Default `true` |
| `[defaults] profile` | The overlay used by targets that have no `profile` |

The workspace is the current directory, or the one given with `--cwd`. Puzzle does not look in parent directories; without a `build-targets.toml` it stops with `E_WORKSPACE_NOT_FOUND`. The HTML file is written next to the PDF with the extension `.html`.

## Overlays

An overlay is a TOML file that contains some sections of the profile. For a target, Puzzle uses the first of these that applies:

1. The file named by the environment variable `PUZZLE_PROFILE`. It applies to every target of that run.
2. The target's `profile` in `build-targets.toml`.
3. `[defaults] profile` in `build-targets.toml`.
4. `config/profiles/<id>.toml`, if the file exists.

The first three are explicit: a file that does not exist is `E_CONFIG_NOT_FOUND`, and a path outside `config/` is `E_CONFIG_SCHEMA`. The fourth is optional.

An overlay may contain only `[document]`, `[cover]`, `[toc]`, `[numbering]`, `[tables]`, `[pdf]` and `[verify]`. Any other section is an error. Keys written in the overlay replace the same keys of the profile; the rest of the profile stays.

```toml
# config/profiles/public.toml
[document]
confidential = ""
watermark = ""

[cover]
theme = "geometric"
```

With this overlay, the `manual` target above has no confidentiality mark and no watermark, and keeps the company, copyright year and every other value of the shared profile.

Precedence, from highest: the document's front matter, the overlay, `config/build-profile.toml`, the theme's defaults.

## The build profile

`config/build-profile.toml` must exist and must start with `version = "2"`. Every section and key is optional; the values below are the defaults.

### `[document]`

Values for the cover and the page footer.

| Key | Type | Default | Meaning |
| --- | --- | --- | --- |
| `company` | text | none | Company name on the cover and in the footer |
| `department` | text | none | Department |
| `author` | text | none | Default author. Front matter `author` overrides it |
| `copyright-year` | integer | none | Year in the footer's copyright line |
| `logo` | path | none | Logo image for the cover and the page footer, relative to the workspace root |
| `confidential` | text | none | Confidentiality mark. Empty means off |
| `confidential-color` | `#rrggbb` | `#c8102e` | Colour of the mark |
| `watermark` | text | none | Watermark text. Empty means off |
| `stamps` | list of text | `[]` | Headings of the stamp boxes on the cover. `@puzzle/formal` turns them into its document control table (name, date and seal rows) |

### `[cover]`

| Key | Type | Default | Meaning |
| --- | --- | --- | --- |
| `theme` | text | the theme's default | Cover theme of the theme in `[theme] id`: a pattern of `@puzzle/blueprint` and `standard` for `@puzzle/formal`. A name the theme does not have is `E_COVER_UNKNOWN`; leave the key out to switch themes with `[theme] id` alone |
| `ratio` | two numbers | `[7, 3]` | Relative sizes of the top-right and bottom-left patterns of `@puzzle/blueprint`; the other themes have no pattern. Both at least 0, the sum above 0 |
| `seed` | integer | `0` | Changes the random arrangement of a `@puzzle/blueprint` pattern |

### `[theme]`

| Key | Type | Default | Meaning |
| --- | --- | --- | --- |
| `id` | text | `@puzzle/blueprint` | The design: `@puzzle/blueprint`, `@puzzle/formal`, `@puzzle/datasheet`, `@puzzle/report` or `@puzzle/classic` ([Themes](themes.md)) |
| `colors` | text | the design's default | The colour theme: `blue`, `navy`, `teal`, `green`, `orange`, `charcoal`, `burgundy` or `mono`. A front matter `color-theme` overrides it. An unknown name is `E_THEME_COLORS_UNKNOWN` |
| `accent`, `accent2` | `#rrggbb` | the colour theme's | Replace the two accent colours of the colour theme |
| `alert.style` | text | the design's | The alert style: `bar`, `box`, `strip`, `tint`, `tab`, `card` or `minimal` |
| `code.style` | text | the design's | The code block style: `box`, `bar`, `soft`, `plain`, `header` or `dark` |
| `code.line-numbers` | true or false | the design's | Number the lines of a code block, in the PDF and the HTML |
| `code.language-label` | true or false | `false` | Show the language of a code block in a corner of it |
| `table.style` | text | the design's | The table style: `rule`, `grid`, `zebra` or `band` |
| `heading.style` | text | the design's | The heading style: `rule`, `underline`, `panel`, `number`, `chapter`, `block`, `side` or `plain` |
| `heading.chapter-break` | true or false | the design's | Whether a chapter starts a new page, in the PDF and when the HTML is printed. `true` in every design but `@puzzle/datasheet` |
| `caption.style` | text | `label` | The figure caption style: `label`, `plain`, `left` or `strip` |
| `caption.position` | text | `below` | `below` or `above` the figure |
| `quote.style` | text | `native` | The block quote style: `native` (the design's own), `bar`, `indent`, `mark` or `box` |
| `list.style` | text | `native` | The list style: `native` (the design's own), `dot`, `dash`, `square` or `plain` |

The `style`, `chapter-break` and `position` keys are written as the tables `[theme.alert]`, `[theme.code]`, `[theme.table]`, `[theme.heading]`, `[theme.caption]`, `[theme.quote]` and `[theme.list]` and are described in [Themes](themes.md#component-styles). An unknown style is `E_THEME_STYLE_UNKNOWN`. They are the only part of `[theme]` an [overlay](#overlays) may contain, and an overlay writes them key by key.

### `[fonts]`

| Key | Type | Default | Meaning |
| --- | --- | --- | --- |
| `body`, `heading`, `mono` | list of text | the theme's | Font families, in order of preference. Every family listed must be found, or the build stops with `E_FONT_MISSING` |
| `dirs` | list of paths | `["config/assets/fonts"]` | Extra directories to read font files from, relative to the workspace |

Fonts come from the theme, then `dirs`, then the system.

### `[toc]`

| Key | Type | Default | Meaning |
| --- | --- | --- | --- |
| `enabled` | boolean | `true` | Add a table of contents |
| `depth` | 1 to 5 | `3` | Heading levels listed, counted from H2 |

### `[numbering]`

| Key | Type | Default | Meaning |
| --- | --- | --- | --- |
| `enabled` | boolean | `true` | Number sections |
| `depth` | 1 to 5 | `4` | Heading levels numbered, counted from H2 |
| `style` | `"1."` or `"1"` | `"1."` | The form of the numbers `puzzle format` writes into the source |

### `[tables]`

| Key | Type | Default | Meaning |
| --- | --- | --- | --- |
| `break` | `"auto"` or `"keep"` | `"auto"` | `keep` keeps every table on one page, unless a directive says otherwise |
| `directives` | boolean | `true` | Read `<!-- pdf-table: ... -->` comments |
| `wide-columns` | integer, at least 2 | `7` | Tables with this many columns are set smaller |
| `long-cell` | integer, at least 20 | `80` | Cell length in characters that marks a table as long in HTML |
| `multiline-cell` | integer, at least 1 | `3` | Number of cells with line breaks that marks a table as long in HTML |

### `[html]`

| Key | Type | Default | Meaning |
| --- | --- | --- | --- |
| `stylesheets` | list of paths | `[]` | CSS files added after the theme's CSS in the HTML output. They do not affect the PDF |

### `[pdf]`

| Key | Type | Default | Meaning |
| --- | --- | --- | --- |
| `standard` | `""`, `"a-2b"`, `"a-3b"` | `""` | Write PDF/A-2b or PDF/A-3b. Empty writes a plain PDF |

### `[dsl.packet]`

Tunes the packet renderer ([Diagrams](diagrams.md#packet)).

| Key | Type | Default | Meaning |
| --- | --- | --- | --- |
| `width` | `"available"` or `"fixed"` | `"available"` | `available` draws at the width of the text area, so font sizes are the sizes on paper |
| `font-sizes` | table of numbers | the renderer's | Sizes in pt for `ruler`, `label`, `size`, `value`, `detail-title`, `detail-body`, `detail-stack` and `badge` |

### `[format]`

For `puzzle format`.

| Key | Type | Default | Meaning |
| --- | --- | --- | --- |
| `enabled` | boolean | `true` | When `false`, `puzzle format` does nothing |
| `list-marker` | `"-"`, `"*"`, `"+"` | `"-"` | Marker of bulleted lists |
| `patterns` | list of globs | `<root>/src/**/*.md` of every enabled target | Files to format |

### `[lint]`

For `puzzle lint`; see [Linting](lint.md).

| Key | Type | Default | Meaning |
| --- | --- | --- | --- |
| `enabled` | boolean | `true` | When `false`, `puzzle lint` does nothing |
| `patterns` | list of globs | same as `[format] patterns` | Files to check |
| `presets` | list | `[]` | `"ja-spacing"`, `"ja-technical-writing"`, `"en"` and `"links"` switch on groups of rules |
| `prh` | list of paths | `[]` | prh dictionaries |
| `dictionary` | path | none | Morphological analysis dictionary |
| `rules` | table | empty | A rule id mapped to `true`, `false` or a table of options. `severity = "warning"` works for every rule |
| `allow` | list of text | `[]` | Words, or `/regular expressions/`, that are not reported |
| `forbid` | list of tables | `[]` | Words that must not appear: `pattern`, `message` and `severity` (`"error"` or `"warning"`, default `"error"`) |
| `overrides` | list of tables | `[]` | Rules for some files: `files` (globs) and `rules` |

### `[verify]`

| Key | Type | Default | Meaning |
| --- | --- | --- | --- |
| `lint` | boolean | `false` | `puzzle verify` runs the lint first |

### `[preview]`

| Key | Type | Default | Meaning |
| --- | --- | --- | --- |
| `port` | 1 to 65535 | `8000` | Port of the `puzzle watch` and `puzzle review` servers. `--port` overrides it |

### `[review]`

| Key | Type | Default | Meaning |
| --- | --- | --- | --- |
| `dir` | path | `.puzzle/_review` | Where the comments of [`puzzle review`](review.md) are kept, one JSON file for each target. Not another place in `.puzzle/`, which `puzzle clean` empties |

### `[tools]`

| Key | Type | Default | Meaning |
| --- | --- | --- | --- |
| `drawio` | list of text | `["drawio"]` | The draw.io executable and the arguments to put before the export flags. [`PUZZLE_DRAWIO`](#environment-variables) replaces it on one machine |

### A complete profile

```toml
version = "2"

[document]
company = "Example Corp."
department = "Engineering"
author = "Example Team"
copyright-year = 2026
logo = "config/assets/logo.svg"
confidential = "Internal"
confidential-color = "#c8102e"
watermark = "Draft"
stamps = ["Approved", "Reviewed", "Author"]

[cover]
theme = "hexagon"
ratio = [7, 3]
seed = 7

[theme]
id = "@puzzle/blueprint"
accent = "#2b5797"
accent2 = "#3aa0c8"

[fonts]
body = ["Inter", "Noto Sans CJK JP"]
heading = ["Inter", "Noto Sans CJK JP"]
mono = ["Intel One Mono", "Noto Sans Mono CJK JP"]
dirs = ["config/assets/fonts"]

[toc]
enabled = true
depth = 3

[numbering]
enabled = true
depth = 4
style = "1."

[tables]
break = "auto"
directives = true
wide-columns = 7
long-cell = 80
multiline-cell = 3

[html]
stylesheets = []

[pdf]
standard = "a-2b"

[dsl.packet]
width = "available"

[dsl.packet.font-sizes]
ruler = 7

[format]
enabled = true
list-marker = "-"

[lint]
enabled = true
presets = ["ja-spacing", "links"]

[verify]
lint = false

[preview]
port = 8000

[review]
dir = ".puzzle/_review"

[tools]
drawio = ["drawio"]
```

## Environment variables

| Variable | Effect |
| --- | --- |
| `PUZZLE_PROFILE` | An overlay file applied to every target of the run, before any other overlay. See [Overlays](#overlays) |
| `PUZZLE_DRAWIO` | The draw.io executable of this machine: a path, or a command on `PATH`. It takes no arguments and replaces `[tools] drawio`. It can also be set in `.env` |
| `SOURCE_DATE_EPOCH` | Unix time used as the PDF creation date. With it set, the same sources, fonts and Puzzle version give the same PDF byte for byte |
| `NO_COLOR` | Switches off coloured output. `--color always` overrides it |

### `.env`

`PUZZLE_DRAWIO` can be written in a file named `.env` in the workspace, next to `build-targets.toml`. A variable set in the environment wins over the file. Puzzle reads no other variable from it.

```sh
PUZZLE_DRAWIO=C:\Program Files\draw.io\draw.io.exe
```

The value is the rest of the line, taken literally: spaces and backslashes need no quotes or escapes, and quotes around the whole value are removed. Keep the file out of version control; `puzzle init` lists it in `.gitignore`.

## JSON Schema

`puzzle schema profile` and `puzzle schema targets` print the JSON Schema of the two files, with every key, type, default and limit. Editors that understand JSON Schema for TOML can use it for completion and checking. For example, with the [Even Better TOML](https://marketplace.visualstudio.com/items?itemName=tamasfe.even-better-toml) extension or [Taplo](https://taplo.tamasfe.dev/):

```sh
puzzle schema profile > config/puzzle-profile.schema.json
puzzle schema targets > puzzle-targets.schema.json
```

Then add a directive as the first line of each TOML file:

```toml
#:schema ./puzzle-profile.schema.json
version = "2"
```

In `build-targets.toml` write `#:schema ./puzzle-targets.schema.json`. Puzzle treats the line as a comment.
