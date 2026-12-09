// PROTOTYPE report theme: modern corporate report. A full-bleed dark title page, large chapter
// openers with a big number, a thin rule beside section numbers, charcoal plus one accent accent.
#import "text-kit.typ": code-breaks, code-run, ltrim, soft-break-points, soft-breaks

// The colours of the document, set by `template` for `alert`, which runs in the body: a dictionary
// of every colour role (ink, mute, faint, accent, accent2, confidential, rule, surface, code, tint,
// watermark, alert-note ... alert-caution). The design names roles only; a colour theme gives them
// their colours.
#let palette = state("puzzle-report-colors", none)

#let alert-labels = (note: "Note", tip: "Tip", important: "Important", warning: "Warning", caution: "Caution")
#let alert-icon(kind, color) = {
  let svg = read("../icons/alert-" + kind + ".svg").replace("currentColor", color.to-hex())
  box(height: 1.15em, baseline: 0.2em, image(bytes(svg), format: "svg", height: 1.15em))
}
#let alert(kind: "note", title: none, body) = context {
  let c = palette.get()
  block(width: 100%, above: 6mm, below: 6mm, breakable: false,
    fill: c.tint, inset: (left: 5mm, right: 4mm, y: 3.2mm), stroke: (left: 3pt + c.accent), {
      block(below: 1.8mm, text(size: 8.5pt, weight: "bold", fill: c.accent, tracking: 0.04em, { alert-icon(kind, c.accent); h(1.6mm); upper(if title != none { title } else { alert-labels.at(kind) }) }))
      set text(size: 9.5pt); set par(justify: false); ltrim(body)
    })
}
#let table-block(compact: false, keep: false, landscape: false, body) = {
  let inner = if compact { show table: set text(size: 8pt); body } else { body }
  let inner = if keep { block(breakable: false, inner) } else { inner }
  if landscape { page(flipped: true, inner) } else { inner }
}

