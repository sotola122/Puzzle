# Themes

A document picks two things independently:

- **The design** (`[theme] id`): the layout, typography, cover or title page, running header and footer, and the shapes of headings, tables, alerts and code. Five designs are bundled.
- **The colour theme** (`[theme] colors`): a named palette. Every design takes any of the eight bundled palettes, so any design can be blue, burgundy or greyscale for printing. The design keeps a palette of its own as its default, which is how it looks when you choose nothing.

```toml
[theme]
id = "@puzzle/formal"   # the design
colors = "burgundy"     # the colour theme; leave it out for the design's default
```

Every design takes the same Markdown and the same settings, so changing `[theme] id` alone restyles a document, and so does changing `colors` alone. Only the cover settings are tied to a design; see [Cover themes](#cover-themes).

## Designs

| Design | For | Look | Default colours |
| --- | --- | --- | --- |
| `@puzzle/blueprint` | Technical documents with a designed cover | Sans-serif, a cover with one of seven geometric patterns, light tables | `blue` |
| `@puzzle/formal` | Design documents (設計書) in the conservative style of Japanese engineering specifications | Serif text, no patterns, a document control table, full-grid tables | `navy` |
| `@puzzle/datasheet` | Product and interface datasheets | A coloured bar with the product name and part number on every page, no cover, a two-column feature list, dense tables | `green` |
| `@puzzle/report` | Reports and proposals | A full-bleed dark title page, large chapter numbers, section numbers beside a thin rule | `charcoal` |
| `@puzzle/classic` | Formal documents in the traditional framed style | A frame on every page, a title block like a drawing's, 第N章 chapters, Mincho text | `mono` |

```text
$ puzzle theme list
designs:
  @puzzle/blueprint  Blueprint  (cover themes: geometric, facet, mosaic, hexagon, isometric, wireframe, bauhaus; default: mosaic; default colour theme: blue)
  @puzzle/formal  Formal  (cover themes: standard; default: standard; default colour theme: navy)
  @puzzle/datasheet  Datasheet  (cover themes: headerbar; default: headerbar; default colour theme: green)
  @puzzle/report  Report  (cover themes: dark; default: dark; default colour theme: charcoal)
  @puzzle/classic  Classic  (cover themes: frame; default: frame; default colour theme: mono)
colour themes:
  blue  Blue  (ink #16181d, accent #2b5797, accent2 #3aa0c8)
  ...
```

`puzzle theme show formal` prints a design's cover themes, page area, fonts and the roles of its default colour theme, and `puzzle theme show burgundy` prints the roles of a colour theme.

## What every design draws

- A title page or title block with the title, the document number, version, date and author, the company, the confidentiality mark and, when `stamps` are set, a place for the sign-off.
- A revision history when `revisions` is set, and a table of contents.
- A watermark when one is set, and the confidentiality mark and page numbers on the pages.
- Numbered headings, numbered figures with captions, alerts, tables, footnotes and coloured code.

The HTML output has no pattern, stamp boxes or watermark. It starts with the confidentiality mark, the title, the document number, version, date, author and company, the revision history and the table of contents. CSS and images are embedded in the file, so the HTML is a single file. Each design has its own stylesheet that follows its PDF layout.

A revision may name who made it with `author`. The revision history shows a 担当 column with it: always in `@puzzle/formal`, and in the other designs and in HTML only when some revision has an author.

A document may list `features` (short statements) in its front matter. Only `@puzzle/datasheet` shows them, in a two-column list on the first page; the other designs ignore them, and the datasheet shows no list when there are none.

## Each design

### Blueprint

![A cover with a geometric pattern, and a body page with a table and a warning](images/theme-blueprint.png)

The colours are those of the colour theme: `blue` by default. On A4 paper, with a text area of 160 x 239 mm:

- A cover page with the title, the document number, date and author, a company line, a version, the confidentiality mark, the logo and a pattern in two corners. When `stamps` are set, a row of stamp boxes is drawn.
- A table of contents and, when `revisions` is set, a revision history, on the page after the cover.
- Running headers and footers with the chapter title, the document number and the page number, and a little of the cover pattern in the corner of each page.
- Numbered headings with the number in the accent colour, light tables with rules above and below, alerts with a coloured bar, and a tinted code box.

Fonts: Inter and Intel One Mono, bundled, then Noto Sans CJK JP and Noto Sans Mono CJK JP from the system.

### Formal

![A title page with a document control table, and a body page with a ruled table and an alert box](images/theme-formal.png)

The style of a Japanese design document: restrained, with no decorative pattern. Black text, and one accent that colours links only (the default colour theme `navy` makes it a dark navy); nothing depends on colour, so a black and white printout reads the same, and the `mono` colour theme makes the whole document grey. On A4 paper, with a text area of 160 x 239 mm:

- **Title page.** The company, department and logo at the top left and the confidentiality mark in a box at the top right. The title between two rules, then a ruled table of document number, version, date and author. At the bottom, the document control table: one column per `stamps` entry in the order given, for example `["作成", "確認", "承認"]`, with rows for the name and the date and a box for the seal. The table is left out when no `stamps` are set.
- **Revision history.** On its own page, a full-width ruled table: 版, 日付, 内容 and 担当.
- **Table of contents.** Dotted leaders and page numbers on every level.
- **Headings.** Numbered `1`, `1.1`, `1.1.1`. A thin rule runs the full width under a chapter title (a Markdown H2), and a lighter one under a section title (H3). There are no colour blocks.
- **Header and footer.** The header has the document title at the left, the document number and version at the right, and a thin rule. The footer has the confidentiality mark at the left and `page / total` at the right.
- **Tables** have a full grid and a light grey header row. **Figures** have the caption `図 1-2` below. **Code** is in a bordered box with square corners.
- **Alerts** are plain bordered boxes with the icon and the label. The kinds differ by the border, not by colour: thin solid for a note, dashed for a tip, heavy for important, heavy with a shaded title row for a warning, double with a shaded title row for a caution.

Fonts: the text is Noto Serif CJK JP, and the headings, table headers, header and footer are Noto Sans CJK JP. Code is Intel One Mono (bundled) then Noto Sans Mono CJK JP. None of the Japanese fonts is bundled; see [Fonts](#fonts). Noto Serif CJK JP covers the Latin letters of the text too.

### Datasheet

![A first page with a feature list and a body page with a table, a code block and an alert, in the datasheet design](images/theme-datasheet.png)

The style of a semiconductor datasheet, compact and dense. A4, text area 174 x 243 mm, 9.5 pt text.

- **No cover.** Every page has a bar across the top in the accent colour, with the document title at the left and the document number and version at the right. The first page opens with the title, a line of the document number, version, date, author and company, the **FEATURES** list in two columns (only when the document has `features`), the revision history and a compact table of contents.
- **Headings** are numbered; a chapter is a tinted band with an accent bar, a section has an accent rule under it.
- **Tables** are 8 pt with a header row in the accent colour, hairlines and a faint stripe on every other row.
- **Alerts** are a box in the colour of their kind with the label in a solid tab across the top. **Code** has an accent bar at the left.
- The footer has the confidentiality mark, the company and `page / total`.

Fonts: Inter and Intel One Mono (bundled), then Noto Sans CJK JP and Noto Sans Mono CJK JP from the system.

### Report

![A dark title page and a chapter page with a table in the report design](images/theme-report.png)

A modern corporate report. A4, text area 152 x 239 mm.

- **Title page:** the whole page is the dark ink colour: the company at the top left, the confidentiality mark at the top right, a short accent bar over the title in white, the document number and version, and at the bottom the date, author and department and the `stamps` as empty outlined boxes.
- The revision history and the table of contents follow on their own page. **A chapter starts a new page** with its number in 64 pt in the accent colour over a short rule and the title. A section's number hangs in the left margin beside a thin accent rule.
- **Tables** have a header row in the dark ink with white text and hairlines between rows. **Alerts** are a faint tint of the accent with an accent bar; the icon tells the kinds apart. **Code** is a light box with rounded corners.
- A small header with the title and the confidentiality mark, and a footer with the document number and version and the page number.

Fonts: Inter and Intel One Mono (bundled), then Noto Sans CJK JP and Noto Sans Mono CJK JP from the system.

### Classic

![A framed title page with a title block, and a body page with a 第N章 heading, a figure, a code block and an alert, in the classic design](images/theme-classic.png)

A framed, traditional Japanese engineering document. Black ink with the `mono` palette. A4, text area 154 x 232 mm.

- **A frame on every page:** a heavy and a thin line round the page.
- **Title page:** the company and department, the title between two rules, the document control boxes (`stamps`, such as `["作成", "確認", "承認"]`) and, at the bottom right, a title block like a drawing's: document name, number, version, date and author.
- **Chapters read 第1章**, over the chapter title between two rules, and each starts a new page; sections are numbered `1.1` with a bar at the left. The revision history and the table of contents are headed with the same rules.
- **Tables** have a full grid and a shaded header row. **Alerts** are a box with the label in a tab at its top left (備考, 参考, 重要, 警告, 注意), like a note on a drawing. **Code** is in a bordered box.

Fonts: a single Mincho face, Noto Serif CJK JP, for the text and the headings; code is Intel One Mono (bundled), then Noto Sans Mono CJK JP.

## Colour themes

A colour theme gives a colour to every role the designs use. A design names roles, never colours, so every palette works in every design, in the PDF, in the HTML and in the diagrams, which are drawn in the document's palette.

![The eight colour themes: each row shows the roles ink, mute, faint, accent, accent2, confidential, rule, surface, code, tint, watermark and the five alert colours](images/color-themes.png)

| Colour theme | Character | Ink | Accent | Accent 2 |
| --- | --- | --- | --- | --- |
| `blue` | Cool and technical; the look of `@puzzle/blueprint` | `#16181d` | `#2b5797` | `#3aa0c8` |
| `navy` | Black text with a dark navy accent; the look of `@puzzle/formal` | `#111111` | `#1c2b4a` | `#4d5561` |
| `teal` | A blue-green accent | `#1b2528` | `#0f766e` | `#5fa8a0` |
| `green` | A deep green with an amber second colour; the look of `@puzzle/datasheet` | `#1b1f23` | `#0b6b4f` | `#e0a100` |
| `orange` | A burnt orange on a warm dark ink | `#2a2118` | `#c2410c` | `#e8941b` |
| `charcoal` | Charcoal with a warm orange accent; the look of `@puzzle/report` | `#23262b` | `#d9622b` | `#23262b` |
| `burgundy` | A dark wine red | `#241a1c` | `#7f1d2d` | `#c0766a` |
| `mono` | Greyscale: for printing in black and white; the look of `@puzzle/classic` | `#141414` | `#1f1f1f` | `#5a5a5a` |

Every colour theme keeps its text and its accent readable in greyscale (the syntax roles are checked against the code background, 4.5:1): the ink has a contrast of at least 12:1 against white, the secondary text 4.5:1, and the accent and the alert colours 3.5:1. Choose `mono` when the document is printed in black and white and you want every colour to be a grey.

The same design in two colour themes, with nothing else changed:

| `colors = "burgundy"` | `colors = "teal"` |
| --- | --- |
| ![A title page and a body page of the formal design in the burgundy colour theme](images/formal-burgundy.png) | ![A title page and a body page of the formal design in the teal colour theme](images/formal-teal.png) |

### The roles

| Role | Used for |
| --- | --- |
| `ink` | Text |
| `mute` | Secondary text |
| `faint` | The faintest text and marks: line numbers, leaders |
| `accent` | The accent: numbers, links, marks |
| `accent2` | The second colour of diagrams |
| `confidential` | The confidentiality mark |
| `rule` | Hairlines and borders |
| `surface` | A light neutral fill: table headers, shaded cells |
| `code` | The fill of code |
| `tint` | A light fill of the accent: a heading band, a box |
| `watermark` | The outline of the watermark |
| `alert-note`, `alert-tip`, `alert-important`, `alert-warning`, `alert-caution` | The kinds of alert, in the designs that colour them (`blueprint`, which draws a note in the accent, and `datasheet`) |
| `syntax-comment`, `syntax-keyword`, `syntax-string`, `syntax-number`, `syntax-function`, `syntax-type`, `syntax-variable`, `syntax-attribute`, `syntax-operator`, `syntax-invalid` | The colours of syntax highlighting in code blocks and inline code, in the PDF and in the HTML. Numbers cover numeric, character and language constants (`true`, `NULL`); variables cover parameters, other variables and tag names; operators have a colour of their own |

`puzzle theme show <colour theme>` prints the colour of every role, the syntax roles included. The palette files are in `themes/_colors/`.

Every syntax role is readable on the palette's `code` colour, at a contrast of at least 4.5:1, comments included, and the `mono` palette's syntax colours are greys. The highlight is made from the palette when the document is built, the same for Typst's code blocks and for the HTML, so a design has no highlight file of its own.

![The same C code in four design and palette pairs: blueprint with blue and with burgundy, report with orange, classic with mono.](images/syntax-colors.png)

### Choosing the colours

The colour theme is the first of these that is set:

1. `color-theme` in the document's front matter;
2. `[theme] colors` in the profile;
3. the design's default.

`[theme] accent` and `[theme] accent2` still replace the palette's accent colours, and `[document] confidential-color` its confidentiality colour. A name that is not a colour theme is `E_THEME_COLORS_UNKNOWN`, with the available names in the message.

What follows the colour theme: the design (title page, headings, tables, alerts), the code colours, and every diagram Puzzle draws (`mermaid`, `packet`, `registermap`, `memorymap`, `dipsw`, `apidoc` and WaveDrom, in the PDF and in the HTML; see [Diagrams](diagrams.md)). draw.io drawings and image files keep their own colours.

## Component styles

How headings, figure captions, alerts, quotes, lists, code blocks and tables look is a third choice, independent of the design and the colour theme. Every style works in every design and every colour theme: it is drawn from the colour roles and from the design's own sizes, spacing and fonts. A profile without the keys below looks as before, because each design names its own style for each component.

```toml
[theme.heading]
style = "side"
chapter-break = false

[theme.caption]
style = "strip"
position = "above"

[theme.quote]
style = "bar"

[theme.list]
style = "dash"

[theme.alert]
style = "card"

[theme.code]
style = "header"
line-numbers = true
language-label = true

[theme.table]
style = "zebra"
```

The keys are valid in the profile and in a per-target [overlay](configuration.md#overlays); an overlay changes only the keys it writes. An unknown name is `E_THEME_STYLE_UNKNOWN`, and its hint lists the valid names. `puzzle theme list` shows every style and `puzzle theme use --heading side --caption strip --quote bar --list dash --alert card --code dark --table band` writes them.

### Headings

A chapter is an H2 in the source (level 1 in the output), a section an H3, and so on. Every style keeps the numbers (`[numbering] depth` and `enabled`), the table of contents with its page numbers, the running header that shows the chapter, the PDF bookmarks, the anchors of the HTML headings, and a heading always stays on the page of the paragraph after it. A style changes only how a heading is drawn.

![The eight heading styles](images/styles-heading.png)

| Style | Look | Default of |
| --- | --- | --- |
| `rule` | A heavy rule under the chapter title, a hairline under a section title, accent numbers | `@puzzle/blueprint` |
| `underline` | A thin rule under the chapter title, a hairline under a section title, numbers in ink | `@puzzle/formal` |
| `panel` | The chapter title in a tinted panel with an accent bar at its left, an accent rule under a section title | `@puzzle/datasheet` |
| `number` | A large chapter number over a short rule and the title; the number of a section hangs in the margin beside a thin rule | `@puzzle/report` |
| `chapter` | 第N章 over the chapter title between two rules, a bar at the left of a section title | `@puzzle/classic` |
| `block` | The chapter title in a solid accent block with white text, accent section titles | |
| `side` | An accent bar at the left of every heading, thinner at each level | |
| `plain` | Size and weight only: no rule, no colour | |

The size of each level and the space around it are the design's. `chapter-break` says whether a chapter starts a new page, in the PDF and when the HTML is printed; it is `true` in every design but `@puzzle/datasheet`. A title that is not part of the contents (the contents and the revision history) always starts a page. In the `chapter` style the number of a chapter is 第1章 in the contents and in the bookmarks too. In the `number` style, a design whose left margin is narrower than 24 mm (`@puzzle/datasheet`) puts the number of a section before its title, with the thin rule between them, instead of in the margin.

### Figure captions

A figure is numbered `図 <chapter>-<n>` per chapter, and a figure without a title shows the number only. The style applies to images and to every kind of diagram.

![The four caption styles, and a caption above its figure](images/styles-caption.png)

| Style | Look | Default of |
| --- | --- | --- |
| `label` | The number in bold in the design's caption colour, then the title | every design |
| `plain` | The number in bold and the title, both in ink | |
| `left` | The `label` look, flush left whatever the design's alignment | |
| `strip` | The caption in a tinted strip with an accent bar at its left | |

Each design keeps its own size, alignment and colours for `label`: `@puzzle/report` sets its captions flush left in the PDF, `@puzzle/datasheet` and `@puzzle/report` set the title in the muted colour, `@puzzle/formal` and `@puzzle/classic` set the number in ink. `position = "above"` puts the caption above the figure, in the PDF and in the HTML (the default is `below`).

### Quotes

A plain `> ...` block, not an alert. A quote inside a quote is drawn again inside the first.

![The five quote styles](images/styles-quote.png)

| Style | Look | Default of |
| --- | --- | --- |
| `native` | The design's own: indented on both sides in the PDF, a muted rule at the left in the HTML | every design |
| `bar` | A rule at the left in the accent colour, muted text | |
| `indent` | Indented on both sides, muted text, no rule | |
| `mark` | A large opening quotation mark in the accent colour, muted text | |
| `box` | A faint fill with a hairline border | |

The PDF and the HTML drew a quote differently before the styles existed, so `native` is the one name for both: it keeps each as it was. The other four look the same in both outputs.

### Lists

![The five list styles](images/styles-list.png)

| Style | Look | Default of |
| --- | --- | --- |
| `native` | The design's own markers, as before: each design sets its own bullet in the PDF, and the HTML shows muted bullets and accent numbers in every design but `@puzzle/formal` | every design |
| `dot` | Muted bullets (• ◦ ▪), accent numbers (1. a. i.) | |
| `dash` | En-dash markers in the accent colour, accent numbers with a bracket (1) a) i)) | |
| `square` | Accent squares (filled, hollow, small), bold accent numbers | |
| `plain` | Ink bullets, ink numbers (1. a. i.) | |

