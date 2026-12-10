// PROTOTYPE datasheet theme: semiconductor-datasheet style. A coloured bar with the product name
// and part number on every page, no separate cover, compact tables, a two-column feature list.
#import "text-kit.typ": code-breaks, code-run, ltrim, soft-break-points, soft-breaks
#import "components/alert.typ": alert, alert-setup
#import "components/code.typ": code-look
#import "components/table.typ": table-block, table-look

// The alert, code and table styles (`[theme.alert]`, `[theme.code]`, `[theme.table]` of the
// profile) are drawn by components/; this file gives them the sizes and spacing of the design.

#let template(
  title: "", doc-id: none, version: none, date: none, author: none, company: none, department: none,
  copyright-year: none, logo: none, confidential: none, confidential-color: none,
  watermark: none, cover-theme: "none", cover-ratio: (7, 3), cover-seed: 0, stamps: (),
  accent: none, accent2: none, revisions: (), features: (), colors: none, toc-depth: 3, number-depth: 4,
  fonts: (body: ("Inter",), heading: ("Inter",), mono: ("Intel One Mono",)),
  components: (alert: "strip", code: (style: "bar", line-numbers: false, language-label: false), table: "zebra"), // see components/
  body,
) = {
  alert-setup(components.alert, colors, (
    tone: "kind",
    labels: (note: "NOTE", tip: "TIP", important: "IMPORTANT", warning: "WARNING", caution: "CAUTION"),
    upper: false,
    above: 4mm,
    below: 4mm,
    label-size: 8pt,
    label-tracking: 0.08em,
    label-font: none,
    icon-size: 1.1em,
    icon-gap: 1.5mm,
    label-gap: 2mm,
    body-size: 9pt,
    justify: false,
  ))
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

  show: table-look.with(style: components.table, colors: colors, tokens: (
    inset: (x: 4pt, y: 3pt),
    compact-inset: none,
    size: 8pt,
    compact-size: 7.5pt,
    leading: 0.55em,
    above: 4mm,
    below: 4mm,
    header-font: none,
  ))

  show: code-look.with(
    style: components.code.style,
    line-numbers: components.code.line-numbers,
    language-label: components.code.language-label,
    colors: colors,
    dark: components.code.at("dark", default: none),
    tokens: (font: fonts.mono, size: 7.8pt, inset: (x: 3mm, y: 2mm), radius: 0mm, edge: "rule", above: 4mm, below: 4mm),
  )
  show raw.where(block: false): it => context { show code-run: code-breaks; set text(size: text.size * 0.9 / 0.8); highlight(fill: code-fill, radius: 1pt, extent: 1pt, top-edge: "ascender", bottom-edge: "descender", it) }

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
