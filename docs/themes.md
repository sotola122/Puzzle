# Themes

A theme sets how a document looks: page layout, colours, fonts, the cover, and the style of headings, tables, alerts and code. Puzzle includes one theme, `@puzzle/blueprint`. The profile selects it with `[theme] id`, which is also the default.

```text
$ puzzle theme list
@puzzle/blueprint  Blueprint  (cover themes: geometric, facet, mosaic, hexagon, isometric, wireframe, bauhaus; default: mosaic)
```

`puzzle theme show blueprint` prints the colours, fonts and page area of a theme:

```text
id: @puzzle/blueprint
name: Blueprint
cover themes: geometric, facet, mosaic, hexagon, isometric, wireframe, bauhaus
default cover: mosaic
body area: 160 x 239 mm
colors: ink #16181d, mute #5f6570, faint #a4a9b1, accent #2b5797, accent2 #3aa0c8, confidential #c8102e
fonts: body Inter, Noto Sans CJK JP; heading Inter, Noto Sans CJK JP; mono Intel One Mono, Noto Sans Mono CJK JP
```

## What the theme draws

On A4 paper, with a text area of 160 x 239 mm:

- A cover page with the title, the document number, date and author, a company line, a version, the confidentiality mark, the logo and a pattern in two corners. When `stamps` are set, a row of stamp boxes is drawn.
- A table of contents and, when `revisions` is set, a revision history.
- Running headers and footers, a diagonal watermark when set, and page numbers.
- Numbered headings, numbered figures with captions, alerts, tables, footnotes and coloured code.

The HTML output has no cover pattern, stamp boxes or watermark. It starts with the confidentiality mark, the title, the document number, version, date, author and company, and the table of contents. CSS and images are embedded in the file, so the HTML is a single file.

## Cover themes

The cover pattern is chosen with `[cover] theme`, or per document with `cover-theme` in the front matter:

| Name | Pattern |
| --- | --- |
| `geometric` | A hatched triangle, a shard of overlapping translucent facets and a small solid triangle |
| `facet` | A mesh of triangles with a jagged edge and a few loose triangles |
| `mosaic` | A lattice of triangles, dense at the corner and thinning out towards the diagonal (the default) |
| `hexagon` | Hexagons on a lattice, some filled, some outlined |
| `isometric` | Translucent cubes in isometric projection |
| `wireframe` | A network of nodes linked to their nearest neighbours, with pale triangles and rings |
| `bauhaus` | A staircase of square tiles holding quarter circles, half discs and triangles |

`[cover] seed` (or `cover-seed`) changes the random arrangement of a pattern, and `[cover] ratio` sets the relative size of the two corner patterns. A name that the theme does not have is `E_COVER_UNKNOWN`.

## Switching themes

`puzzle theme use` edits `config/build-profile.toml` and keeps its comments:

```sh
puzzle theme use --cover hexagon          # cover pattern only
puzzle theme use blueprint --cover bauhaus  # theme and cover pattern
```

```text
theme: @puzzle/blueprint
cover theme: bauhaus
```

Run without arguments in a terminal, it asks for both. If the new theme does not have the current cover pattern, nothing is written and the command fails with `E_COVER_UNKNOWN`. See [Commands](commands.md#puzzle-theme).

## Adjusting a theme

Without writing a theme of your own, the profile can change:

| Setting | Effect |
| --- | --- |
| `[theme] accent`, `accent2` | The two accent colours of headings, rules and diagrams |
| `[document] confidential-color` | Colour of the confidentiality mark |
| `[fonts] body`, `heading`, `mono` | Font families, in order of preference |
| `[fonts] dirs` | Directories with extra font files |
| `[document] logo` | The logo on the cover and in the page footer |
| `[html] stylesheets` | CSS files appended to the theme's CSS in the HTML output |

```toml
[theme]
id = "@puzzle/blueprint"
accent = "#1b6b4a"
accent2 = "#6bbf8a"

[html]
stylesheets = ["config/assets/site.css"]
```

`[html] stylesheets` affects the HTML output only. A PDF is laid out by the theme, and a CSS file cannot change it. Diagrams take their colours from the theme's colours.

## Fonts

The bundled theme includes Inter and Intel One Mono. It lists two Japanese families as fallbacks, Noto Sans CJK JP and Noto Sans Mono CJK JP, which are not bundled: install them on the system, or put the font files in a directory listed in `[fonts] dirs` (by default `config/assets/fonts`). Puzzle looks in the theme, then in `dirs`, then in the system fonts. If a family listed in `[fonts]` or in the theme is missing, the build fails with `E_FONT_MISSING`, naming the family and the places searched. It does not substitute another font. The same fonts are used to draw the text in diagrams.

Mixed Japanese and English text works as long as the fallback family covers the Japanese characters.

## Custom themes

Only bundled themes can be selected for now: a reference such as `@local/<id>` is rejected with `E_THEME_UNKNOWN`.
