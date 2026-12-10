// Bullet and numbered lists in five styles, drawn the same in every design: the design supplies
// the indentation (`tokens`), the colour theme the colours (`colors`), and the profile the style
// (`[theme.list] style`). Every style has a marker for each of three levels, then repeats them,
// and a number form for each level of a numbered list: `1.`, `a.`, `i.` (`dash`: `1)`, `a)`, `i)`).
//
//   native  the design's own markers; this file draws nothing (the template sets them)
//   dot     muted bullets (• ◦ ▪), accent numbers
//   dash    en-dash markers in the accent colour, accent numbers with a bracket
//   square  accent squares (filled, hollow, small), bold accent numbers
//   plain   ink bullets, ink numbers
//
// `tokens`:
//   indent, body-indent   the indentation of a list and the space between a marker and its text
#let list-look(style: "native", colors: none, accent: none, tokens: none, body) = {
  if style == "native" { return body }
  let t = tokens
  let ink = colors.ink
  let mute = colors.mute
  let square(fill: none, stroke: none, size: 0.46em) = box(
    width: size,
    height: size,
    // The centre of the square is level with the centre of a bullet.
    baseline: size / 2 - 0.365em,
    fill: fill,
    stroke: stroke,
  )
  let markers = if style == "dot" {
    (text(fill: mute)[•], text(fill: mute)[◦], text(fill: mute)[▪])
  } else if style == "dash" {
    (text(fill: accent)[–], text(fill: accent)[–], text(fill: accent)[–])
  } else if style == "square" {
    (square(fill: accent), square(stroke: 0.7pt + accent), square(fill: accent, size: 0.3em))
  } else {
    (text(fill: ink)[•], text(fill: ink)[•], text(fill: ink)[•])
  }
  let forms = if style == "dash" { ("1)", "a)", "i)") } else { ("1.", "a.", "i.") }
  let number-color = if style == "plain" { ink } else { accent }
  let number-weight = if style == "square" { "bold" } else if style == "plain" { "regular" } else { "medium" }
  set list(marker: markers, indent: t.indent, body-indent: t.body-indent)
  set enum(
    full: true,
    numbering: (..n) => {
      let depth = n.pos().len()
      text(fill: number-color, weight: number-weight, numbering(forms.at(calc.rem(depth - 1, 3)), n.pos().last()))
    },
    indent: t.indent,
    body-indent: t.body-indent,
  )
  body
}