Every style but `native` has a marker for each of three levels and repeats them below that, and numbers a nested ordered list `1.`, `a.`, `i.` (`dash`: `1)`, `a)`, `i)`). A numbered list that starts at a number other than 1 keeps the plain `10.` marker of its first line in the PDF, as it did before. A task item (`- [ ]`) is a list item like the others, with the style's marker before its box.

### Alerts

`> [!NOTE]`, `[!TIP]`, `[!IMPORTANT]`, `[!WARNING]` and `[!CAUTION]`, with the custom title after the marker. Every style keeps the icon and the label of the kind, and an alert shorter than 100 mm stays on one page while a longer one flows across pages.

![The seven alert styles](images/styles-alert.png)

| Style | Look | Default of |
| --- | --- | --- |
| `bar` | A rule at the left, an icon and a label in the colour of the kind, no box | `@puzzle/blueprint` |
| `box` | A thin border; the kinds also differ by the border (solid, dashed, heavy, double) | `@puzzle/formal` |
| `strip` | A box in the colour of the kind with a solid label strip across the top | `@puzzle/datasheet` |
| `tint` | A faint tint with a bar at the left | `@puzzle/report` |
| `tab` | A box with the label in a tab at its top left, like a drawing note | `@puzzle/classic` |
| `card` | Rounded, a hairline border, a solid label band, the body below | |
| `minimal` | An icon and a bold label run into the text, no box | |

