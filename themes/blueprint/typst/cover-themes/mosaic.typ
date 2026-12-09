#import "../cover-kit.typ": *

// トライアングル・モザイク (F2 of the original set): a lattice of equilateral
// triangles that is dense at the corner and thins out towards the diagonal
// edge, with a few solid triangles. The rules and numbers are the original
// tool's, restated relative to the pattern's depth so they hold at any size.
#let pattern(f, lx, ly, seed, pal) = {
  let s = 13.76 // side of a triangle in mm (52px in the original)
  let h = s * calc.sqrt(3) / 2
  let full = full-depth(lx, ly)
  let rows = calc.ceil(ly / h)
  let cols = calc.ceil(2 * lx / s)
  let rnd = randoms(48271 + seed, rows * (cols + 1) * 3)

  // Solid triangles, placed as shares of the two edges: the second colour steps
  // towards the vertical edge, the main colour sits near the corner. They point
  // down on the page in both corners. The small pattern keeps two.
  let marks = if lx > 90 {
    ((0.42, 0.23, "b"), (0.25, 0.43, "b"), (0.09, 0.63, "b"), (0.20, 0.09, "a"))
  } else {
    ((0.30, 0.30, "b"), (0.14, 0.07, "a"))
  }
  let solid = (:)
  for (u, v, colour) in marks {
    let r = int(v * ly / h)
    let k = int(u * lx / (s / 2))
    if calc.even(k + r) != (f.sy < 0) { k += 1 }
    solid.insert(str(r) + "," + str(k), colour)
  }

  let n = 0
  for r in range(rows) {
    for k in range(cols + 1) {
      let (roll, shade, pick) = (rnd.at(n), rnd.at(n + 1), rnd.at(n + 2))
      n += 3
      let (x, y) = (k * s / 2, r * h)
      let up = calc.even(k + r)
      let d = depth((x + s / 2, if up { y + 2 * h / 3 } else { y + h / 3 }), lx, ly)
      if d <= 0 { continue }
      let tri = if up { ((x, y + h), (x + s / 2, y), (x + s, y + h)) } else { ((x, y), (x + s, y), (x + s / 2, y + h)) }
      let key = str(r) + "," + str(k)
      if key in solid {
        shape(f, tri, fill: tone(pal.at(solid.at(key)), 0.85))
        continue
      }
      let presence = calc.min(1, d / (0.52 * full))
      if roll > presence * 0.9 { continue }
      let a = 0.04 + 0.13 * calc.min(1, d / (0.95 * full)) * (0.45 + 0.55 * shade)
      shape(f, tri, fill: tone(if pick < 0.3 { pal.b } else { pal.a }, a))
    }
  }
}
