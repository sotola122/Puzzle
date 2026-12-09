// Plain theme document template: minimal and modern, for internal notes and READMEs.
// Sans-serif throughout, generous whitespace and one accent colour. Rules:
//   first page   a title block (cover-themes/titleblock.typ), then the revision history and the
//                contents; no cover page, no pattern, no logo band
//   every page   a footer only: the title (after the confidentiality mark) at the left,
//                `page / total` at the right; no header, no rules
//   headings     numbered in the accent colour; chapters flow on, they do not start a page
//   tables       light: hairlines between rows, one rule under the header, no band
//   code         a light grey box without a border; alerts are a tinted box with an accent bar
// Spacing scale: 2 / 3 / 5 / 8 / 12 mm.

#import "cover-themes/titleblock.typ": title-block
#import "text-kit.typ": code-breaks, code-run, ltrim, soft-break-points, soft-breaks

#let ink = rgb("#1f2328")
#let mute = rgb("#59636e")
#let faint = rgb("#9aa4af")
#let hair = rgb("#d8dee4")
#let teal = rgb("#0f766e")
// A neutral tint of `ink`: it stays a light grey in greyscale print.
#let code-fill = color.mix((ink, 4%), (rgb("#ffffff"), 96%))

#let alert-labels = (
  note: "Note",
  tip: "Tip",
  important: "Important",
  warning: "Warning",
  caution: "Caution",
)

// The accent of the document, for alerts, which run outside `template`.
#let accent-state = state("puzzle-plain-accent", teal)

// The icon of a kind: `icons/alert-<kind>.svg` of the theme, drawn with `fill="currentColor"`;
// the colour replaces it.
#let alert-icon(kind, color) = {
  let svg = read("../icons/alert-" + kind + ".svg").replace("currentColor", color.to-hex())
  box(height: 1.15em, baseline: 0.2em, image(bytes(svg), format: "svg", height: 1.15em))
}

// An alert shorter than this stays on one page, moving to the next page whole when it does not
// fit; a longer one flows across pages, and its title stays with the first lines of the body.
#let alert-keep-together = 100mm

#let alert(kind: "note", title: none, body) = layout(size => context {
  let accent = accent-state.get()
  let label = if title != none { title } else { alert-labels.at(kind) }
  let content = {
    set text(size: 9.5pt)
    set par(justify: false)
    block(below: 2mm, sticky: true, text(size: 9pt, weight: "bold", fill: accent, {
      alert-icon(kind, accent)
      h(1.6mm)
      label
    }))
    ltrim(body)
  }
  // The height is measured at the width the alert has: the text width less the insets.
  let height = measure(width: size.width - 3mm - 4mm, content).height + 6mm
  block(
    width: 100%,
    breakable: height > alert-keep-together,
    above: 6mm,
    below: 6mm,
    inset: (left: 4mm, right: 3mm, y: 3mm),
    fill: accent.transparentize(93%),
    stroke: (left: 2pt + accent),
    content,
  )
})

// A table with the directives of `<!-- pdf-table: ... -->`.
#let table-block(compact: false, keep: false, landscape: false, body) = {
  let inner = if compact {
    show table: set text(size: 8pt)
    show table: set table(inset: (x: 4pt, y: 3.5pt))
    body
  } else { body }
  let inner = if keep { block(breakable: false, inner) } else { inner }
  if landscape { page(flipped: true, inner) } else { inner }
}