A design decides how a kind gets its colour: `@puzzle/blueprint` and `@puzzle/datasheet` use the palette's alert colours, `@puzzle/formal` and `@puzzle/classic` draw every kind in ink, and `@puzzle/report` in the accent. The style follows that choice, so the kinds stay readable in the `mono` palette by their icon, label and, in `box`, their border.

### Code blocks

![The six code block styles](images/styles-code.png)

| Style | Look | Default of |
| --- | --- | --- |
| `box` | A light fill with a hairline border | `@puzzle/blueprint`, `@puzzle/formal`, `@puzzle/classic` |
| `bar` | A light fill with a bar in the accent colour at the left | `@puzzle/datasheet` |
| `soft` | A light fill, no border | `@puzzle/report` |
| `plain` | No fill, a rule above and below | |
| `header` | A header strip with the name of the language above the light fill | |
| `dark` | Light text on a dark ground | |

`dark` uses the palette's `ink` as the ground and the `code` fill as the text. Each syntax role is lightened towards white, only as far as needed, until it reaches 4.5:1 against the ground, so the colours still follow the palette (the `mono` palette stays grey).

`line-numbers` numbers the lines in both outputs, with every style. Without the key the PDF numbers the lines in `@puzzle/blueprint` and `@puzzle/formal`, as before, and the HTML never does. `language-label` puts the name of the language, when the block has one, on the top edge at the right; the `header` style always shows it in its strip. Inline code keeps one look per design.

