// Alerts (`> [!NOTE]`, `[!TIP]`, `[!IMPORTANT]`, `[!WARNING]`, `[!CAUTION]`) in seven styles, drawn
// the same in every design: the design supplies the sizes, spacing, labels and the way a kind gets
// its colour (`tokens`), the colour theme supplies the colours (`colors`), and the profile picks the
// style (`[theme.alert] style`).
//
//   bar      a rule at the left, an icon and a label in the colour of the kind, no box
//   box      a thin border; the kinds also differ by the border (solid, dashed, heavy, double)
//   strip    a box in the colour of the kind with a solid label strip across the top
//   tint     a faint tint with a bar at the left
//   tab      a box in ink with the label in a tab at its top left
//   card     rounded, hairline border, a solid label band, the body below
//   minimal  an icon and a bold label in front of the text, no box
//
// A style never changes the text: every one keeps the icon and the label of the kind, the custom
// title, and the page rule: an alert shorter than `keep-together` stays on one page and moves to
// the next page whole when it does not fit, a longer one flows across pages and its label stays
// with the first lines of the body.
//
// `template` calls `alert-setup`; the body calls `alert`.
#import "../text-kit.typ": ltrim

#let config = state("puzzle-alert-config", none)

// `tokens`:
//   tone             how a kind gets its colour: "kind" (the palette's colour of the kind),
//                    "kind-accent" (the same, but a note follows the accent), "ink" or "accent"
//                    (every kind in that colour; the icon and the label tell them apart)
//   labels           the label of each kind, a dictionary
//   upper            set the label in capitals
//   above, below     space around an alert (none: the spacing of paragraphs)
//   label-size       size of the label, `label-tracking` its letter spacing, `label-font` its
//                    font (none: the text font)
//   icon-size        height of the icon, `icon-gap` the space after it
//   label-gap        space between the label and the body, where the label has its own line
//   body-size        size of the body text (none: the text around)
//   justify          whether the body is justified (false sets it ragged)
#let alert-setup(style, colors, tokens) = config.update((style: style, colors: colors, tokens: tokens))

// An alert shorter than this stays on one page.
#let keep-together = 100mm

// The colour of a kind.
#let tone-color(c, kind, tone) = {
  if tone == "ink" {
    c.ink
  } else if tone == "accent" {
    c.accent
  } else if tone == "kind-accent" and kind == "note" {
    c.accent
  } else {
    c.at("alert-" + kind)
  }
}

// The icon of a kind: `icons/alert-<kind>.svg` of the theme, drawn with `fill="currentColor"`;
// the colour replaces it.
#let icon(kind, color, size) = {
  let svg = read("../../icons/alert-" + kind + ".svg").replace("currentColor", color.to-hex())
  box(height: size, baseline: 0.2em, image(bytes(svg), format: "svg", height: size))
}

// The borders of the `box` style: the kinds differ by the border as well as by the colour.
#let box-stroke(kind, color) = {
  if kind == "tip" {
    (paint: color, thickness: 0.6pt, dash: "dashed")
  } else if kind == "note" {
    0.6pt + color
  } else {
    1.3pt + color
  }
}


