// The title page of the formal theme: the one fixed page behind the cover theme name
// `standard`. There is no pattern.
//
// Top: company, department and logo at the left, the confidentiality mark at the right.
// Middle: the title between two rules, then a ruled table of document number, version, date and
// author. Bottom: the document control table (作成 / 確認 / 承認, from `stamps`) at the right, and
// a hairline with the copyright line.
// The page is laid out in the margins of the content pages (25 mm at the sides).


// The confidentiality mark: bold tracked text in a thin box.
#let mark(body, color, font) = box(
  stroke: 0.8pt + color,
  inset: (x: 2.6mm, y: 1.6mm),
  text(font: font, size: 9pt, weight: "bold", tracking: 0.12em, fill: color, body),
)

// The document control table. One column per stamp heading, in the order given; the rows are
// the heading, the name, the date and a box for the seal with a dotted circle as a guide.
#let control-table(labels, fonts, width, c) = {
  let (ink, shade, hair) = (c.ink, c.surface, c.rule)
  let label-width = 16mm
  let cell = calc.min(32mm, (width - label-width) / labels.len())
  align(right, block(breakable: false, grid(
    columns: (label-width,) + (cell,) * labels.len(),
    rows: (6.5mm, 7.5mm, 7.5mm, 18mm),
    stroke: 0.6pt + ink,
    fill: (x, y) => if x == 0 or y == 0 { shade },
    align: center + horizon,
    [],
    ..labels.map(l => text(font: fonts.heading, size: 9pt, weight: "bold", tracking: 0.12em, l)),
    text(font: fonts.heading, size: 8.5pt, [氏名]),
    ..labels.map(_ => []),
    text(font: fonts.heading, size: 8.5pt, [日付]),
    ..labels.map(_ => []),
    text(font: fonts.heading, size: 8.5pt, [印]),
    ..labels.map(_ => circle(radius: 6mm, stroke: (paint: hair, thickness: 0.5pt, dash: "dotted"))),
  )))
}

#let cover(m) = {
  // Colour roles of the document.
  let (ink, mute, hair, shade) = (m.colors.ink, m.colors.mute, m.colors.rule, m.colors.surface)
  set text(font: m.fonts.body, size: 10pt, fill: ink, lang: "ja")
  set par(justify: false)

  let company = if m.company != none or m.department != none or m.logo != none {
    stack(
      dir: ttb,
      spacing: 2.4mm,
      ..if m.logo != none { (image(m.logo, height: 12mm),) },
      ..if m.company != none { (text(font: m.fonts.heading, size: 11.5pt, weight: "bold", tracking: 0.06em, m.company),) },
      ..if m.department != none { (text(size: 9.5pt, fill: mute, tracking: 0.06em, m.department),) },
    )
  }
  grid(
    columns: (1fr, auto),
    align: (left + top, right + top),
    company,
    if m.confidential != none { mark(m.confidential, m.confidential-color, m.fonts.heading) },
  )

  v(36mm)
  line(length: 100%, stroke: 1.6pt + ink)
  v(8mm)
  align(center, par(leading: 0.55em, text(font: m.fonts.heading, size: 26pt, weight: "bold", tracking: 0.08em, m.title)))
  v(8mm)
  line(length: 100%, stroke: 0.5pt + ink)
  v(14mm)

  let facts = (
    if m.doc-id != none { ([文書番号], m.doc-id) },
    if m.version != none { ([版数], m.version) },
    if m.date != none { ([作成日], m.date) },
    if m.author != none { ([作成者], m.author) },
  ).filter(x => x != none)
  if facts.len() > 0 {
    align(center, grid(
      columns: (30mm, 80mm),
      stroke: 0.5pt + ink,
      inset: (x: 4mm, y: 2.8mm),
      fill: (x, y) => if x == 0 { shade },
      align: (center + horizon, left + horizon),
      ..facts.map(((label, value)) => (
        text(font: m.fonts.heading, size: 9pt, weight: "bold", tracking: 0.12em, label),
        text(size: 10.5pt, value),
      )).flatten(),
    ))
  }

  v(1fr)
  if m.stamps.len() > 0 {
    control-table(m.stamps, m.fonts, 160mm, m.colors)
    v(10mm)
  }
  line(length: 100%, stroke: 0.4pt + hair)
  v(2.5mm)
  set text(size: 8.5pt, fill: mute)
  if m.company != none {
    ([©], m.copyright-year, m.company).filter(x => x != none).map(x => [#x]).join(h(0.3em))
  }
}
