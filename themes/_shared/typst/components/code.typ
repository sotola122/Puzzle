// Code blocks in six styles, drawn the same in every design: the design supplies the sizes and
// spacing (`tokens`), the colour theme the colours (`colors`, and `dark` for the dark style), and the
// profile the style (`[theme.code] style`) with `line-numbers` and `language-label`.
//
//   box      a light fill with a hairline border
//   bar      a light fill with a bar in the accent colour at the left
//   soft     a light fill, no border
//   plain    no fill, a rule above and below
//   header   a header strip with the name of the language above the light fill
//   dark     light text on a dark ground, in syntax colours made to read on it
//
// `line-numbers` numbers every line; `language-label` puts the name of the language (when the block
// has one) on the top edge at the right. Inline code is the design's own.
//
// `template` shows every block of code through `code-look`; the colours of the syntax come from the
// highlight theme, `/theme/highlight.tmTheme` or `/theme/highlight-dark.tmTheme`.

// `tokens`:
//   font             font of the code
//   size             size of the code in a block
//   inset            (x:, y:) padding of a block
//   radius           corner radius of a block
//   edge             the colour of the border: "rule" (the hairline colour) or "ink"
//   above, below     space around a block
//
// `dark` is (ground:, text:, faint:, rule:), used by the dark style only.
#let code-look(style: "box", line-numbers: false, language-label: false, colors: none, tokens: none, dark: none, body) = {
  let t = tokens
  let dark-style = style == "dark"
  let theme = if dark-style { "/theme/highlight-dark.tmTheme" } else { "/theme/highlight.tmTheme" }
  let faint = if dark-style { dark.faint } else { colors.faint }
  let edge = if t.edge == "ink" { colors.ink } else { colors.rule }
  let rule = 0.6pt + edge

  set raw(theme: theme)
  show raw: set text(font: t.font)
  show raw.where(block: true): set text(size: t.size)
  show raw.where(block: true): it => {
    // A token with no break point (a long string, a hash) is cut at the frame: after every 32
    // characters there is a zero-width break, which a line takes only when it is full.
    show regex("[^ \t]{32,}"): m => m.text.clusters().chunks(32).map(c => c.join()).join(box(width: 0pt))
    let lines = if line-numbers {
      // Each line is a number column and a code column, so that a wrapped line continues under
      // the start of its code and never enters the number column. The distance between two
      // lines is the leading of the code, less the height a row has beyond its text.
      show raw.line: l => context {
        block(above: 0pt, below: par.leading - 0.69em, grid(
          columns: (1.6em, 1fr),
          column-gutter: 1.2em,
          align(right, text(size: 7.5pt, fill: faint, str(l.number))),
          // An empty line keeps the height of a line of code.
          [#box(width: 0pt, hide[0])#l.body],
        ))
      }
      it
    } else { it }
    let has-lang = it.lang != none and it.lang != ""
    // The name of the language, a small tab on the top edge at the right.
    let label = if language-label and has-lang and style != "header" {
      let tab-fill = if dark-style { dark.ground } else { colors.surface }
      let tab-edge = if dark-style { dark.rule } else { edge }
      let tab-text = if dark-style { dark.faint } else { colors.mute }
      place(top + right, dx: -2mm, dy: -1.7mm, box(
        fill: tab-fill,
        stroke: 0.5pt + tab-edge,
        radius: 1pt,
        inset: (x: 1.6mm, y: 0.7mm),
        text(font: t.font, size: 6.5pt, weight: "bold", fill: tab-text, it.lang),
      ))
    }
    let frame = block.with(width: 100%, breakable: true, above: t.above, below: t.below)
    if style == "box" {
      frame(inset: t.inset, fill: colors.code, stroke: rule, radius: t.radius, { label; lines })
    } else if style == "bar" {
      frame(inset: t.inset, fill: colors.code, stroke: (left: 2pt + colors.accent), radius: t.radius, { label; lines })
    } else if style == "soft" {
      frame(inset: t.inset, fill: colors.code, radius: t.radius, { label; lines })
    } else if style == "plain" {
      frame(inset: t.inset, stroke: (top: rule, bottom: rule), { label; lines })
    } else if style == "header" {
      frame(stroke: rule, radius: t.radius, {
        // The strip sits directly on the code.
        if has-lang {
          block(
            below: 0pt,
            width: 100%,
            fill: colors.surface,
            inset: (x: t.inset.x, y: 1.2mm),
            stroke: (bottom: rule),
            radius: (top: t.radius),
            sticky: true,
            text(font: t.font, size: 7.5pt, weight: "bold", tracking: 0.04em, fill: colors.mute, it.lang),
          )
        }
        block(above: 0pt, width: 100%, inset: t.inset, fill: colors.code, radius: (bottom: t.radius), lines)
      })
    } else {
      set text(fill: dark.text)
      frame(inset: t.inset, fill: dark.ground, radius: t.radius, { label; lines })
    }
  }
  body
}