#let alert-body(kind, title, body) = layout(size => context {
  let cfg = config.get()
  let c = cfg.colors
  let t = cfg.tokens
  let color = tone-color(c, kind, t.tone)
  let label = if title != none { title } else { t.labels.at(kind) }
  let label = if t.upper { upper(label) } else { label }

  // The icon and the label, in `fill`.
  let tag(fill) = text(size: t.label-size, weight: "bold", tracking: t.label-tracking, fill: fill, {
    set text(font: t.label-font) if t.label-font != none
    icon(kind, fill, t.icon-size)
    h(t.icon-gap)
    label
  })
  // The body in the size and alignment of the design.
  let text-of(content) = {
    set text(size: t.body-size) if t.body-size != none
    set par(justify: false) if not t.justify
    ltrim(content)
  }
  // The label on a line of its own, kept with the body.
  let heading(fill) = block(below: t.label-gap, sticky: true, tag(fill))
  let tall(inner-width, extra, content) = measure(width: inner-width, content).height + extra > keep-together
  let style = cfg.style

  if style == "bar" {
    let content = {
      heading(color)
      text-of(body)
    }
    block(
      width: 100%,
      breakable: tall(size.width - 4mm, 2mm, content),
      inset: (left: 4mm, y: 1mm),
      stroke: (left: 1.5pt + color),
      content,
    )
  } else if style == "box" {
    let inset = (x: 3.5mm, y: 2.8mm)
    let double = kind == "caution"
    let content = {
      set text(size: t.body-size) if t.body-size != none
      set par(justify: false) if not t.justify
      heading(color)
      ltrim(body)
    }
    let breakable = tall(size.width - 2 * inset.x - if double { 1.8mm } else { 0mm }, 2 * inset.y, content)
    let frame = block(
      width: 100%,
      breakable: breakable,
      inset: inset,
      stroke: box-stroke(kind, color),
      fill: if kind == "warning" or kind == "caution" { c.surface.lighten(55%) },
      content,
    )
    block(
      width: 100%,
      breakable: breakable,
      ..if double { (inset: 0.9mm, stroke: 0.5pt + color) },
      frame,
    )
  } else if style == "strip" {
    let content = {
      block(width: 100%, fill: color, inset: (x: 2.5mm, y: 1.4mm), sticky: true, tag(white))
      block(inset: (x: 2.5mm, y: 2mm), text-of(body))
    }
    block(
      width: 100%,
      breakable: tall(size.width, 1.2pt, content),
      stroke: 0.6pt + color,
      content,
    )
  } else if style == "tint" {
    let content = {
      heading(color)
      text-of(body)
    }
    block(
      width: 100%,
      breakable: tall(size.width - 9mm, 6.4mm, content),
      fill: c.tint,
      inset: (left: 5mm, right: 4mm, y: 3.2mm),
      stroke: (left: 3pt + color),
      content,
    )
  } else if style == "tab" {
    let content = {
      // The tab sits on the box: its bottom edge on the box's top border, its left edge flush.
      block(
        below: 0pt,
        stroke: (top: 0.7pt + color, left: 0.7pt + color, right: 0.7pt + color),
        fill: c.surface,
        inset: (x: 3mm, y: 1.3mm),
        sticky: true,
        tag(color),
      )
      block(above: 0pt, width: 100%, stroke: 0.7pt + color, inset: (x: 3.5mm, y: 2.6mm), text-of(body))
    }
    block(
      width: 100%,
      breakable: tall(size.width, 1.4pt, content),
      content,
    )
  } else if style == "card" {
    let content = {
      // The band sits directly on the body.
      block(below: 0pt, width: 100%, fill: color, inset: (x: 3.5mm, y: 1.6mm), radius: (top: 2mm), sticky: true, tag(white))
      block(above: 0pt, width: 100%, inset: (x: 3.5mm, y: 2.2mm), text-of(body))
    }
    block(
      width: 100%,
      breakable: tall(size.width, 1.2pt, content),
      radius: 2mm,
      stroke: 0.6pt + c.rule,
      content,
    )
  } else {
    // minimal: the label runs into the first line of the body.
    let content = {
      tag(color)
      h(t.icon-gap * 2)
      text-of(body)
    }
    block(
      width: 100%,
      breakable: tall(size.width, 0mm, content),
      content,
    )
  }
})
// The space around an alert belongs to an outer block: the blocks inside `layout` get no spacing
// of their own. A design that leaves `above`/`below` as `none` keeps the spacing of its paragraphs.
#let alert(kind: "note", title: none, body) = context {
  let spacing = config.get().tokens
  block(
    width: 100%,
    breakable: true,
    ..if spacing.above != none { (above: spacing.above) },
    ..if spacing.below != none { (below: spacing.below) },
    alert-body(kind, title, body),
  )
}
