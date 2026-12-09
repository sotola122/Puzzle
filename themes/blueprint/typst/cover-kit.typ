// pattern kit for the cover themes in cover-themes/.
//
// A theme is cover-themes/<name>.typ and exports
//   pattern(f, lx, ly, seed, pal)
// which draws one corner pattern with the helpers below. It works in corner
// space: the origin is the pattern's corner (the page corner moved in by
// `inset`), x runs along the horizontal edge into the page and y along the
// vertical edge into the page, in millimetres as plain numbers. `f` maps corner
// space to the page, `lx` and `ly` are how far the pattern may reach along the
// two edges, `seed` varies the arrangement, and `pal` is (a: main colour,
// b: second colour).
//
// The cover draws every theme twice: at the top right, and smaller at the
// bottom left. The bottom left is the same corner space turned by 180 degrees,
// so a theme that must stay upright (cubes) checks `f.sy`.
//
// The content pages draw the theme once more, reduced. The frame carries that
// scale and the helpers apply it to every length a theme hands them, so a theme
// always works at full size and never sees the scale.

#let page-w = 210
#let page-h = 297
// Patterns stay this far inside the paper edge, for printers that cannot print to the edge.
#let inset = 6.3
// A theme keeps every shape within this reach (see `reach` below): a little
// past the pattern's diagonal edge and no further, so that the cover knows
// where text is safe.
#let max-reach = 1.05

#let frame(corner, scale: 1) = (
  ..if corner == "tr" {
    (ox: page-w - inset, oy: inset, sx: -1, sy: 1)
  } else {
    (ox: inset, oy: page-h - inset, sx: 1, sy: -1)
  },
  k: scale,
)
#let to-page(f, p) = ((f.ox + f.sx * f.k * p.at(0)) * 1mm, (f.oy + f.sy * f.k * p.at(1)) * 1mm)

// Colour `c` at opacity `a` (0 to 1).
#let tone(c, a) = c.transparentize((1 - a) * 100%)

// A line weight at the frame's scale. Lines shrink by the square root of the
// scale, less than the shapes do, so a reduced pattern keeps lines that print.
#let pen(f, s) = if s == none or f.k == 1 { s } else {
  let s = stroke(s)
  stroke(
    paint: s.paint,
    thickness: if s.thickness == auto { 1pt } else { s.thickness } * calc.sqrt(f.k),
    cap: s.cap,
    join: s.join,
    dash: s.dash,
    miter-limit: s.miter-limit,
  )
}

// Drawing in corner space.
#let shape(f, pts, fill: none, stroke: none) = place(polygon(fill: fill, stroke: pen(f, stroke), ..pts.map(p => to-page(f, p))))
#let seg(f, p, q, stroke) = place(line(start: to-page(f, p), end: to-page(f, q), stroke: pen(f, stroke)))
// An open line through `pts`.
#let trace(f, pts, stroke) = {
  let (first, ..rest) = pts.map(p => to-page(f, p))
  place(curve(stroke: pen(f, stroke), curve.move(first), ..rest.map(p => curve.line(p))))
}
#let disc(f, c, r, fill: none, stroke: none) = {
  let (x, y) = to-page(f, c)
  let r = r * f.k * 1mm
  place(dx: x - r, dy: y - r, circle(radius: r, fill: fill, stroke: pen(f, stroke)))
}
// Points of an arc around `c` from angle a0 to a1 (degrees), for shapes with a round side.
#let arc(c, r, a0, a1, steps: 18) = range(steps + 1).map(i => {
  let a = (a0 + (a1 - a0) * i / steps) * 1deg
  (c.at(0) + r * calc.cos(a), c.at(1) + r * calc.sin(a))
})
// Diagonal hatching inside `pts`: lines `pitch` mm apart, rising to the right on
// the page when `rising` is true and falling otherwise.
#let hatch(f, pts, color, pitch: 1.85, weight: 0.26, rising: true) = {
  let d = pitch * f.k * calc.sqrt(2) * 1mm
  let stroke = (paint: color, thickness: weight * calc.sqrt(f.k) * 1mm, cap: "square")
  shape(f, pts, fill: tiling(size: (d, d), place(line(
    start: if rising { (0mm, d) } else { (0mm, 0mm) },
    end: if rising { (d, 0mm) } else { (d, d) },
    stroke: stroke,
  ))))
}

// `n` reproducible numbers in [0, 1) from `seed`: the generator of the original
// pattern tool (Park-Miller), so a theme can keep the original's arrangement rules.
#let randoms(seed, n) = {
  let s = calc.rem(calc.abs(seed), 2147483646) + 1
  let out = ()
  for _ in range(n) {
    s = calc.rem(s * 16807, 2147483647)
    out.push((s - 1) / 2147483646)
  }
  out
}

// How far a point is from the corner, as a share of the pattern: 0 at the
// corner, 1 on the pattern's diagonal edge, more beyond it.
#let reach(p, lx, ly) = p.at(0) / lx + p.at(1) / ly
// The pattern's depth in mm: from its diagonal edge to the corner.
#let full-depth(lx, ly) = lx * ly / calc.sqrt(lx * lx + ly * ly)
// Distance in mm from the diagonal edge into the pattern; negative outside.
#let depth(p, lx, ly) = (1 - reach(p, lx, ly)) * full-depth(lx, ly)
