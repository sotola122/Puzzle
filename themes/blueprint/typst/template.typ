// Blueprint theme document template.
// Rules for content pages: the confidential mark at the top left, the
// logo and the watermark on every page; a little of the cover's pattern in the
// bottom left corner, but no tone behind the text (printing ink); the text
// block is centred; legibility first.
// The cover is cover.typ with one of the themes in cover-themes/.
// Spacing scale: 2 / 4 / 6 / 8 / 12 mm.

#import "cover.typ": cover, corner-pattern, mark, mark-band
#import "text-kit.typ": code-breaks, code-run, ltrim, soft-break-points, soft-breaks

// The colours of the document, set by `template` for `alert`, which runs in the body: a dictionary
// of every colour role (ink, mute, faint, accent, accent2, confidential, rule, surface, code, tint,
// watermark, alert-note ... alert-caution). The design names roles only; a colour theme gives them
// their colours.
#let palette = state("puzzle-blueprint-colors", none)

// The colour of an alert kind. A note follows the accent of the document.
#let alert-color(c, kind) = if kind == "note" { c.accent } else { c.at("alert-" + kind) }
#let alert-labels = (note: "Note", tip: "Tip", important: "Important", warning: "Warning", caution: "Caution")

// The icon of a kind: `icons/alert-<kind>.svg` of the theme, drawn with `fill="currentColor"`;
// the colour of the kind replaces it.
#let alert-icon(kind, color) = {
  let svg = read("../icons/alert-" + kind + ".svg").replace("currentColor", color.to-hex())
  box(height: 1.15em, baseline: 0.2em, image(bytes(svg), format: "svg", height: 1.15em))
}

// An alert shorter than this stays on one page, moving to the next page whole when it does not fit;
// a longer one flows across pages, and its title stays with the first lines of the body.
#let alert-keep-together = 100mm

#let alert(kind: "note", title: none, body) = {
  let heading-text = if title != none { title } else { alert-labels.at(kind) }
  // The height is measured at the width the alert has: the text width less the left inset.
  layout(size => context {
    let color = alert-color(palette.get(), kind)
    let content = {
      block(below: 2mm, sticky: true, {
        text(size: 9pt, weight: "bold", fill: color, {
          alert-icon(kind, color)
          h(1.5mm)
          heading-text
        })
      })
      ltrim(body)
    }
    let height = measure(width: size.width - 4mm, content).height + 2mm
    block(
      width: 100%,
      breakable: height > alert-keep-together,
      above: 6mm,
      below: 6mm,
      inset: (left: 4mm, y: 1mm),
      stroke: (left: 1.5pt + color),
      content,
    )
  })
}