#let template(
  // The document
  title: "", // 文書名
  doc-id: none, // 文書番号
  version: none, // shown exactly as written ("v1.0.0", "第1版", "初版"); none leaves it out
  date: none, // 作成日
  author: none, // 作成者
  company: none,
  department: none,
  copyright-year: none,
  logo: none, // path of the logo image
  // Marks on every page
  confidential: none, // text of the mark in the title block and in every footer; none leaves it out
  confidential-color: rgb("#b42318"),
  watermark: none, // text of the diagonal watermark on every page; none leaves it out
  // The title block
  cover-theme: "titleblock", // the plain theme has one title block; no pattern
  cover-ratio: (7, 3), // not used: there is no pattern
  cover-seed: 0, // not used: there is no pattern
  stamps: (), // headings of the sign-off boxes in the title block; empty leaves them out
  accent: teal,
  accent2: rgb("#64748b"),
  revisions: (), // (version, date, note, author) rows; author may be none
  toc-depth: 3, // 0 leaves the contents out
  number-depth: 4, // 0 leaves heading numbers out
  fonts: (body: ("Inter", "Noto Sans CJK JP"), heading: ("Inter", "Noto Sans CJK JP"), mono: ("Intel One Mono",)),
  body,
) = {
  let mono = fonts.mono
  accent-state.update(accent)
  set document(title: title, author: if company != none { company } else { () })
  set text(font: fonts.body, size: 10pt, lang: "ja", fill: ink)
  set par(justify: true, leading: 1.1em, spacing: 1.7em)

  // Watermark: outlined letters only, so it costs almost no ink.
  let watermark-layer = if watermark != none {
    context {
      let mark(size) = text(
        font: fonts.heading,
        weight: "bold",
        size: size,
        fill: white.transparentize(100%),
        stroke: (paint: rgb("#cfd5db"), thickness: 0.6pt, join: "round"),
        watermark,
      )
      let w = measure(mark(100pt)).width
      place(center + horizon, rotate(-45deg, mark(100pt * (195mm / w))))
    }
  }

  set page(
    paper: "a4",
    margin: (top: 28mm, bottom: 26mm, x: 30mm),
    footer-descent: 8mm,
    background: watermark-layer,
    footer: context {
      set text(size: 8pt, fill: mute)
      set par(justify: false)
      grid(
        columns: (1fr, auto),
        column-gutter: 6mm,
        align: (left + horizon, right + horizon),
        {
          if confidential != none {
            text(weight: "bold", fill: confidential-color, confidential)
            h(3mm)
          }
          title
        },
        [#counter(page).display() / #counter(page).final().first()],
      )
    },
  )

  // Headings: the number sits on the heading's own line, in the accent colour.
  set heading(numbering: if number-depth > 0 { (..n) => if n.pos().len() <= number-depth { numbering("1.1", ..n) } } else { none })
  let number = context text(fill: accent, counter(heading).display("1.1"))
  let numbered(it) = it.numbering != none and it.level <= number-depth
  show heading: set text(font: fonts.heading)
  show heading: set par(justify: false, leading: 0.5em)
  show heading.where(level: 1): it => {
    counter(figure.where(kind: image)).update(0)
    block(width: 100%, above: 16mm, below: 6mm, sticky: true, {
      set text(size: 18pt, weight: "bold")
      if numbered(it) {
        number
        h(4mm)
      }
      it.body
    })
  }
  show heading.where(level: 2): it => block(width: 100%, above: 11mm, below: 4.5mm, sticky: true, {
    set text(size: 13pt, weight: "bold")
    if numbered(it) {
      number
      h(3.5mm)
    }
    it.body
  })
  show heading.where(level: 3): it => block(width: 100%, above: 8mm, below: 3mm, sticky: true, {
    set text(size: 11pt, weight: "bold")
    if numbered(it) {
      number
      h(3mm)
    }
    it.body
  })
  show heading.where(level: 4): it => block(above: 6mm, below: 2.5mm, sticky: true, {
    set text(size: 10pt, weight: "bold")
    if numbered(it) {
      number
      h(2.5mm)
    }
    it.body
  })
  show heading.where(level: 5): it => block(above: 5mm, below: 2mm, sticky: true, {
    set text(size: 10pt, weight: "bold", fill: mute)
    if numbered(it) {
      number
      h(2.5mm)
    }
    it.body
  })

  // Table of contents: the number, the title and the page number; no leaders.
  let toc-entry(it, indent, width, weight, color, above) = link(it.element.location(), block(
    width: 100%,
    above: above,
    below: 0pt,
    {
      set par(justify: false, hanging-indent: indent + width)
      set text(size: 9.5pt, weight: weight, fill: color)
      h(indent)
      box(width: width, text(fill: if weight == "bold" { accent } else { mute }, it.prefix()))
      it.body()
      h(1fr)
      text(fill: mute, weight: "regular", it.page())
    },
  ))
  show outline.entry.where(level: 1): it => toc-entry(it, 0mm, 8mm, "bold", ink, 3mm)
  show outline.entry.where(level: 2): it => toc-entry(it, 8mm, 10mm, "regular", ink, 1.6mm)
  show outline.entry.where(level: 3): it => toc-entry(it, 18mm, 12mm, "regular", mute, 1.4mm)
  show outline.entry.where(level: 4): it => toc-entry(it, 30mm, 14mm, "regular", mute, 1.4mm)
  show outline.entry.where(level: 5): it => toc-entry(it, 44mm, 16mm, "regular", mute, 1.4mm)

  // Figures: the caption sits below, numbered per chapter. Tables carry neither a caption nor a number.
  set figure(gap: 3mm, numbering: (..n) => context [#counter(heading).get().first()-#n.pos().first()])
  show figure.where(kind: image): set figure(supplement: [図])
  show figure: set block(width: 100%, above: 8mm, below: 8mm)
  show figure.caption: it => block(width: 100%, {
    set par(justify: false)
    set align(center)
    set text(size: 8.5pt, fill: mute)
    text(weight: "bold", fill: accent, [#it.supplement #context it.counter.display(it.numbering)])
    if it.body != [] {
      h(3mm)
      ltrim(it.body)
    }
  })

  // Tables: light. Hairlines between the rows, one rule under the header, nothing else.
  set table(
    stroke: (x, y) => (bottom: if y == 0 { 0.6pt + ink } else { 0.4pt + hair }),
    inset: (x, y) => (left: if x == 0 { 2pt } else { 6pt }, right: 6pt, y: 6pt),
  )
  set table.hline(stroke: 0.6pt + ink)
  show table.cell.where(y: 0): set text(weight: "bold")
  show table: set text(size: 9pt)
  show table: set par(justify: false, leading: 0.7em)
  show table: it => block(above: 6mm, below: 6mm, {
    set block(spacing: 0pt)
    show soft-break-points: soft-breaks
    it
  })

  // Code: a light grey box without a border. Inline code is a `highlight`, not a `box`, so a long
  // identifier can still break at its break points.
  set raw(theme: "/theme/highlight.tmTheme")
  show raw: set text(font: mono)
  show raw.where(block: true): set text(size: 8.5pt)
  // Inline code is 0.89 of the text around it in body text and 0.95 in smaller text such as
  // table cells. crates/puzzle-doc/src/render/table_width.rs measures it the same way. A `raw`
  // element starts at 0.8em of the text around it (Typst's default), hence the 0.8.
  show raw.where(block: false): it => context {
    show code-run: code-breaks
    let outer = text.size / 0.8
    set text(size: outer * if outer < 10pt { 0.95 } else { 0.89 })
    highlight(fill: code-fill, radius: 1.5pt, extent: 1.2pt, top-edge: "ascender", bottom-edge: "descender", it)
  }
  show raw.where(block: true): it => block(
    width: 100%,
    breakable: true,
    above: 6mm,
    below: 6mm,
    inset: (x: 4mm, y: 3.2mm),
    fill: code-fill,
    radius: 2mm,
    it,
  )

  // Lists, links, footnotes
  set list(marker: text(fill: faint)[•], indent: 2mm, body-indent: 3mm)
  set enum(numbering: n => text(fill: accent)[#n.], indent: 2mm, body-indent: 3mm)
  show link: it => if type(it.dest) == str { text(fill: accent, it) } else { it }
  set footnote.entry(separator: line(length: 24mm, stroke: 0.4pt + hair), clearance: 3mm, gap: 2mm)
  show footnote.entry: set text(size: 8.5pt, fill: mute)

  // Title block, revision history, contents
  title-block((
    title: title,
    doc-id: doc-id,
    version: version,
    date: date,
    author: author,
    company: company,
    department: department,
    logo: logo,
    confidential: confidential,
    confidential-color: confidential-color,
    stamps: stamps,
    accent: accent,
    fonts: fonts,
  ))

  if revisions.len() > 0 {
    let with-author = revisions.any(r => r.at(3) != none)
    block(width: 100%, above: 12mm, below: 0pt, breakable: false, {
      block(below: 3mm, text(size: 11pt, weight: "bold", font: fonts.heading)[改訂履歴])
      table(
        columns: if with-author { (20mm, 28mm, 1fr, 28mm) } else { (20mm, 28mm, 1fr) },
        table.header([版], [日付], [内容], ..if with-author { ([担当],) }),
        ..revisions.map(r => (r.at(0), r.at(1), r.at(2), ..if with-author { (if r.at(3) != none { r.at(3) } else { [] },) })).flatten(),
      )
    })
  }
  if toc-depth > 0 {
    block(width: 100%, above: 12mm, below: 2mm, text(size: 11pt, weight: "bold", font: fonts.heading)[目次])
    outline(title: none, depth: toc-depth)
  }

  body
}
