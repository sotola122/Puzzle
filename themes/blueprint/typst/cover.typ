// cover: the owner's geometric-pattern cover (設計書表紙テンプレート),
// reworked. One layout for every theme; a theme only supplies the pattern.
//
// Layout on A4 (mm from the top left). The side margins are the content pages' 25.
//   patterns   top right and bottom left, sizes in the ratio `ratio` (7 : 3)
//   mark       confidential text at the top left, where every page has it
//   hero       centred on x = 105, from y = 141 down: the title, a short bar
//              and, below them, the logo. A title of the full width starts
//              just below the reach of the top right pattern at 7 : 3
//   facts      column x 70-185, bottom at 270: rule, 文書番号 / 作成日 / 作成者,
//              then the optional stamp boxes
//   footer     the same column, at the height of the content pages' footer:
//              hairline, the company at the left, the version at the right
// The two patterns leave a diagonal band from the top left to the bottom right
// free; everything else sits in it. The column starts further right when the
// bottom left pattern is drawn larger than at 7 : 3.

#import "cover-kit.typ": frame, inset, max-reach

#let ink = rgb("#222222")
#let ink-sub = rgb("#555555")
#let ink-label = rgb("#666666")
#let ink-stamp = rgb("#444444")
#let hair = rgb("#c9cdd3") // hairlines, on the content pages too

#let at(x, y, body) = place(top + left, dx: x, dy: y, body)

// The theme's pattern in one corner ("tr" or "bl"), reaching `lx` and `ly` mm
// along the two paper edges. `scale` shrinks the whole pattern, its elements
// included; the cover draws at 1. `style` is (theme, seed, accent, accent2).
#let corner-pattern(style, corner, lx, ly, scale: 1) = {
  import "cover-themes/" + style.theme + ".typ": pattern
  let seed = style.seed + if corner == "bl" { 1 } else { 0 }
  pattern(frame(corner, scale: scale), lx / scale, ly / scale, seed, (a: style.accent, b: style.accent2))
}

// The confidential mark: plain text, at the top left of every page.
#let mark(body, color, font) = text(font: font, size: 9pt, weight: "bold", tracking: 0.08em, fill: color, body)
// The band the mark is centred in, from the top of the page; the content pages'
// header row is the same band.
#let mark-band = (top: 12.5mm, height: 11mm)

// One line of type in a box of exactly `height`, so stacked gaps are exact.
#let line-box(height, body) = box(height: height, align(horizon, body))

// The title on one line at the largest size that fits `width`; if even the
// smallest does not fit, it wraps at its own spaces.
#let title-block(title, width) = context {
  let t(size, x) = text(size: size, weight: "bold", tracking: 0.06em, fill: ink, x)
  let size = (49.5pt, 44pt, 39pt, 34pt, 30pt, 26pt, 22pt).find(s => measure(t(s, title)).width <= width)
  if size != none {
    line-box(size * 1.2, t(size, title))
  } else {
    let pieces = title.split(regex("[ \u{3000}]+")).map(p => if measure(t(22pt, p)).width <= width { box(t(22pt, p)) } else { t(22pt, p) })
    // Lines 1.45em apart; the padding is what line-box leaves around a single line.
    pad(y: 0.235 * 22pt, box(width: width, par(justify: false, leading: 0.72 * 22pt, pieces.join(t(22pt, " ")))))
  }
}

// The stamp boxes, each `cell` wide.
#let stamps-table(labels, accent, cell) = grid(
  columns: (cell,) * labels.len(),
  rows: (5.3mm, 15.9mm),
  stroke: 0.75pt + ink-sub,
  fill: (x, y) => if y == 0 { accent.transparentize(94%) },
  align: center + horizon,
  ..labels.map(l => text(size: 9pt, tracking: 0.1em, fill: ink-stamp, l)),
  ..labels.map(_ => []),
)

