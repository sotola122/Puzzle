// PROTOTYPE report theme: modern corporate report. A full-bleed dark title page, large chapter
// openers with a big number, a thin rule beside section numbers, charcoal plus one accent accent.
#import "text-kit.typ": code-breaks, code-run, ltrim, soft-break-points, soft-breaks
#import "components/alert.typ": alert, alert-setup
#import "components/code.typ": code-look
#import "components/table.typ": table-block, table-look
#import "components/heading.typ": chapter-prefix-width, heading-look
#import "components/caption.typ": caption-look
#import "components/quote.typ": quote-look
#import "components/list.typ": list-look

// The styles of the components (`[theme.alert]`, `[theme.code]`, `[theme.table]`, `[theme.heading]`,
// `[theme.caption]`, `[theme.quote]`, `[theme.list]` of the profile) are drawn by components/; this
// file gives them the sizes and spacing of the design.
// Its own alerts (`tint`) put every kind in the accent: the icon and the label tell them apart.

#let template(
  title: "", doc-id: none, version: none, date: none, author: none, company: none, department: none,
  copyright-year: none, logo: none, confidential: none, confidential-color: none,
  watermark: none, cover-theme: "dark", cover-ratio: (7, 3), cover-seed: 0, stamps: (),
  accent: none, accent2: none, revisions: (), features: (), colors: none, toc-depth: 3, number-depth: 4,
  fonts: (body: ("Inter",), heading: ("Inter",), mono: ("Intel One Mono",)),
  components: (alert: "tint", code: (style: "soft", line-numbers: false, language-label: false), table: "band", heading: (style: "number", chapter-break: true), caption: (style: "label", position: "below"), quote: "native", list: "native"), // see components/
  body,
) = {
  alert-setup(components.alert, colors, (
    tone: "accent",
    labels: (note: "Note", tip: "Tip", important: "Important", warning: "Warning", caution: "Caution"),
    upper: true,
    above: 6mm,
    below: 6mm,
    label-size: 8.5pt,
    label-tracking: 0.04em,
    label-font: none,
    icon-size: 1.15em,
    icon-gap: 1.6mm,
    label-gap: 1.8mm,
    body-size: 9.5pt,
    justify: false,
  ))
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
  show: heading-look.with(
    style: components.heading.style,
    chapter-break: components.heading.chapter-break,
    number-depth: number-depth,
    colors: colors,
    accent: accent,
    tokens: (
      font: fonts.heading,
      sizes: (24pt, 14pt, 11.5pt, 10pt, 10pt),
      above: (none, 10mm, 8mm, 6mm, 6mm),
      below: (12mm, 4mm, 3mm, 2.5mm, 2.5mm),
      gap: (5mm, 4mm, 3mm, 2.5mm, 2.5mm),
      chapter-top: 24mm,
      chapter-gap: 24mm,
      number-max: 3,
      muted-from: 4,
      leading: 0.5em,
      margin-left: 32mm,
    ),
  )

  show outline.entry: it => link(it.element.location(), block(above: if it.level == 1 { 4mm } else { 1.8mm }, below: 0pt, {
    set par(justify: false); set text(size: if it.level == 1 { 10pt } else { 9pt }, weight: if it.level == 1 { "bold" } else { "regular" }, fill: if it.level == 1 { ink } else { mute })
    h((it.level - 1) * 8mm); box(width: if it.level == 1 { chapter-prefix-width(components.heading.style, 10mm) } else { 10mm }, text(fill: accent, it.prefix())); it.body(); h(1fr); it.page()
  }))

  set figure(numbering: (..n) => context [#counter(heading).get().first()-#n.pos().first()])
  show figure.where(kind: image): set figure(supplement: [Figure])
  show: caption-look.with(style: components.caption.style, position: components.caption.position, colors: colors, accent: accent, tokens: (
    gap: 3mm,
    number-gap: 3mm,
    above: 8mm,
    below: 8mm,
    size: 8.5pt,
    align: left,
    justify: false,
    number-color: accent,
    number-font: none,
    title-color: mute,
  ))

  show: table-look.with(style: components.table, colors: colors, tokens: (
    inset: (x: 6pt, y: 5.5pt),
    compact-inset: none,
    size: 9pt,
    compact-size: 8pt,
    leading: 0.65em,
    above: 6mm,
    below: 6mm,
    header-font: none,
  ))

  show: code-look.with(
    style: components.code.style,
    line-numbers: components.code.line-numbers,
    language-label: components.code.language-label,
    colors: colors,
    dark: components.code.at("dark", default: none),
    tokens: (font: fonts.mono, size: 8.5pt, inset: (x: 4mm, y: 3mm), radius: 2mm, edge: "rule", above: 6mm, below: 6mm),
  )
  show raw.where(block: false): it => context { show code-run: code-breaks; set text(size: text.size * 0.9 / 0.8); highlight(fill: code-fill, radius: 1.5pt, extent: 1.2pt, top-edge: "ascender", bottom-edge: "descender", it) }

  set list(marker: text(fill: accent)[■], indent: 1mm, body-indent: 3mm) if components.list == "native"
  set enum(numbering: n => text(fill: accent, weight: "bold")[#n], indent: 1mm, body-indent: 3mm) if components.list == "native"
  show: list-look.with(style: components.list, colors: colors, accent: accent, tokens: (indent: 1mm, body-indent: 3mm))
  show: quote-look.with(style: components.quote, colors: colors, accent: accent, font: fonts.heading)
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
