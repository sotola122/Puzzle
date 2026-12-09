# Writing documents

A document is one Markdown file, `<root>/src/index.md`, plus the files it includes. This page lists what Puzzle reads from it. The diagram fences (`mermaid`, `packet`, `apidoc` and the others) are on their own page: [Diagrams](diagrams.md).

The dialect is GitHub Flavored Markdown (tables, footnotes, strikethrough) with a YAML front matter, a few extensions described below, and no other syntax. Cross references, math and ruby are not interpreted, so `@` and `$` in the text stay as they are.

## Front matter

The file starts with a YAML block. Every key is optional.

```yaml
---
doc-id: EX-GUIDE-0001
version: "1.0"
date: 2026-12-07
author: Example Team
confidential: Internal
watermark: Draft
stamps:
  - Approved
  - Reviewed
  - Author
cover-theme: facet
color-theme: teal
features:
  - Up to 8 nodes per gateway
  - Updates over the air
cover-seed: 3
revisions:
  - version: "1.0"
    date: 2026-12-07
    note: First version
    author: Example Writer
---
```

| Key | Type | Meaning |
| --- | --- | --- |
| `doc-id` | text | Document number, shown on the cover and in the footer |
| `version` | text | Version, shown exactly as written |
| `date` | text | Creation date, shown exactly as written |
| `author` | text | Author on the cover. Overrides `[document] author` |
| `confidential` | text | Confidentiality mark at the top of each page. Overrides `[document] confidential`; an empty string removes it |
| `watermark` | text | Diagonal text behind every page. Overrides `[document] watermark`; an empty string removes it |
| `stamps` | list of text | Headings of the stamp boxes or the document control table on the title page. Overrides `[document] stamps` |
| `cover-theme` | text | Cover theme: a pattern of `@puzzle/blueprint`, or the title page of another design. Overrides `[cover] theme` |
| `cover-seed` | integer | Seed of the cover pattern. Overrides `[cover] seed` |
| `color-theme` | text | Colour theme (`blue`, `navy`, `teal`, `green`, `orange`, `charcoal`, `burgundy`, `mono`). Overrides `[theme] colors` and the design's default |
| `features` | list of text | Short feature statements, one per entry. `@puzzle/datasheet` shows them in two columns on the first page, only when the list is not empty; every other design ignores them |
| `revisions` | list | Revision history. Each entry needs `version`, `date` and `note`, all text, and may have an `author` (who made the revision), shown in a 担当 column |

Scalars are read as written, not by YAML type: `version: 1.0` shows `1.0` and `date: 2026-12-07` shows `2026-12-07`. A value of the wrong type is an `E_DOC_FRONT_MATTER` error. Keys that Puzzle does not know are ignored.

A value in the front matter wins over the same setting in an overlay, the profile and the theme. Short stamp names fit best: the boxes are narrow.

## Title and headings

The first H1 is the document title; it goes on the cover. Without an H1 the build fails with `E_DOC_TITLE_MISSING`. A second H1 becomes a chapter and produces the warning `W_DOC_EXTRA_H1`.

