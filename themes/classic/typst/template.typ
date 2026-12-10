// PROTOTYPE classic theme: a framed, traditional Japanese engineering document. A frame on every
// page, a drawing-style title block at the bottom right of the title page, 第1章 chapter headings
// and a Mincho (serif) body. Black only.
#import "text-kit.typ": code-breaks, code-run, ltrim, soft-break-points, soft-breaks
#import "components/alert.typ": alert, alert-setup
#import "components/code.typ": code-look
#import "components/table.typ": table-block, table-look

// The alert, code and table styles (`[theme.alert]`, `[theme.code]`, `[theme.table]` of the
// profile) are drawn by components/; this file gives them the sizes and spacing of the design.
// Its own alerts (`tab`), code and tables are black only: every kind is in ink.

#let template(
  title: "", doc-id: none, version: none, date: none, author: none, company: none, department: none,
  copyright-year: none, logo: none, confidential: none, confidential-color: none,
  watermark: none, cover-theme: "frame", cover-ratio: (7, 3), cover-seed: 0, stamps: (),
  accent: none, accent2: none, revisions: (), features: (), colors: none, toc-depth: 3, number-depth: 4,
  fonts: (body: ("Noto Serif CJK JP",), heading: ("Noto Serif CJK JP",), mono: ("Intel One Mono",)),
  components: (alert: "tab", code: (style: "box", line-numbers: false, language-label: false), table: "grid"), // see components/
  body,
) = {
  // Labels and small print use the heading font: the design is a single Mincho face.
  let sans = fonts.heading
  alert-setup(components.alert, colors, (
    tone: "ink",
    labels: (note: "備考", tip: "参考", important: "重要", warning: "警告", caution: "注意"),
    upper: false,
    above: 6mm,
    below: 5mm,
    label-size: 8.5pt,
    label-tracking: 0em,
    label-font: none,
    icon-size: 1.1em,
    icon-gap: 1.5mm,
    label-gap: 2mm,
    body-size: 9.5pt,
    justify: false,
  ))
  let ink = colors.ink
  let mute = colors.mute
  let faint = colors.faint
  let shade = colors.surface
  let code-fill = colors.code
  set document(title: title, author: if company != none { company } else { () })
  set text(font: fonts.body, size: 10pt, lang: "ja", fill: ink)
  set par(justify: true, leading: 0.95em, spacing: 1.2em)

  // The frame: a heavy outer line and a thin inner line, 9 mm from the paper edge.
  let frame = place(top + left, dx: 0pt, dy: 0pt, {
    place(top + left, dx: 9mm, dy: 9mm, rect(width: 210mm - 18mm, height: 297mm - 18mm, stroke: 1.1pt + ink))
    place(top + left, dx: 11mm, dy: 11mm, rect(width: 210mm - 22mm, height: 297mm - 22mm, stroke: 0.35pt + ink))
  })
  let wm = if watermark != none { context {
    let m(s) = text(font: sans, weight: "bold", size: s, fill: white.transparentize(100%), stroke: (paint: colors.watermark, thickness: 0.6pt), watermark)
    let w = measure(m(100pt)).width
    place(center + horizon, rotate(-45deg, m(100pt * (170mm / w))))
  } }

  set page(
    paper: "a4",
    margin: (top: 26mm, bottom: 26mm, x: 28mm),
    background: { frame; wm },
    header: context {
      set text(font: sans, size: 8pt)
      grid(columns: (1fr, auto), align: (left + bottom, right + bottom), title, [#(doc-id, version).filter(x => x != none).join("  ")])
    },
    footer: context {
      set text(font: sans, size: 8pt)
      grid(columns: (1fr, auto, 1fr), align: (left + horizon, center + horizon, right + horizon),
        if confidential != none { text(weight: "bold", confidential) }, [— #counter(page).display() —], [#company])
    },
  )

  // Chapters read 第1章; sections 1.1, 1.1.1.
  set heading(numbering: if number-depth > 0 { (..n) => if n.pos().len() <= number-depth { if n.pos().len() == 1 { "第" + str(n.pos().first()) + "章" } else { numbering("1.1", ..n) } } } else { none })
  let numbered(it) = it.numbering != none and it.level <= number-depth
  // A chapter number is drawn from three boxes, so that no space is put between 第, the digits and
  // 章: "第3章", not "第 3 章". (A box is not text, so the CJK-Latin spacing does not reach it.)
  let num(it) = context {
    let n = counter(heading).at(it.location())
    if it.level == 1 {
      box("第") + box(str(n.first())) + box("章")
    } else {
      counter(heading).display(it.numbering)
    }
  }
  show heading: set text(font: fonts.heading, weight: "bold")
  show heading: set par(justify: false, leading: 0.5em)
  show heading.where(level: 1): it => {
    pagebreak(weak: true)
    counter(figure.where(kind: image)).update(0)
    block(width: 100%, above: 0pt, below: 8mm, sticky: true, stroke: (top: 1.4pt + ink, bottom: 0.4pt + ink), inset: (y: 4mm), {
      if numbered(it) { text(size: 10.5pt, weight: "regular", num(it)); linebreak() }
      text(size: 20pt, it.body)
    })
  }
  show heading.where(level: 2): it => block(width: 100%, above: 9mm, below: 4mm, sticky: true, stroke: (left: 2.5pt + ink), inset: (left: 3mm), text(size: 13pt, { if numbered(it) { num(it); h(3.5mm) }; it.body }))
  show heading.where(level: 3): it => block(above: 7mm, below: 3mm, sticky: true, text(size: 11pt, { if numbered(it) { num(it); h(3mm) }; it.body }))
  show heading.where(level: 4): it => block(above: 6mm, below: 2.5mm, sticky: true, text(size: 10pt, { if numbered(it) { num(it); h(2.5mm) }; it.body }))
  show heading.where(level: 5): it => block(above: 5mm, below: 2mm, sticky: true, text(size: 10pt, it.body))

  show outline.entry: it => link(it.element.location(), block(above: if it.level == 1 { 3.4mm } else { 1.7mm }, below: 0pt, {
    set par(justify: false); set text(size: 9.5pt, weight: if it.level == 1 { "bold" } else { "regular" })
    h((it.level - 1) * 8mm); box(width: if it.level == 1 { 14mm } else { 11mm }, if it.level == 1 { box("第") + box(str(counter(heading).at(it.element.location()).first())) + box("章") } else { it.prefix() }); it.body()
    box(width: 1fr, inset: (x: 2mm), repeat(text(weight: "regular", fill: mute)[.], gap: 2.6pt)); it.page()
  }))

  set figure(gap: 3mm, numbering: (..n) => context [#counter(heading).get().first()-#n.pos().first()])
  show figure.where(kind: image): set figure(supplement: [図])
  show figure: set block(width: 100%, above: 7mm, below: 7mm)
  show figure.caption: it => block(width: 100%, { set par(justify: false); set align(center); set text(size: 9pt); text(font: sans, weight: "bold", [#it.supplement #context it.counter.display(it.numbering)]); if it.body != [] { h(3mm); ltrim(it.body) } })

  show: table-look.with(style: components.table, colors: colors, tokens: (
    inset: (x: 5pt, y: 4.5pt),
    compact-inset: none,
    size: 9pt,
    compact-size: 8pt,
    leading: 0.65em,
    above: 5mm,
    below: 5mm,
    header-font: sans,
  ))

  show: code-look.with(
    style: components.code.style,
    line-numbers: components.code.line-numbers,
    language-label: components.code.language-label,
    colors: colors,
    dark: components.code.at("dark", default: none),
    tokens: (font: fonts.mono, size: 8.5pt, inset: (x: 3mm, y: 2.5mm), radius: 0mm, edge: "ink", above: 5mm, below: 5mm),
  )
  show raw.where(block: false): it => context { show code-run: code-breaks; set text(size: text.size * 0.9 / 0.8); highlight(fill: code-fill, radius: 0pt, extent: 1.2pt, top-edge: "ascender", bottom-edge: "descender", it) }

  set list(marker: [・], indent: 2mm, body-indent: 2mm)
  set enum(indent: 2mm, body-indent: 3mm)
  show link: it => if type(it.dest) == str { underline(stroke: 0.4pt, offset: 1.5pt, it) } else { it }
  show footnote.entry: set text(size: 8.5pt)

  // Title page: the title in the middle of the frame; a title block at the bottom right.
  page(margin: (top: 26mm, bottom: 26mm, x: 28mm), header: none, footer: none, background: { frame; wm }, {
    align(center, {
      v(34mm)
      if company != none { text(font: sans, size: 11pt, tracking: 0.2em, company); linebreak() }
      if department != none { text(font: sans, size: 9.5pt, fill: mute, tracking: 0.12em, department) }
      v(30mm)
      line(length: 100%, stroke: 0.4pt + ink)
      v(2mm)
      par(leading: 0.55em, text(size: 28pt, weight: "bold", tracking: 0.12em, title))
      v(2mm)
      line(length: 100%, stroke: 1.4pt + ink)
    })
    v(1fr)
    // The approval boxes, then the title block: drawing-style tables at the bottom right.
    if stamps.len() > 0 {
      align(right, block(breakable: false, grid(columns: (22mm,) * stamps.len(), rows: (6mm, 13mm), stroke: 0.6pt + ink, align: center + horizon,
        fill: (x, y) => if y == 0 { shade },
        ..stamps.map(l => text(font: sans, size: 8pt, l)), ..stamps.map(_ => []))))
      v(3mm)
    }
    align(right, block(breakable: false, grid(
      columns: (20mm, 46mm, 20mm, 46mm), rows: (8mm,) * 3,
      stroke: 0.6pt + ink, align: center + horizon, inset: 1.5mm,
      fill: (x, y) => if calc.even(x) { shade },
      ..([文書名], grid.cell(colspan: 3, align: left, text(weight: "bold", title))),
      ..([文書番号], if doc-id != none { doc-id } else { [] }, [版], if version != none { version } else { [] }),
      ..([作成日], if date != none { date } else { [] }, [作成者], if author != none { text(size: 9pt, author) } else { [] }),
    )))
    if confidential != none { v(3mm); align(right, text(font: sans, size: 8.5pt, weight: "bold", tracking: 0.1em, confidential)) }
  })
  counter(page).update(1)

  if revisions.len() > 0 {
    block(width: 100%, above: 0pt, below: 5mm, stroke: (top: 1.4pt + ink, bottom: 0.4pt + ink), inset: (y: 3mm), text(size: 15pt, weight: "bold")[改訂履歴])
    table(columns: (18mm, 28mm, 1fr, 26mm), table.header([版], [日付], [内容], [担当]),
      ..revisions.map(r => (r.at(0), r.at(1), r.at(2), if r.at(3) != none { r.at(3) } else { [] })).flatten())
  }
  if toc-depth > 0 {
    block(width: 100%, above: 10mm, below: 3mm, stroke: (top: 1.4pt + ink, bottom: 0.4pt + ink), inset: (y: 3mm), text(size: 15pt, weight: "bold")[目　次])
    outline(title: none, depth: toc-depth)
  }
  body
}