### Tables

![The four table styles](images/styles-table.png)

| Style | Look | Default of |
| --- | --- | --- |
| `rule` | Rules above and below, a medium rule under the header, hairlines between rows | `@puzzle/blueprint` |
| `grid` | A full grid, a light shade behind the header row | `@puzzle/formal`, `@puzzle/classic` |
| `zebra` | A header row in the accent colour, hairlines, a stripe on every other row | `@puzzle/datasheet` |
| `band` | A header row in ink with white text, hairlines between rows | `@puzzle/report` |

The column widths, the `pdf-table` directives (`compact`, `keep-together`, `landscape`) and the way a table breaks over pages do not depend on the style. The revision history in the front of a document is drawn in the same style.

Since long alerts now follow one rule in every style, a `@puzzle/classic`, `@puzzle/datasheet` or `@puzzle/report` alert taller than 100 mm flows across pages, where it used to move to the next page whole.

## Cover themes

`[cover] theme`, or `cover-theme` in the front matter, names a cover theme of the design in `[theme] id`. Cover themes belong to a design, and a design may have one fixed title page instead of patterns:

| Theme | Cover themes |
| --- | --- |
| `@puzzle/blueprint` | `geometric`, `facet`, `mosaic` (the default), `hexagon`, `isometric`, `wireframe`, `bauhaus` |
| `@puzzle/formal` | `standard`: the title page described above |
| `@puzzle/datasheet` | `headerbar`: the first page described above |
| `@puzzle/report` | `dark`: the dark title page described above |
| `@puzzle/classic` | `frame`: the framed title page described above |

