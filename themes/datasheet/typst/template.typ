// PROTOTYPE datasheet theme: semiconductor-datasheet style. A coloured bar with the product name
// and part number on every page, no separate cover, compact tables, a two-column feature list.
#import "text-kit.typ": code-breaks, code-run, ltrim, soft-break-points, soft-breaks

// The colours of the document, set by `template` for `alert`, which runs in the body: a dictionary
// of every colour role (ink, mute, faint, accent, accent2, confidential, rule, surface, code, tint,
// watermark, alert-note ... alert-caution). The design names roles only; a colour theme gives them
// their colours.
#let palette = state("puzzle-datasheet-colors", none)
#let alert-labels = (note: "NOTE", tip: "TIP", important: "IMPORTANT", warning: "WARNING", caution: "CAUTION")
#let alert-icon(kind, color) = {
  let svg = read("../icons/alert-" + kind + ".svg").replace("currentColor", color.to-hex())
  box(height: 1.1em, baseline: 0.2em, image(bytes(svg), format: "svg", height: 1.1em))
}
// A datasheet note: a labelled strip, the label in a solid tab, in the colour of the kind.
#let alert(kind: "note", title: none, body) = context {
  let color = palette.get().at("alert-" + kind)
  block(width: 100%, above: 4mm, below: 4mm, breakable: false, stroke: 0.6pt + color, {
    block(width: 100%, fill: color, inset: (x: 2.5mm, y: 1.4mm), text(fill: white, size: 8pt, weight: "bold", tracking: 0.08em, {
      alert-icon(kind, white); h(1.5mm); if title != none { title } else { alert-labels.at(kind) }
    }))
    block(inset: (x: 2.5mm, y: 2mm), { set text(size: 9pt); set par(justify: false); ltrim(body) })
  })
}
#let table-block(compact: false, keep: false, landscape: false, body) = {
  let inner = if compact { show table: set text(size: 7.5pt); body } else { body }
  let inner = if keep { block(breakable: false, inner) } else { inner }
  if landscape { page(flipped: true, inner) } else { inner }
}