H2 is a chapter, H3 a section, and so on down to H6. Puzzle numbers H2 to H6 over the whole assembled document (`1`, `1.1`, `1.1.1`), down to the depth set by `[numbering] depth` (4 by default). Numbers typed in the source (`## 1. Overview`, `### 1.2. Details`) are removed first and replaced, so they never double. `puzzle format --section-numbers` can write or remove those numbers in the source files; see [Commands](commands.md#puzzle-format).

A table of contents is added after the cover, with a revision history when `revisions` is set. `[toc] depth` sets how many levels it shows. There is no table of contents when the document already has an H2 titled `目次`, or when it has no headings that belong in it.

```markdown
# Sensor Gateway Guide

## Overview

Text with a footnote.[^note]

### Scope

More text.

[^note]: Footnotes are collected at the foot of the page.
```

## Includes

A line that holds only `[include](path)` is replaced by the content of that file. Split a long document into one file per chapter:

```markdown
# Sensor Gateway Guide

[include](chapters/tables.md)

[include](chapters/figures.md)
```

- The path is relative to the file that contains the line, and includes can be nested.
- `include` can be written in any letter case. Spaces around the line are fine. The path cannot contain spaces. A title after the path, as in `[include](chapters/intro.md "Intro")`, is ignored, and `<chapters/intro.md>` works too.
- Lines inside a code fence are not expanded.
- A missing file is `E_DOC_INCLUDE_NOT_FOUND`; a file that includes itself, directly or not, is `E_DOC_INCLUDE_CYCLE`. Both messages give the file and line.

## Images and figures

A line that holds only an image is a figure. It is centred, numbered per chapter as `図 1-1`, `図 1-2` and so on, and captioned with the image's alternative text:

```markdown
![Client and server](../../assets/images/layout.svg)
```

An empty alternative text, or one that is only `図` or `図1`, gives a number without a caption. Diagrams drawn from fences get a number the same way; their caption is the `title:` line of the diagram, when it has one. An image in the middle of a paragraph stays an inline image and gets no number.

Image paths are relative to the file that contains them, like include paths: from `src/chapters/figures.md`, the directory `assets/` next to `src/` is `../../assets/`. A file that does not exist, or that lies outside the workspace, is `E_DOC_IMAGE_NOT_FOUND`. SVG, PNG and JPEG work in PDF and HTML.

Tables get neither a number nor a caption.

## Alerts

A block quote that starts with `[!NOTE]`, `[!TIP]`, `[!IMPORTANT]`, `[!WARNING]` or `[!CAUTION]` becomes a coloured box. The tag is not case sensitive. Text after the tag on the same line replaces the default title.

```markdown
> [!NOTE]
> A note.

> [!WARNING] Check the voltage
> The caption comes from the first line.
```

## Tables

Tables are GFM tables; the alignment colons in the delimiter row apply.

```markdown
| Field | Size | Note |
| :--- | ---: | :---: |
| `opcode` | 1 | Message type |
| `length` | 2 | Payload length |
```

In the PDF, a header row repeats when a table continues on the next page. A table with `[tables] wide-columns` columns or more (7 by default) is set in a smaller type size automatically. In HTML, tables with that many columns, tables with a cell of `long-cell` characters or more, and tables with `multiline-cell` cells that contain line breaks get CSS classes that the stylesheet can use.

To control one table, put an HTML comment right before it. Several directive comments may stack above the same table, and blank lines may come between them and before the table:

```markdown
<!-- pdf-table: compact -->
<!-- pdf-table: keep-together -->

| Code | Meaning |
| --- | --- |
| 0 | OK |
| 1 | Retry |
```

| Directive | Effect |
| --- | --- |
| `compact` | Smaller type and tighter cells |
| `allow-break` | The table may split across pages |
| `keep-together` | The table stays on one page |
| `landscape` | The table goes on a landscape page |

Separate several directives with commas or stack them on several lines; a name that is not in the table is the error `E_DOC_PARSE`. Every name that is written applies. When both `allow-break` and `keep-together` are named, the table stays on one page. Any other block, text or non-directive HTML comment ends a stack, and the directives before it do not apply to the table that follows. `[tables] break = "keep"` makes `keep-together` the default for every table, which `allow-break` overrides; `[tables] directives = false` ignores the comments. Other HTML comments are dropped without a warning.

## Page breaks

A line with only `---`, with blank lines before and after, starts a new page.

## Code

Fenced code blocks are coloured by language, with the same colours in PDF and HTML. The colours are the syntax roles of the colour theme ([Themes](themes.md#colour-themes)), so changing `[theme] colors` recolours the code. Inline code uses the monospace font. A fence whose language is one of the diagram languages is drawn as a diagram instead; see [Diagrams](diagrams.md).

````markdown
```python
def checksum(data: bytes) -> int:
    return sum(data) & 0xFFFF
```
````

Image paths inside a code fence are shown as written and are not resolved.

## Inline HTML

These tags work inside a paragraph:

| Tag | Result |
| --- | --- |
| `<br>` | Line break |
| `<sub>`, `<sup>` | Subscript, superscript |
| `<b>`, `<strong>` | Bold |
| `<i>`, `<em>` | Italic |
| `<u>` | Underline |
| `<s>` | Strikethrough |
| `<mark>` | Highlight |
| `<span style="...">` | Only `color` and `text-decoration` (`underline`, `overline`, `line-through`) are read |

```markdown
H<sub>2</sub>O, x<sup>2</sup>, <mark>marked</mark>, <u>underlined</u>,
<s>struck</s> and <span style="color: #c8102e">red text</span>.
```

Any other inline tag, such as `<kbd>`, is printed as text and gives the warning `W_DOC_HTML_TAG_LITERAL`.

At block level, only `<table>` (with `<tr>`, `<th>`, `<td>`, and `rowspan` and `colspan`) and `<img>` are accepted. Use `<table>` when a cell must span rows or columns, which Markdown tables cannot do:

```html
<table>
  <tr><th rowspan="2">Name</th><th colspan="2">Range</th></tr>
  <tr><th>Min</th><th>Max</th></tr>
  <tr><td>port</td><td>1</td><td>65535</td></tr>
</table>
```

Any other HTML block, such as `<div>` or `<details>`, is the error `E_DOC_HTML_UNSUPPORTED`. A fence tagged `html` is treated the same way as HTML written directly in the file. HTML comments produce nothing.

## Footnotes

`[^name]` in the text and `[^name]: text` on its own line. In the PDF, footnotes appear at the foot of the page; in HTML, at the end of the document.

## Checking a document

`puzzle lint` checks Japanese prose ([Linting](lint.md)) and `puzzle format` formats the Markdown ([Commands](commands.md#puzzle-format)). Both read the files in `<root>/src/`.