The seven patterns of `@puzzle/blueprint`:

| Name | Pattern |
| --- | --- |
| `geometric` | A hatched triangle, a shard of overlapping translucent facets and a small solid triangle |
| `facet` | A mesh of triangles with a jagged edge and a few loose triangles |
| `mosaic` | A lattice of triangles, dense at the corner and thinning out towards the diagonal |
| `hexagon` | Hexagons on a lattice, some filled, some outlined |
| `isometric` | Translucent cubes in isometric projection |
| `wireframe` | A network of nodes linked to their nearest neighbours, with pale triangles and rings |
| `bauhaus` | A staircase of square tiles holding quarter circles, half discs and triangles |

`[cover] seed` (or `cover-seed`) changes the random arrangement of a blueprint pattern, and `[cover] ratio` sets the relative size of its two corner patterns. The other themes have no pattern and ignore both. A name that the theme does not have is `E_COVER_UNKNOWN`, with the names it has in the message.

## Switching themes

Change `[theme] id` for the design and `[theme] colors` for the colour theme. Leave `[cover] theme` out so that a new design uses its own title page.

A profile that pins a blueprint pattern, such as `[cover] theme = "mosaic"`, fails with `E_COVER_UNKNOWN` once the design is another one. Remove the line, or name a cover theme of the new design.

