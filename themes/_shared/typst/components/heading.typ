// Chapter and section headings in eight styles, drawn the same in every design: the design
// supplies the sizes and spacing (`tokens`), the colour theme the colours (`colors`), and the
// profile the style (`[theme.heading] style`) and whether a chapter starts a page
// (`[theme.heading] chapter-break`).
//
//   rule       a heavy rule under the chapter title, a hairline under a section title, accent numbers
//   underline  a thin rule under the chapter title, a hairline under a section title, numbers in ink
//   panel      the chapter title in a tinted panel with an accent bar at its left, an accent rule
//              under a section title
//   number     a large chapter number over a short rule and the title; the numbers of sections hang
//              in the margin beside a thin rule
//   chapter    第N章 over the chapter title between two rules, a bar at the left of a section title
//   block      the chapter title in a solid accent block with white text, accent section titles
//   side       an accent bar at the left of every heading, thinner at each level
//   plain      size and weight only
//
// Every style keeps a heading with the paragraph after it (`sticky`), numbers by
// `[numbering] depth`, and the outline, the bookmarks and the running header that read the
// headings; a style changes only how a heading is drawn. A heading that is not part of the
// contents (the title of the contents and of the revision history) always starts a page.
//
// `tokens` (levels are numbered from 1, the chapter):
//   sizes         the size of the title at each level (five lengths)
//   above, below  the space around a heading at each level (five lengths; `above` at level 1 is
//                 `chapter-top` when a chapter starts a page and `chapter-gap` when it does not)
//   gap           the space between a number and its title at each level
//   number-max    the deepest level that carries a number
//   muted-from    the first level whose title is muted (and has no number); 9 for none
//   leading       the line spacing inside a heading
//   margin-left   the left margin of the page, which decides whether section numbers can hang
//   font          the font of headings

// The width of the column of a chapter's number in a table of contents: `base`, or wider when the
// number is read 第N章.
#let chapter-prefix-width(style, base) = if style == "chapter" { calc.max(base, 14mm) } else { base }