#let template(
  title: "", doc-id: none, version: none, date: none, author: none, company: none, department: none,
  copyright-year: none, logo: none, confidential: none, confidential-color: none,
  watermark: none, cover-theme: "dark", cover-ratio: (7, 3), cover-seed: 0, stamps: (),
  accent: none, accent2: none, revisions: (), features: (), colors: none, toc-depth: 3, number-depth: 4,
  fonts: (body: ("Inter",), heading: ("Inter",), mono: ("Intel One Mono",)),
  body,
) = {
  palette.update(colors)
  let ink = colors.ink
  let mute = colors.mute
  let faint = colors.faint
  let hair = colors.rule
  let code-fill = colors.code
  set document(title: title, author: if company != none { company } else { () })
  set text(font: fonts.body, size: 10pt, lang: "ja", fill: ink)
  set par(justify: true, leading: 1em, spacing: 1.45em)

  let wm = if watermark != none { context {
    let m(s) = text(font: fonts.heading, weight: "bold", size: s, fill: white.transparentize(100%), stroke: (paint: colors.watermark, thickness: 0.6pt), watermark)
    let w = measure(m(100pt)).width
    place(center + horizon, rotate(-45deg, m(100pt * (195mm / w))))
  } }

  set page(
    paper: "a4",
    margin: (top: 28mm, bottom: 26mm, left: 32mm, right: 26mm),
    background: wm,
    header: context {
      set text(size: 7.5pt, fill: mute, tracking: 0.06em)
      grid(columns: (1fr, auto), align: (left, right), upper(title), if confidential != none { text(fill: accent, weight: "bold", confidential) })
    },
    footer: context {
      set text(size: 8pt, fill: mute)
      grid(columns: (1fr, auto), align: (left + horizon, right + horizon),
        [#(doc-id, version).filter(x => x != none).join("  ·  ")],
        text(weight: "bold", fill: ink, counter(page).display("01")))
    },
  )

  // Chapters: a big number over the title, on a new page. Sections: the number hangs in the margin
  // beside a thin accent rule.
  set heading(numbering: if number-depth > 0 { (..n) => if n.pos().len() <= number-depth { numbering("1.1", ..n) } } else { none })
  let numbered(it) = it.numbering != none and it.level <= number-depth
  let hang(it, size, gap) = block(above: gap.at(0), below: gap.at(1), sticky: true, {
    if numbered(it) {
      place(left, dx: -24mm, box(width: 19mm, align(right, text(size: size * 0.95, weight: "bold", fill: accent, context counter(heading).display("1.1")))))
      place(left, dx: -3.5mm, dy: 0.1em, line(angle: 90deg, length: size * 1.15, stroke: 0.6pt + accent))
    }
    text(size: size, weight: "bold", it.body)
  })
  show heading: set text(font: fonts.heading)
  show heading: set par(justify: false, leading: 0.5em)
  show heading.where(level: 1): it => {
    pagebreak(weak: true)
    counter(figure.where(kind: image)).update(0)
    block(width: 100%, above: 24mm, below: 12mm, sticky: true, {
      if numbered(it) { text(size: 64pt, weight: "bold", fill: accent, tracking: -0.02em, context counter(heading).display("01")) }
      v(-2mm)
      line(length: 18mm, stroke: 2.5pt + ink)
      v(3mm)
      text(size: 24pt, weight: "bold", it.body)
    })
  }
  show heading.where(level: 2): it => hang(it, 14pt, (10mm, 4mm))
  show heading.where(level: 3): it => hang(it, 11.5pt, (8mm, 3mm))
  show heading.where(level: 4): it => block(above: 6mm, below: 2.5mm, sticky: true, text(size: 10pt, weight: "bold", fill: mute, it.body))
  show heading.where(level: 5): it => block(above: 6mm, below: 2.5mm, sticky: true, text(size: 10pt, weight: "bold", fill: mute, it.body))

  show outline.entry: it => link(it.element.location(), block(above: if it.level == 1 { 4mm } else { 1.8mm }, below: 0pt, {
    set par(justify: false); set text(size: if it.level == 1 { 10pt } else { 9pt }, weight: if it.level == 1 { "bold" } else { "regular" }, fill: if it.level == 1 { ink } else { mute })
    h((it.level - 1) * 8mm); box(width: 10mm, text(fill: accent, it.prefix())); it.body(); h(1fr); it.page()
  }))

  set figure(gap: 3mm, numbering: (..n) => context [#counter(heading).get().first()-#n.pos().first()])
  show figure.where(kind: image): set figure(supplement: [Figure])
  show figure: set block(width: 100%, above: 8mm, below: 8mm)
  show figure.caption: it => block(width: 100%, { set par(justify: false); set align(left); set text(size: 8.5pt, fill: mute); text(weight: "bold", fill: accent, [#it.supplement #context it.counter.display(it.numbering)]); h(3mm); ltrim(it.body) })

  // Tables: a charcoal header row with white text, hairlines.
  set table(stroke: (x, y) => (bottom: 0.4pt + hair), inset: (x: 6pt, y: 5.5pt), fill: (x, y) => if y == 0 { ink })
  show table.cell.where(y: 0): set text(fill: white, weight: "bold")
  show table: set text(size: 9pt)
  show table: set par(justify: false, leading: 0.65em)
  show table: it => block(above: 6mm, below: 6mm, { set block(spacing: 0pt); show soft-break-points: soft-breaks; it })

  set raw(theme: "/theme/highlight.tmTheme")
  show raw: set text(font: fonts.mono)
  show raw.where(block: true): set text(size: 8.5pt)
  show raw.where(block: false): it => context { show code-run: code-breaks; set text(size: text.size * 0.9 / 0.8); highlight(fill: code-fill, radius: 1.5pt, extent: 1.2pt, top-edge: "ascender", bottom-edge: "descender", it) }
  show raw.where(block: true): it => block(width: 100%, above: 6mm, below: 6mm, inset: (x: 4mm, y: 3mm), fill: code-fill, radius: 2mm, it)

  set list(marker: text(fill: accent)[■], indent: 1mm, body-indent: 3mm)
  set enum(numbering: n => text(fill: accent, weight: "bold")[#n], indent: 1mm, body-indent: 3mm)
  show link: it => if type(it.dest) == str { text(fill: accent, it) } else { it }
  show footnote.entry: set text(size: 8.5pt, fill: mute)

  // Title page: full bleed, dark.
  page(margin: 0pt, header: none, footer: none, fill: ink, background: none, {
    set text(fill: white, font: fonts.heading)
    place(top + left, dx: 22mm, dy: 22mm, if company != none { text(size: 10pt, weight: "bold", tracking: 0.12em, upper(company)) })
    place(top + right, dx: -22mm, dy: 22mm, if confidential != none { text(size: 8.5pt, weight: "bold", tracking: 0.12em, fill: accent, upper(confidential)) })
    place(left + horizon, dx: 22mm, dy: -10mm, block(width: 150mm, {
      rect(width: 26mm, height: 5pt, fill: accent)
      v(9mm)
      par(leading: 0.45em, justify: false, text(size: 40pt, weight: "bold", tracking: -0.01em, title))
      v(8mm)
      text(size: 12pt, fill: faint, (doc-id, version).filter(x => x != none).join("   ·   "))
    }))
    place(bottom + left, dx: 22mm, dy: -22mm, grid(columns: (auto, auto), column-gutter: 16mm, row-gutter: 3mm,
      ..(("DATE", date), ("AUTHOR", author), ("DEPARTMENT", department)).filter(x => x.at(1) != none).map(x => (text(size: 7.5pt, tracking: 0.12em, fill: accent, weight: "bold", x.at(0)), text(size: 10pt, x.at(1)))).flatten()))
    if stamps.len() > 0 {
      place(bottom + right, dx: -22mm, dy: -22mm, grid(columns: (22mm,) * stamps.len(), column-gutter: 3mm, row-gutter: 1.5mm, align: left,
        ..stamps.map(l => text(size: 7.5pt, fill: faint, l)), ..stamps.map(_ => box(width: 22mm, height: 12mm, stroke: 0.5pt + faint))))
    }
  })
  counter(page).update(1)

  if revisions.len() > 0 {
    block(above: 4mm, below: 4mm, text(size: 18pt, weight: "bold", font: fonts.heading)[改訂履歴])
    table(columns: (18mm, 28mm, 1fr, 26mm), table.header([版], [日付], [内容], [担当]),
      ..revisions.map(r => (r.at(0), r.at(1), r.at(2), if r.at(3) != none { r.at(3) } else { [] })).flatten())
  }
  if toc-depth > 0 {
    block(above: 12mm, below: 3mm, text(size: 18pt, weight: "bold", font: fonts.heading)[目次])
    outline(title: none, depth: toc-depth)
  }
  body
}
