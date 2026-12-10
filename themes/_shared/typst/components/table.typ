// Tables in four styles, drawn the same in every design: the design supplies the sizes and
// spacing (`tokens`), the colour theme the colours (`colors`), and the profile the style
// (`[theme.table] style`). The column widths, the directives of `<!-- pdf-table: ... -->`
// (compact, keep together, landscape) and the way a table breaks over pages do not depend on the
// style.
//
//   rule   a heavy rule above and below, a medium one under the header, hairlines between rows
//   grid   a full grid, a light shade behind the header row
//   zebra  a header row in the accent colour, hairlines, a stripe on every other row
//   band   a header row in ink with white text, hairlines between rows
//
// `template` calls `table-look` for everything after it (the revision history included);
// the body calls `table-block`.
#import "../text-kit.typ": soft-break-points, soft-breaks

#let config = state("puzzle-table-config", none)

// `tokens`:
//   inset            (x:, y:) padding of a cell; `compact-inset` the same for a compact table
//                    (none: unchanged)
//   size, leading    text size and line spacing in a table; `compact-size` the size of a compact table
//   above, below     space around a table
//   header-font      font of the header row (none: the text font)
#let table-look(style: "rule", colors: none, tokens: none, body) = {
  let ink = colors.ink
  let t = tokens
  config.update((flush: style == "rule", tokens: t))

  // What every style shares: the text of a table, and the space and the break points around it.
  let common(inner) = {
    show table.cell.where(y: 0): set text(font: t.header-font) if t.header-font != none
    show table: set text(size: t.size)
    show table: set par(justify: false, leading: t.leading)
    show table: it => block(above: t.above, below: t.below, {
      set block(spacing: 0pt)
      show soft-break-points: soft-breaks
      it
      // Only `rule` closes the table with a rule.
      if style == "rule" { line(length: 100%, stroke: 1pt + ink) }
    })
    inner
  }

  if style == "rule" {
    set table(
      stroke: (x, y) => (top: if y == 0 { 1pt + ink } else { 0.4pt + colors.rule }),
      inset: (x, y) => (left: if x == 0 { 2pt } else { t.inset.x }, right: t.inset.x, y: t.inset.y),
    )
    set table.hline(stroke: 0.6pt + ink)
    show table.cell.where(y: 0): set text(weight: "bold")
    common(body)
  } else if style == "grid" {
    set table(
      stroke: 0.5pt + ink,
      inset: (x: t.inset.x, y: t.inset.y),
      fill: (x, y) => if y == 0 { colors.surface },
    )
    set table.hline(stroke: 0.5pt + ink)
    show table.cell.where(y: 0): set text(weight: "bold")
    common(body)
  } else if style == "zebra" {
    set table(
      stroke: (x, y) => (bottom: 0.4pt + colors.rule, top: if y == 0 { 0.8pt + colors.accent }),
      inset: (x: t.inset.x, y: t.inset.y),
      fill: (x, y) => if y == 0 { colors.accent } else if calc.odd(y) { colors.surface },
    )
    show table.cell.where(y: 0): set text(fill: white, weight: "bold")
    common(body)
  } else {
    set table(
      stroke: (x, y) => (bottom: 0.4pt + colors.rule),
      inset: (x: t.inset.x, y: t.inset.y),
      fill: (x, y) => if y == 0 { ink },
    )
    show table.cell.where(y: 0): set text(fill: white, weight: "bold")
    common(body)
  }
}

// A table with the directives of `<!-- pdf-table: ... -->`.
#let table-block(compact: false, keep: false, landscape: false, body) = {
  let inner = if compact {
    context {
      let cfg = config.get()
      let t = cfg.tokens
      let inset = t.compact-inset
      show table: set text(size: t.compact-size)
      show table: set table(inset: (x, y) => (
        left: if cfg.flush and x == 0 { 2pt } else { inset.x },
        right: inset.x,
        y: inset.y,
      )) if inset != none
      body
    }
  } else { body }
  let inner = if keep { block(breakable: false, inner) } else { inner }
  if landscape { page(flipped: true, inner) } else { inner }
}