#let heading-look(
  style: "rule",
  chapter-break: true,
  number-depth: 4,
  colors: none,
  accent: none,
  tokens: none,
  body,
) = {
  let t = tokens
  let ink = colors.ink
  let mute = colors.mute
  let hair = colors.rule
  let size(l) = t.sizes.at(l - 1)
  let above(l) = if l == 1 { if chapter-break { t.chapter-top } else { t.chapter-gap } } else { t.above.at(l - 1) }
  let below(l) = t.below.at(l - 1)
  let limit = calc.min(number-depth, t.number-max)
  let numbered(it) = it.numbering != none and it.level <= limit
  let muted(it) = it.level >= t.muted-from
  // The colour of a number: the accent, or the ink of the title.
  let number-color = if style in ("underline", "chapter", "plain") { ink } else { accent }

  // A chapter reads 第N章 in the `chapter` style (from three boxes, so that no space is put
  // between 第, the digits and 章: a box is not text, so the CJK-Latin spacing does not reach it).
  let chapter-number(n) = box("第") + box(str(n)) + box("章")
  set heading(numbering: if number-depth > 0 {
    (..n) => if n.pos().len() <= number-depth {
      if style == "chapter" and n.pos().len() == 1 { chapter-number(n.pos().first()) } else { numbering("1.1", ..n) }
    }
  } else { none })

  show heading: set text(font: t.font, weight: "bold")
  show heading: set par(justify: false, leading: t.leading)

  // The number of a heading at the place of the heading, in `color`.
  let number(color) = context text(fill: color, counter(heading).display("1.1"))
  // `number`, a gap, then the title; a muted level has no number.
  let line-of(it, color: number-color, fill: none) = {
    if numbered(it) and not muted(it) {
      number(color)
      h(t.gap.at(it.level - 1))
    }
    if fill != none { text(fill: fill, it.body) } else { it.body }
  }
  let title-fill(it) = if muted(it) { mute } else { none }

  // The frame every level has: the space around, and sticking to the next paragraph.
  let frame(it, inner, ..args) = block(
    width: 100%,
    above: above(it.level),
    below: below(it.level),
    sticky: true,
    ..args,
    inner,
  )

  // Levels below the ones a style decorates are drawn alike: size, number, title.
  let plain-level(it, color: number-color) = frame(it, {
    set text(size: size(it.level))
    line-of(it, color: color, fill: title-fill(it))
  })

  // The chapter-number box of `number`: the number over a short rule over the title.
  let opener(it) = frame(it, {
    if numbered(it) {
      text(size: 64pt, weight: "bold", fill: accent, tracking: -0.02em, context counter(heading).display("01"))
    }
    v(-2mm)
    line(length: 18mm, stroke: 2.5pt + ink)
    v(3mm)
    text(size: size(1), weight: "bold", it.body)
  })

  // A section title of `number`: the number hangs in the margin beside a thin rule; where the
  // margin is too narrow for that, it stands before the title with the rule between them.
  let hang-room = t.margin-left >= 24mm
  let hung(it) = frame(it, {
    let s = size(it.level)
    if numbered(it) and hang-room {
      place(left, dx: -(t.margin-left - 8mm), box(width: t.margin-left - 13mm, align(right, text(size: s * 0.95, weight: "bold", fill: accent, context counter(heading).display("1.1")))))
      place(left, dx: -3.5mm, dy: 0.1em, line(angle: 90deg, length: s * 1.15, stroke: 0.6pt + accent))
      text(size: s, weight: "bold", it.body)
    } else if numbered(it) {
      text(size: s, weight: "bold", {
        number(accent)
        h(2.5mm)
        box(height: s * 0.95, line(angle: 90deg, length: s * 0.95, stroke: 0.6pt + accent))
        h(2.5mm)
        it.body
      })
    } else {
      text(size: s, weight: "bold", it.body)
    }
  })

  show heading: it => {
    let l = it.level
    if l == 1 {
      // A title of the front matter (outlined: false) always opens a page.
      if chapter-break or not it.outlined { pagebreak(weak: true) }
      counter(figure.where(kind: image)).update(0)
    }
    if style == "rule" {
      if l == 1 {
        frame(it, { set text(size: size(1)); line-of(it) }, stroke: (bottom: 1.2pt + ink), inset: (bottom: 4mm))
      } else if l == 2 {
        frame(it, { set text(size: size(2)); line-of(it) }, stroke: (bottom: 0.4pt + hair), inset: (bottom: 2.5mm))
      } else { plain-level(it) }
    } else if style == "underline" {
      if l == 1 {
        frame(it, { set text(size: size(1)); line-of(it) }, stroke: (bottom: 0.7pt + ink), inset: (bottom: 3mm))
      } else if l == 2 {
        frame(it, { set text(size: size(2)); line-of(it) }, stroke: (bottom: 0.3pt + hair), inset: (bottom: 2mm))
      } else { plain-level(it) }
    } else if style == "panel" {
      if l == 1 {
        block(width: 100%, above: above(1), below: below(1), sticky: true, {
          block(width: 100%, fill: colors.tint, stroke: (left: 3pt + accent), inset: (x: 3mm, y: 2mm), text(size: size(1), weight: "bold", line-of(it)))
        })
      } else if l == 2 {
        frame(it, { set text(size: size(2)); line-of(it) }, stroke: (bottom: 0.5pt + accent), inset: (bottom: 1.2mm))
      } else { plain-level(it) }
    } else if style == "number" {
      if l == 1 { opener(it) } else if l <= 3 { hung(it) } else { plain-level(it) }
    } else if style == "chapter" {
      if l == 1 {
        frame(it, {
          if numbered(it) {
            text(size: 10.5pt, weight: "regular", context chapter-number(counter(heading).at(it.location()).first()))
            linebreak()
          }
          text(size: size(1), it.body)
        }, stroke: (top: 1.4pt + ink, bottom: 0.4pt + ink), inset: (y: 4mm))
      } else if l == 2 {
        frame(it, { set text(size: size(2)); line-of(it) }, stroke: (left: 2.5pt + ink), inset: (left: 3mm))
      } else { plain-level(it) }
    } else if style == "block" {
      if l == 1 {
        block(width: 100%, above: above(1), below: below(1), sticky: true, {
          block(width: 100%, fill: accent, inset: (x: 4mm, y: 3mm), {
            set text(size: size(1), fill: white)
            line-of(it, color: white)
          })
        })
      } else if l == 2 {
        frame(it, { set text(size: size(2), fill: accent); line-of(it, color: accent) })
      } else { plain-level(it) }
    } else if style == "side" {
      let bar = (4pt, 3pt, 2pt, 1.5pt, 1pt).at(l - 1)
      frame(it, { set text(size: size(l)); line-of(it, fill: title-fill(it)) }, stroke: (left: bar + accent), inset: (left: size(l) * 0.6))
    } else {
      plain-level(it)
    }
  }

  body
}