// A table with the directives of `<!-- pdf-table: ... -->`.
#let table-block(compact: false, keep: false, landscape: false, body) = {
  let inner = if compact {
    show table: set text(size: 8pt)
    show table: set table(inset: (x, y) => (left: if x == 0 { 2pt } else { 4pt }, right: 4pt, y: 3.5pt))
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
  confidential: none, // text of the mark at the top left of every page; none leaves it out
  confidential-color: none,
  watermark: none, // text of the diagonal watermark on every page; none leaves it out
  // The cover
  cover-theme: "mosaic", // a file name in cover-themes/
  cover-ratio: (7, 3), // size of the top right pattern to the bottom left one
  cover-seed: 0, // another number gives another arrangement of the same pattern
  stamps: (), // headings of the stamp boxes, e.g. ("承認", "監査", "作成"); empty leaves them out
  accent: none,
  accent2: none,
  revisions: (),
  features: (), // feature statements: only the datasheet theme shows them
  toc-depth: 3, // 0 leaves the contents out
  number-depth: 4, // 0 leaves heading numbers out
  fonts: (body: ("Inter",), heading: ("Inter",), mono: ("Intel One Mono",)),
  colors: none, // every colour role; see `palette`
  body,
) = {
  let sans = fonts.body
  let mono = fonts.mono
  palette.update(colors)
  let ink = colors.ink
  let mute = colors.mute
  let faint = colors.faint
  let hair = colors.rule
  let code-fill = colors.code
  let blue = accent
  set document(title: title, author: if company != none { company } else { () })
  set text(font: fonts.body, size: 10.5pt, lang: "ja", fill: ink)
  set par(justify: true, leading: 0.95em, spacing: 1.3em)

  // The numbered chapter that owns page `p`, as (number, title).
  let chapter-of(p) = {
    let hs = query(heading.where(level: 1)).filter(h => h.numbering != none and h.location().page() <= p)
    if hs.len() == 0 { none } else {
      let h = hs.last()
      (counter(heading).at(h.location()).first(), h.body)
    }
  }
  let starts-chapter(p) = query(heading.where(level: 1)).any(h => h.location().page() == p)

  // Watermark: outlined letters only, so it costs almost no ink.
  let watermark-layer = if watermark != none {
    context {
      let mark(size) = text(
        font: sans,
        weight: "bold",
        size: size,
        fill: white.transparentize(100%),
        stroke: (paint: colors.watermark, thickness: 0.6pt, join: "round"),
        watermark,
      )
      let w = measure(mark(100pt)).width
      place(center + horizon, rotate(-45deg, mark(100pt * (195mm / w))))
    }
  }

  // A little of the cover on the content pages: the cover's bottom left pattern
  // (54 x 75 mm at the default ratio) again, in the same corner, at a third of
  // its size. That keeps it inside the left margin, so no text has tone behind
  // it, and away from the logo at the top right.
  let style = (theme: cover-theme, seed: cover-seed, accent: accent, accent2: accent2)
  let page-pattern = corner-pattern(style, "bl", 54 / 3, 75 / 3, scale: 1 / 3)

  set page(
    paper: "a4",
    margin: (top: 32mm, bottom: 26mm, x: 25mm),
    header-ascent: 5mm,
    footer-descent: 6mm,
    background: context {
      if page.width < page.height { page-pattern }
      watermark-layer
    },
    header: context {
      let p = here().page()
      let ch = chapter-of(p)
      set text(size: 8pt, fill: mute)
      set par(justify: false)
      let label = [#if confidential != none { mark(confidential, confidential-color, fonts.body) }]
      let chapter = [#if not starts-chapter(p) and ch != none [#ch.at(0)#h(0.7em)#ch.at(1)]]
      // The chapter title is centred on the page while the mark leaves room for
      // that; a longer mark keeps its one line and the title moves aside.
      layout(size => stack(
        dir: ttb,
        grid(
          columns: if measure(label).width <= (size.width - measure(chapter).width) / 2 - 4mm { (1fr, auto, 1fr) } else { (auto, 1fr, auto) },
          rows: mark-band.height,
          align: (left + horizon, center + horizon, right + horizon),
          label,
          chapter,
          if logo != none { image(logo, height: 11mm) },
        ),
        3.5mm,
        line(length: 100%, stroke: 0.4pt + hair),
      ))
    },
    footer: context {
      set text(size: 8pt, fill: mute)
      set par(justify: false)
      stack(
        dir: ttb,
        line(length: 100%, stroke: 0.4pt + hair),
        4mm,
        grid(
          columns: (1fr, auto, 1fr),
          align: (left + horizon, center + horizon, right + horizon),
          (if doc-id != none { text(font: mono, doc-id) }, version).filter(x => x != none).join(h(3mm)),
          if company != none { ([©], copyright-year, company).filter(x => x != none).map(x => [#x]).join(h(0.3em)) },
          [#text(size: 10.5pt, weight: "medium", fill: ink, counter(page).display()) / #counter(page).final().first()],
        ),
      )
    },
  )

  // Headings: the number sits on the heading's own line, never in the margin.
  set heading(numbering: if number-depth > 0 { (..n) => if n.pos().len() <= number-depth { numbering("1.1", ..n) } } else { none })
  let number = context text(fill: accent, counter(heading).display("1.1"))
  let numbered(it) = it.numbering != none and it.level <= number-depth
  show heading: set text(font: fonts.heading)
  show heading: set par(justify: false, leading: 0.5em)
  show heading.where(level: 1): it => {
    pagebreak(weak: true)
    counter(figure.where(kind: image)).update(0)
    block(width: 100%, above: 0pt, below: 8mm, sticky: true, stroke: (bottom: 1.2pt + ink), inset: (bottom: 4mm), {
      set text(size: 22pt, weight: "bold")
      if numbered(it) {
        number
        h(5mm)
      }
      it.body
    })
  }
  show heading.where(level: 2): it => block(
    width: 100%,
    above: 10mm,
    below: 4mm,
    sticky: true,
    stroke: (bottom: 0.4pt + hair),
    inset: (bottom: 2.5mm),
    {
      set text(size: 14pt, weight: "bold")
      if numbered(it) {
        number
        h(4mm)
      }
      it.body
    },
  )
  show heading.where(level: 3): it => block(width: 100%, above: 8mm, below: 3mm, sticky: true, {
    set text(size: 11.5pt, weight: "bold")
    if numbered(it) {
      number
      h(3mm)
    }
    it.body
  })
  show heading.where(level: 4): it => block(above: 6mm, below: 3mm, sticky: true, {
    set text(size: 10.5pt, weight: "bold")
    if numbered(it) {
      number
      h(2.5mm)
    }
    it.body
  })
  show heading.where(level: 5): it => block(above: 5mm, below: 2mm, sticky: true, {
    set text(size: 10pt, weight: "bold")
    if numbered(it) {
      number
      h(2.5mm)
    }
    it.body
  })

  // Table of contents
  show outline.entry.where(level: 1): it => link(it.element.location(), block(
    width: 100%,
    above: 6mm,
    below: 0pt,
    sticky: true,
    stroke: (bottom: 0.5pt + ink),
    inset: (bottom: 2mm),
    grid(
      columns: (10mm, 1fr, auto),
      align: (left + bottom, left + bottom, right + bottom),
      text(size: 11.5pt, weight: "bold", fill: accent, it.prefix()),
      text(size: 11.5pt, weight: "bold", it.body()),
      text(size: 10.5pt, weight: "bold", it.page()),
    ),
  ))
  let sub-entry(it, indent, width, size, color) = link(it.element.location(), block(
    width: 100%,
    above: 2.8mm,
    below: 0pt,
    {
      set par(justify: false)
      set text(size: size, fill: color)
      h(indent)
      box(width: width, text(fill: mute, it.prefix()))
      it.body()
      box(width: 1fr, inset: (x: 2mm), repeat(text(fill: hair)[.], gap: 2.4pt))
      it.page()
    },
  ))
  show outline.entry.where(level: 2): it => sub-entry(it, 10mm, 10mm, 10pt, ink)
  show outline.entry.where(level: 3): it => sub-entry(it, 20mm, 12mm, 9pt, mute)
  show outline.entry.where(level: 4): it => sub-entry(it, 30mm, 14mm, 9pt, mute)
  show outline.entry.where(level: 5): it => sub-entry(it, 40mm, 16mm, 9pt, mute)

  // Figures: the caption sits below, numbered per chapter. Tables carry neither a caption nor a number.
  set figure(gap: 3mm, numbering: (..n) => context [#counter(heading).get().first()-#n.pos().first()])
  show figure.where(kind: image): set figure(supplement: [図])
  show figure: set block(width: 100%, above: 8mm, below: 8mm)
  show figure.caption: it => block(width: 100%, {
    set par(justify: false)
    set align(center)
    set text(size: 9pt)
    text(weight: "bold", fill: accent, [#it.supplement #context it.counter.display(it.numbering)])
    if it.body != [] {
      h(3mm)
      ltrim(it.body)
    }
  })
  set table(
    stroke: (x, y) => (top: if y == 0 { 1pt + ink } else { 0.4pt + hair }),
    inset: (x, y) => (left: if x == 0 { 2pt } else { 6pt }, right: 6pt, y: 5.5pt),
  )
  set table.hline(stroke: 0.6pt + ink)
  show table.cell.where(y: 0): set text(weight: "bold")
  show table: set text(size: 9pt)
  show table: set par(justify: false, leading: 0.65em)
  show table: it => block(above: 6mm, below: 6mm, {
    set block(spacing: 0pt)
    show soft-break-points: soft-breaks
    it
    line(length: 100%, stroke: 1pt + ink)
  })

  // Code: a tinted box with a hairline border. Inline code is a `highlight`, not a
  // `box`, so a long identifier can still break at its break points.
  set raw(theme: "/theme/highlight.tmTheme")
  show raw: set text(font: mono)
  show raw.where(block: true): set text(size: 8.5pt)
  // Inline code is 0.89 of the text around it in body text (9.35 pt in 10.5 pt) and 0.95
  // in smaller text such as table cells (8.5 pt in 9 pt, 7.6 pt in 8 pt), where the
  // monospaced face would look too small beside the text.
  // crates/puzzle-doc/src/render/table_width.rs measures it the same way.
  // A `raw` element starts at 0.8em of the text around it (Typst's default), hence the 0.8.
  show raw.where(block: false): it => context {
    show code-run: code-breaks
    let outer = text.size / 0.8
    set text(size: outer * if outer < 10pt { 0.95 } else { 0.89 })
    highlight(fill: code-fill, radius: 1pt, extent: 1.2pt, top-edge: "ascender", bottom-edge: "descender", it)
  }
  show raw.where(block: true): it => {
    show raw.line: l => {
      box(width: 1.6em, align(right, text(size: 7.5pt, fill: faint, str(l.number))))
      h(1.2em)
      l.body
    }
    block(
      width: 100%,
      breakable: true,
      above: 6mm,
      below: 6mm,
      inset: (x: 3mm, y: 2.5mm),
      fill: code-fill,
      stroke: 0.6pt + hair,
      radius: 1.5mm,
      it,
    )
  }

  // Lists, links, footnotes
  set list(marker: text(fill: mute)[•], indent: 2mm, body-indent: 3mm)
  set enum(numbering: n => text(weight: "medium", fill: accent)[#n.], indent: 2mm, body-indent: 3mm)
  show link: it => if type(it.dest) == str { text(fill: accent, it) } else { it }
  set footnote.entry(separator: line(length: 24mm, stroke: 0.4pt + hair), clearance: 3mm, gap: 2mm)
  show footnote.entry: set text(size: 8.5pt, fill: mute)

  // Cover
  page(margin: 0pt, header: none, footer: none, background: watermark-layer, cover((
    ..style,
    ratio: cover-ratio,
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
    fonts: fonts,
    colors: colors,
  )))
  counter(page).update(1)

  // Contents and revision history
  if toc-depth > 0 {
    heading(numbering: none, outlined: false)[目次]
    outline(title: none, depth: toc-depth)
  }
  if revisions.len() > 0 {
    // The column for who made a revision appears only when a revision names someone.
    let with-author = revisions.any(r => r.at(3) != none)
    block(width: 100%, above: 12mm, breakable: false, {
      block(below: 3mm, text(size: 11.5pt, weight: "bold")[改訂履歴])
      table(
        columns: if with-author { (20mm, 30mm, 1fr, 30mm) } else { (20mm, 30mm, 1fr) },
        table.header([版], [日付], [内容], ..if with-author { ([担当],) }),
        table.hline(),
        ..revisions.map(r => (
          text(font: mono, size: 8.5pt, r.at(0)),
          text(font: mono, size: 8.5pt, r.at(1)),
          r.at(2),
          ..if with-author { (if r.at(3) != none { r.at(3) } else { [] },) },
        )).flatten(),
      )
    })
  }

  body
}