`puzzle theme use` edits `config/build-profile.toml` and keeps its comments:

```sh
puzzle theme use formal --cover standard   # design and cover theme
puzzle theme use datasheet                 # design only
puzzle theme use --colors mono             # colour theme only
puzzle theme use report --colors orange    # design and colour theme
puzzle theme use --cover hexagon           # cover pattern only, within the current design
```

```text
theme: @puzzle/report
colour theme: orange
```

Run without arguments in a terminal, it asks for the design, the cover theme and the colour theme. If the new design does not have the cover theme in the profile, nothing is written and the command fails with `E_COVER_UNKNOWN`; an unknown colour theme fails with `E_THEME_COLORS_UNKNOWN`. See [Commands](commands.md#puzzle-theme).

## Adjusting a theme

Without writing a theme of your own, the profile can change:

| Setting | Effect |
| --- | --- |
| `[theme] colors` | The colour theme |
| `[theme] accent`, `accent2` | Replace the palette's two accent colours. The designs use the accent for numbers, links, bars and marks (`@puzzle/formal` for links only); diagrams take their colours from the same palette |
| `[document] confidential-color` | Colour of the confidentiality mark |
| `[fonts] body`, `heading`, `mono` | Font families, in order of preference |
| `[fonts] dirs` | Directories with extra font files |
| `[document] logo` | The logo on the cover or title page and in the page footer or header |
| `[html] stylesheets` | CSS files appended to the theme's CSS in the HTML output |

```toml
[theme]
id = "@puzzle/blueprint"
colors = "teal"
accent = "#2457d6"

[html]
stylesheets = ["config/assets/site.css"]
```

`[html] stylesheets` affects the HTML output only. A PDF is laid out by the design, and a CSS file cannot change it.

## Fonts

Inter and Intel One Mono are bundled and used by the themes that name them. The Japanese families are not bundled: install them on the system, or put the font files in a directory listed in `[fonts] dirs` (by default `config/assets/fonts`).

| Theme | Needed from the system |
| --- | --- |
| `@puzzle/blueprint`, `@puzzle/datasheet`, `@puzzle/report` | Noto Sans CJK JP, Noto Sans Mono CJK JP |
| `@puzzle/formal` | Noto Serif CJK JP, Noto Sans CJK JP, Noto Sans Mono CJK JP |
| `@puzzle/classic` | Noto Serif CJK JP, Noto Sans Mono CJK JP |

On Debian and Ubuntu, the package `fonts-noto-cjk` has all of them. Puzzle looks in the theme, then in `dirs`, then in the system fonts. If a family listed in `[fonts]` or in the theme is missing, the build fails with `E_FONT_MISSING`, naming the family and the places searched. It does not substitute another font. The same fonts are used to draw the text in diagrams.

Mixed Japanese and English text works as long as the Japanese family covers the Japanese characters.

## Custom themes

Only bundled themes can be selected for now: a reference such as `@local/<id>` is rejected with `E_THEME_UNKNOWN`.
