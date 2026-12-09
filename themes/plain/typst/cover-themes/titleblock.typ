// The title block of the plain theme: the one fixed "cover" behind the cover theme name
// `titleblock`. It is not a page of its own; it opens the first page, and the contents and the
// body follow on the same page.
//
// The confidentiality mark, the title, a short accent bar, one line of facts (document number,
// version, date, author), one line for the company, and, when stamps are set, a small row of
// sign-off boxes. The logo, if any, sits at the right of the title.

#let ink = rgb("#1f2328")
#let mute = rgb("#59636e")
#let faint = rgb("#9aa4af")

#let title-block(m) = {
  set text(font: m.fonts.body, fill: ink, lang: "ja")
  set par(justify: false)

  if m.confidential != none {
    text(font: m.fonts.heading, size: 8.5pt, weight: "bold", tracking: 0.1em, fill: m.confidential-color, m.confidential)
    v(5mm)
  }
  grid(
    columns: (1fr, auto),
    column-gutter: 10mm,
    align: (left + top, right + top),
    par(leading: 0.4em, text(font: m.fonts.heading, size: 27pt, weight: "bold", m.title)),
    if m.logo != none { image(m.logo, height: 10mm) },
  )
  v(4.5mm)
  line(length: 12mm, stroke: 2.5pt + m.accent)
  v(5mm)

  let facts = (m.doc-id, m.version, m.date, m.author).filter(x => x != none)
  if facts.len() > 0 {
    text(size: 9.5pt, fill: mute, facts.join(h(2.5mm) + text(fill: faint)[/] + h(2.5mm)))
    linebreak()
  }
  let org = (m.company, m.department).filter(x => x != none)
  if org.len() > 0 {
    text(size: 9.5pt, fill: mute, org.join(h(2.5mm)))
  }

  if m.stamps.len() > 0 {
    v(6mm)
    grid(
      columns: (22mm,) * m.stamps.len(),
      column-gutter: 3mm,
      row-gutter: 1.5mm,
      ..m.stamps.map(l => text(size: 8pt, fill: mute, l)),
      ..m.stamps.map(_ => box(width: 22mm, height: 12mm, stroke: 0.5pt + faint)),
    )
  }
}
