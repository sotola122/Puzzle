# Themes

A theme sets how a document looks: page layout, colours, fonts, the title page, and the style of headings, tables, alerts and code. Puzzle includes three themes. The profile selects one with `[theme] id`; the default is `@puzzle/blueprint`.

| Theme | For | Look |
| --- | --- | --- |
| `@puzzle/blueprint` | Technical documents with a designed cover | Sans-serif, blue accent, a cover with one of seven geometric patterns, light tables |
| `@puzzle/formal` | Design documents (設計書) in the conservative style of Japanese engineering specifications | Serif text, black and one dark navy, no patterns, a document control table, full-grid tables; prints well in black and white |
| `@puzzle/plain` | Internal notes and READMEs | Sans-serif throughout, generous whitespace, one teal accent, a title block instead of a cover page, light tables |

Every theme takes the same Markdown and the same settings, so changing `[theme] id` alone restyles a document. Only the cover settings are tied to a theme; see [Cover themes](#cover-themes).

```text
$ puzzle theme list
@puzzle/blueprint  Blueprint  (cover themes: geometric, facet, mosaic, hexagon, isometric, wireframe, bauhaus; default: mosaic)
@puzzle/formal  Formal  (cover themes: standard; default: standard)
@puzzle/plain  Plain  (cover themes: titleblock; default: titleblock)
```

`puzzle theme show formal` prints the colours, fonts and page area of a theme:

```text
id: @puzzle/formal
name: Formal
cover themes: standard
default cover: standard
body area: 160 x 239 mm
colors: ink #111111, mute #444444, faint #8a8a8a, accent #1c2b4a, accent2 #4d5561, confidential #111111
fonts: body Noto Serif CJK JP; heading Noto Sans CJK JP; mono Intel One Mono, Noto Sans Mono CJK JP
```

## What every theme draws

- A title page or title block with the title, the document number, version, date and author, the company, the confidentiality mark and, when `stamps` are set, a place for the sign-off.
- A revision history when `revisions` is set, and a table of contents.
- A watermark when one is set, and the confidentiality mark and page numbers on the pages.
- Numbered headings, numbered figures with captions, alerts, tables, footnotes and coloured code.

The HTML output has no pattern, stamp boxes or watermark. It starts with the confidentiality mark, the title, the document number, version, date, author and company, the revision history and the table of contents. CSS and images are embedded in the file, so the HTML is a single file. Each theme has its own stylesheet that follows its PDF layout.

A revision may name who made it with `author`. The revision history shows a 担当 column with it: always in `@puzzle/formal`, and in the other themes and in HTML only when some revision has an author.

## Blueprint

![A cover with a geometric pattern, and a body page with a table and a warning](images/theme-blueprint.png)

On A4 paper, with a text area of 160 x 239 mm:

- A cover page with the title, the document number, date and author, a company line, a version, the confidentiality mark, the logo and a pattern in two corners. When `stamps` are set, a row of stamp boxes is drawn.
- A table of contents and, when `revisions` is set, a revision history, on the page after the cover.
- Running headers and footers with the chapter title, the document number and the page number, and a little of the cover pattern in the corner of each page.
- Numbered headings with the number in the accent colour, light tables with rules above and below, alerts with a coloured bar, and a tinted code box.

Fonts: Inter and Intel One Mono, bundled, then Noto Sans CJK JP and Noto Sans Mono CJK JP from the system.

## Formal

![A title page with a document control table, and a body page with a ruled table and an alert box](images/theme-formal.png)

The style of a Japanese design document: restrained, with no decorative pattern. Black and a dark ink only, and one navy accent that colours links; nothing depends on colour, so a black and white printout reads the same. On A4 paper, with a text area of 160 x 239 mm:

- **Title page.** The company, department and logo at the top left and the confidentiality mark in a box at the top right. The title between two rules, then a ruled table of document number, version, date and author. At the bottom, the document control table: one column per `stamps` entry in the order given, for example `["作成", "確認", "承認"]`, with rows for the name and the date and a box for the seal. The table is left out when no `stamps` are set.
- **Revision history.** On its own page, a full-width ruled table: 版, 日付, 内容 and 担当.
- **Table of contents.** Dotted leaders and page numbers on every level.
- **Headings.** Numbered `1`, `1.1`, `1.1.1`. A thin rule runs the full width under a chapter title (a Markdown H2), and a lighter one under a section title (H3). There are no colour blocks.
- **Header and footer.** The header has the document title at the left, the document number and version at the right, and a thin rule. The footer has the confidentiality mark at the left and `page / total` at the right.
- **Tables** have a full grid and a light grey header row. **Figures** have the caption `図 1-2` below. **Code** is in a bordered box with square corners.
- **Alerts** are plain bordered boxes with the icon and the label. The kinds differ by the border, not by colour: thin solid for a note, dashed for a tip, heavy for important, heavy with a shaded title row for a warning, double with a shaded title row for a caution.

Fonts: the text is Noto Serif CJK JP, and the headings, table headers, header and footer are Noto Sans CJK JP. Code is Intel One Mono (bundled) then Noto Sans Mono CJK JP. None of the Japanese fonts is bundled; see [Fonts](#fonts). Noto Serif CJK JP covers the Latin letters of the text too.

## Plain

![A title block that opens the first page, and a body page with a light table and a note](images/theme-plain.png)

Minimal and modern, with a text area of 150 x 243 mm:

- **Title block** instead of a cover page: the confidentiality mark, the title, a short accent bar, one line with the document number, version, date and author, and one line with the company and department. When `stamps` are set, small empty boxes with their headings follow. The revision history and the table of contents come next, on the same page, and the first chapter follows them.
- **Footer** only: the title (after the confidentiality mark) at the left, `page / total` at the right. There is no header.
- Chapters flow on: they do not start a new page.
- **Tables** are light: hairlines between the rows, one rule under the header, no band. **Alerts** are a faintly tinted box with an accent bar. **Code** is a light grey box without a border.

Fonts: Inter and Intel One Mono (bundled), then Noto Sans CJK JP and Noto Sans Mono CJK JP from the system.

## Cover themes

`[cover] theme`, or `cover-theme` in the front matter, names a cover theme of the theme in `[theme] id`. Cover themes belong to a theme, and a theme may have one fixed title page instead of patterns:

| Theme | Cover themes |
| --- | --- |
| `@puzzle/blueprint` | `geometric`, `facet`, `mosaic` (the default), `hexagon`, `isometric`, `wireframe`, `bauhaus` |
| `@puzzle/formal` | `standard`: the title page described above |
| `@puzzle/plain` | `titleblock`: the title block described above |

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

Change `[theme] id`, and leave `[cover] theme` out so that the new theme uses its own title page:

```toml
[theme]
id = "@puzzle/formal"
```

A profile that pins a blueprint pattern, such as `[cover] theme = "mosaic"`, fails with `E_COVER_UNKNOWN` once the theme is `@puzzle/formal`. Remove the line, or name a cover theme of the new theme.

`puzzle theme use` edits `config/build-profile.toml` and keeps its comments:

```sh
puzzle theme use formal --cover standard   # theme and cover theme
puzzle theme use plain                     # theme only
puzzle theme use --cover hexagon           # cover pattern only, within the current theme
```

```text
theme: @puzzle/formal
cover theme: standard
```

Run without arguments in a terminal, it asks for both. If the new theme does not have the cover theme in the profile, nothing is written and the command fails with `E_COVER_UNKNOWN`. See [Commands](commands.md#puzzle-theme).

## Adjusting a theme

Without writing a theme of your own, the profile can change:

| Setting | Effect |
| --- | --- |
| `[theme] accent`, `accent2` | The two accent colours. In `@puzzle/blueprint` they colour headings, rules and diagrams; `@puzzle/formal` uses `accent` for links only; `@puzzle/plain` uses `accent` for numbers, links and alerts. Diagrams take their colours from the theme's colours |
| `[document] confidential-color` | Colour of the confidentiality mark |
| `[fonts] body`, `heading`, `mono` | Font families, in order of preference |
| `[fonts] dirs` | Directories with extra font files |
| `[document] logo` | The logo on the cover or title page and in the page footer or header |
| `[html] stylesheets` | CSS files appended to the theme's CSS in the HTML output |

```toml
[theme]
id = "@puzzle/plain"
accent = "#2457d6"

[html]
stylesheets = ["config/assets/site.css"]
```

`[html] stylesheets` affects the HTML output only. A PDF is laid out by the theme, and a CSS file cannot change it.

## Fonts

Inter and Intel One Mono are bundled and used by the themes that name them. The Japanese families are not bundled: install them on the system, or put the font files in a directory listed in `[fonts] dirs` (by default `config/assets/fonts`).

| Theme | Needed from the system |
| --- | --- |
| `@puzzle/blueprint` | Noto Sans CJK JP, Noto Sans Mono CJK JP |
| `@puzzle/formal` | Noto Serif CJK JP, Noto Sans CJK JP, Noto Sans Mono CJK JP |
| `@puzzle/plain` | Noto Sans CJK JP, Noto Sans Mono CJK JP |

On Debian and Ubuntu, the package `fonts-noto-cjk` has all three. Puzzle looks in the theme, then in `dirs`, then in the system fonts. If a family listed in `[fonts]` or in the theme is missing, the build fails with `E_FONT_MISSING`, naming the family and the places searched. It does not substitute another font. The same fonts are used to draw the text in diagrams.

Mixed Japanese and English text works as long as the Japanese family covers the Japanese characters.

## Custom themes

Only bundled themes can be selected for now: a reference such as `@local/<id>` is rejected with `E_THEME_UNKNOWN`.
