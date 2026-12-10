// The caption of a figure in four styles, drawn the same in every design: the design supplies the
// sizes, spacing, alignment and colours of its own captions (`tokens`), the colour theme the
// colours (`colors`), and the profile the style (`[theme.caption] style`) and the position
// (`[theme.caption] position`). The number is `図 <chapter>-<n>`, per chapter; a figure without a
// title shows the number only.
//
//   label  the number in bold in the design's caption colour, then the title
//   plain  the number in bold and the title, both in ink
//   left   the label look, flush left whatever the design's alignment
//   strip  the caption in a tinted strip with an accent bar at its left
//
// `tokens`:
//   gap            space between the figure and its caption
//   number-gap     space between the number and the title
//   above, below   space around a figure
//   size           size of the caption
//   align          alignment of the caption (`center` or `left`)
//   justify        whether a caption of several lines is justified
//   number-color   colour of the number (the `label` and `strip` looks)
//   number-font    font of the number (none: the text's)
//   title-color    colour of the title
#import "../text-kit.typ": ltrim

#let caption-look(style: "label", position: "below", colors: none, accent: none, tokens: none, body) = {
  let t = tokens
  let ink = colors.ink
  let align-of = if style == "left" { left } else { t.align }
  let number-color = if style == "plain" { ink } else { t.number-color }
  let title-color = if style == "plain" { ink } else { t.title-color }
  set figure(gap: t.gap)
  set figure.caption(position: if position == "above" { top } else { bottom })
  show figure: set block(width: 100%, above: t.above, below: t.below)
  show figure.caption: it => {
    let number = [#it.supplement #context it.counter.display(it.numbering)]
    let inner = {
      set par(justify: t.justify)
      set align(align-of)
      set text(size: t.size, fill: title-color)
      if t.number-font != none {
        text(font: t.number-font, weight: "bold", fill: number-color, number)
      } else {
        text(weight: "bold", fill: number-color, number)
      }
      if it.body != [] {
        h(t.number-gap)
        ltrim(it.body)
      }
    }
    if style == "strip" {
      block(width: 100%, fill: colors.tint, stroke: (left: 2pt + accent), inset: (x: 3mm, y: 2mm), inner)
    } else {
      block(width: 100%, inner)
    }
  }
  body
}