#let template(
  title: "", doc-id: none, version: none, date: none, author: none, company: none, department: none,
  copyright-year: none, logo: none, confidential: none, confidential-color: none,
  watermark: none, cover-theme: "none", cover-ratio: (7, 3), cover-seed: 0, stamps: (),
  accent: none, accent2: none, revisions: (), features: (), colors: none, toc-depth: 3, number-depth: 4,
  fonts: (body: ("Inter",), heading: ("Inter",), mono: ("Intel One Mono",)),
  body,
) = {
  palette.update(colors)
  let ink = colors.ink
  let mute = colors.mute
  let faint = colors.faint
  let rule = colors.rule
  let tint = colors.tint
  let code-fill = colors.code
  set document(title: title, author: if company != none { company } else { () })
  set text(font: fonts.body, size: 9.5pt, lang: "ja", fill: ink)
  set par(justify: true, leading: 0.78em, spacing: 0.95em)
  let band = (doc-id, version).filter(x => x != none).join("  ")

  set page(
    paper: "a4",
    margin: (top: 27mm, bottom: 22mm, x: 18mm),
    header-ascent: 0pt,
    // The coloured bar runs to the paper edge: product name at the left, part number at the right.
    header: place(top + left, dx: -18mm, dy: -0pt, block(width: 210mm, height: 15mm, fill: accent, inset: (x: 18mm), align(horizon, grid(
      columns: (1fr, auto),
      align: (left + horizon, right + horizon),
      text(font: fonts.heading, fill: white, size: 11pt, weight: "bold", tracking: 0.02em, title),
      text(font: fonts.mono, fill: white, size: 9.5pt, band),
    )))),
    footer: context {
      set text(size: 7.5pt, fill: mute)
      grid(columns: (1fr, auto, 1fr), align: (left, center, right),
        if confidential != none { text(weight: "bold", fill: confidential-color, confidential) },
        [#company#if copyright-year != none [ © #copyright-year]],
        [#counter(page).display() / #counter(page).final().first()])
    },
    background: if watermark != none { context {
      let m(s) = text(font: fonts.heading, weight: "bold", size: s, fill: white.transparentize(100%), stroke: (paint: colors.watermark, thickness: 0.6pt), watermark)
      let w = measure(m(100pt)).width
      place(center + horizon, rotate(-45deg, m(100pt * (190mm / w))))
    } },
  )

  set heading(numbering: if number-depth > 0 { (..n) => if n.pos().len() <= number-depth { numbering("1.1", ..n) } } else { none })
  let num = context text(fill: accent, counter(heading).display("1.1"))
  let numbered(it) = it.numbering != none and it.level <= number-depth
  show heading: set text(font: fonts.heading)
  show heading: set par(justify: false)
  show heading.where(level: 1): it => {
    counter(figure.where(kind: image)).update(0)
    block(width: 100%, above: 8mm, below: 4mm, sticky: true, {
      block(width: 100%, fill: tint, stroke: (left: 3pt + accent), inset: (x: 3mm, y: 2mm), text(size: 14pt, weight: "bold", { if numbered(it) { num; h(3mm) }; it.body }))
    })
  }
  show heading.where(level: 2): it => block(width: 100%, above: 6mm, below: 2.5mm, sticky: true, stroke: (bottom: 0.5pt + accent), inset: (bottom: 1.2mm), text(size: 11pt, weight: "bold", { if numbered(it) { num; h(2.5mm) }; it.body }))
  show heading.where(level: 3): it => block(above: 5mm, below: 2mm, sticky: true, text(size: 9.5pt, weight: "bold", { if numbered(it) { num; h(2mm) }; it.body }))
  show heading.where(level: 4): it => block(above: 4mm, below: 2mm, sticky: true, text(size: 9pt, weight: "bold", fill: mute, it.body))
  show heading.where(level: 5): it => block(above: 4mm, below: 2mm, sticky: true, text(size: 9pt, weight: "bold", fill: mute, it.body))

  show outline.entry: it => link(it.element.location(), block(above: if it.level == 1 { 2.2mm } else { 1.2mm }, below: 0pt, {
    set par(justify: false); set text(size: 8.5pt, weight: if it.level == 1 { "bold" } else { "regular" })
    h((it.level - 1) * 5mm); box(width: 9mm, it.prefix()); it.body()
    box(width: 1fr, inset: (x: 1.5mm), repeat(text(fill: faint)[.], gap: 2pt)); it.page()
  }))

  set figure(gap: 2.5mm, numbering: (..n) => context [#counter(heading).get().first()-#n.pos().first()])
  show figure.where(kind: image): set figure(supplement: [Figure])
  show figure: set block(width: 100%, above: 5mm, below: 5mm)
  show figure.caption: it => block(width: 100%, { set align(center); set text(size: 8pt, fill: mute); text(weight: "bold", fill: accent, [#it.supplement #context it.counter.display(it.numbering)]); if it.body != [] { h(2mm); ltrim(it.body) } })

  // Dense tables: a accent header row, hairlines, small type.
  set table(stroke: (x, y) => (bottom: 0.4pt + rule, top: if y == 0 { 0.8pt + accent }), inset: (x: 4pt, y: 3pt),
    fill: (x, y) => if y == 0 { accent } else if calc.odd(y) { colors.surface })
  show table.cell.where(y: 0): set text(fill: white, weight: "bold")
  show table: set text(size: 8pt)
  show table: set par(justify: false, leading: 0.55em)
  show table: it => block(above: 4mm, below: 4mm, { set block(spacing: 0pt); show soft-break-points: soft-breaks; it })

  set raw(theme: "/theme/highlight.tmTheme")
  show raw: set text(font: fonts.mono)
  show raw.where(block: true): set text(size: 7.8pt)
  show raw.where(block: false): it => context { show code-run: code-breaks; set text(size: text.size * 0.9 / 0.8); highlight(fill: code-fill, radius: 1pt, extent: 1pt, top-edge: "ascender", bottom-edge: "descender", it) }
  show raw.where(block: true): it => block(width: 100%, above: 4mm, below: 4mm, inset: (x: 3mm, y: 2mm), fill: code-fill, stroke: (left: 2pt + accent), it)

  set list(marker: text(fill: accent)[▪], indent: 1mm, body-indent: 2.5mm)
  set enum(indent: 1mm, body-indent: 2.5mm)
  show link: it => if type(it.dest) == str { text(fill: accent, it) } else { it }
  show footnote.entry: set text(size: 7.5pt, fill: mute)

  // Page 1: product title, part number line, a two-column feature list, then the contents.
  block(width: 100%, above: 2mm, below: 3mm, text(size: 24pt, weight: "bold", font: fonts.heading, title))
  block(below: 4mm, text(size: 10pt, fill: mute, (doc-id, version, date, author, company, department).filter(x => x != none).join([  |  ])))
  // The feature list: only when the document has `features`, in two columns.
  if features.len() > 0 {
    block(width: 100%, stroke: (top: 1.4pt + accent, bottom: 0.5pt + rule), inset: (y: 3mm), {
      text(weight: "bold", fill: accent, size: 10pt, tracking: 0.08em)[FEATURES]
      v(1.5mm)
      set text(size: 9pt)
      let half = calc.ceil(features.len() / 2)
      grid(columns: (1fr, 1fr), column-gutter: 8mm,
        list(..features.slice(0, half)),
        list(..features.slice(half)))
    })
  }
  if revisions.len() > 0 {
    block(above: 5mm, below: 2mm, text(size: 10pt, weight: "bold", font: fonts.heading)[改訂履歴])
    table(columns: (16mm, 24mm, 1fr, 26mm), table.header([版], [日付], [内容], [担当]),
      ..revisions.map(r => (r.at(0), r.at(1), r.at(2), if r.at(3) != none { r.at(3) } else { [] })).flatten())
  }
  if toc-depth > 0 {
    block(above: 5mm, below: 1mm, text(size: 10pt, weight: "bold", font: fonts.heading)[目次])
    outline(title: none, depth: calc.min(toc-depth, 2))
  }
  body
}