#let cover(m) = {
  set text(font: m.fonts.body, fill: ink, cjk-latin-spacing: none)
  set par(justify: false)

  // Patterns: one extent shared by the two corners in the given ratio. A share
  // of 0 leaves that corner empty.
  let (major, minor) = m.ratio
  let extent(share) = (180 * share / (major + minor), 250 * share / (major + minor))
  for (corner, share) in (("tr", major), ("bl", minor)) {
    if share > 0 { corner-pattern(m, corner, ..extent(share)) }
  }

  // The facts and the footer form a column that ends at x = 185. It starts at
  // x = 70, or further right (up to 110) when the bottom left pattern is drawn
  // larger than at 7 : 3: 4 mm beyond where that pattern can reach at the
  // footer text, which comes down to 6 mm above the pattern's corner.
  let (lx, ly) = extent(minor)
  let col-x = calc.min(110, calc.max(70, if minor > 0 { inset + lx * (max-reach - 6 / ly) + 4 } else { 0 })) * 1mm
  let col-w = 185mm - col-x

  if m.confidential != none {
    at(25mm, mark-band.top, box(height: mark-band.height, align(horizon, mark(m.confidential, m.confidential-color, m.fonts.body))))
  }

  // Hero: the title, and the logo below it.
  let hero = stack(
    dir: ttb,
    title-block(m.title, 126mm),
    6mm,
    line(length: 10.6mm, stroke: 2.25pt + m.accent2),
    ..if m.logo != none { (10mm, image(m.logo, height: 16mm)) },
  )

  // Facts: one line each, only the ones that are set.
  let facts = (
    if m.doc-id != none { ([文書番号], text(tracking: 0.04em, m.doc-id)) },
    if m.date != none { ([作成日], m.date) },
    if m.author != none { ([作成者], m.author) },
  ).filter(x => x != none)
  let facts-block = if facts.len() > 0 {
    stack(
      dir: ttb,
      line(length: 100%, stroke: 0.75pt + ink),
      4.8mm,
      grid(
        columns: (auto, 1fr),
        column-gutter: 7mm,
        row-gutter: 2.4mm,
        ..facts.map(((label, value)) => (
          line-box(5.95mm, text(size: 9pt, tracking: 0.1em, fill: ink-label, label)),
          line-box(5.95mm, text(size: 11.25pt, value)),
        )).flatten(),
      ),
    )
  }
  // The stamp boxes, right-aligned below the facts: 15.9 mm wide, narrower
  // when more are asked for than the column holds.
  let stamps = if m.stamps.len() > 0 {
    align(right, stamps-table(m.stamps, m.accent, calc.min(15.9mm, col-w / m.stamps.len())))
  }

  // The hero and the facts share the band from the reach of the top right
  // pattern down to y = 270: the hero at its top, the facts at its bottom.
  // Contents too tall for the band push the facts down, not into the hero.
  at(0mm, 141mm, box(width: 210mm, height: 129mm, stack(
    dir: ttb,
    align(center, hero),
    8mm,
    1fr,
    pad(left: col-x, right: 25mm, stack(dir: ttb, spacing: 7.4mm, ..(facts-block, stamps).filter(x => x != none))),
  )))

  // Footer, laid out like the content pages' footer (hairline at y = 277, text
  // centred on 282.4) but only as wide as the column, because the bottom left
  // pattern holds the corner: the company at the left, and the version, as
  // written, at the right, where the content pages have the page number.
  let org = if m.company != none {
    text(size: 10pt, weight: "bold", tracking: 0.06em, m.company)
    if m.department != none { h(1em) + text(size: 9pt, tracking: 0.06em, fill: ink-sub, m.department) }
  }
  let version = if m.version != none { text(size: 9pt, tracking: 0.04em, fill: ink-sub, m.version) }
  if org != none or version != none {
    at(col-x, 277mm, line(length: col-w, stroke: 0.4pt + hair))
    at(col-x, 277.9mm, box(width: col-w, height: 9mm, align(horizon, grid(
      columns: (1fr, auto),
      column-gutter: 6mm,
      align: (left + horizon, right + horizon),
      org, version,
    ))))
  }
}
