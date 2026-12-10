// Block quotes in five styles, drawn the same in every design: the colour theme supplies the
// colours (`colors`) and the profile the style (`[theme.quote] style`). A quote is a plain
// `> ...` block; an alert (`> [!NOTE]`) is drawn by components/alert.typ.
//
//   native  the design's own: Typst's block quote, indented on both sides (the HTML sets a muted
//           left rule); this file draws nothing
//   bar     a left rule in the accent colour, muted text
//   indent  indented on both sides, muted text, no rule
//   mark    a large opening quotation mark in the accent colour, muted text
//   box     a faint fill with a hairline border
//
// A quote inside a quote is drawn again inside the first: the bars, the indentation and the
// boxes nest.
#let quote-look(style: "native", colors: none, accent: none, font: none, body) = {
  if style == "native" { return body }
  let mute = colors.mute
  show quote.where(block: true): it => {
    if style == "bar" {
      block(width: 100%, inset: (left: 4mm), stroke: (left: 1.5pt + accent), text(fill: mute, it.body))
    } else if style == "indent" {
      block(width: 100%, inset: (x: 8mm), text(fill: mute, it.body))
    } else if style == "mark" {
      block(width: 100%, inset: (left: 10mm), {
        place(top + left, dx: -10mm, dy: -1.5mm, text(font: font, size: 34pt, weight: "bold", fill: accent)[“])
        text(fill: mute, it.body)
      })
    } else {
      block(width: 100%, fill: colors.surface, stroke: 0.5pt + colors.rule, inset: (x: 3.5mm, y: 2.8mm), it.body)
    }
  }
  body
}
