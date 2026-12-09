#import "../cover-kit.typ": *

// ファセット・バンド (F1 of the original set): a jittered mesh of triangles with
// a thin line along its jagged lower edge and a few loose triangles below it.
// For a corner the band becomes a field that fills the corner triangle. The
// mesh rows run parallel to the paper edge, row 0 on it, and every row stops at
// a jittered point on the diagonal, so the jagged edge follows the diagonal
// (the original's columns would turn into slivers where the depth shrinks).
// Facets are about the original's size (25mm) in both corners. Colour and
// strength follow the distance from the corner, where they followed x in the
// original: main colour and stronger near the corner.
#let pattern(f, lx, ly, seed, pal) = {
  let side = 23 // facet side in mm (original quads: about 25 x 25, split in two)
  let h = side * calc.sqrt(3) / 2
  let zone = 9 // mm kept free outside the lower edge for the loose triangles
  let edge = 1 - zone / full-depth(lx, ly) // reach of the mean lower edge
  let wobble = calc.min(7, 0.06 * ly) // jitter of the lower edge in mm (original: +-25px)
  // Numbers are read from fixed slots: vertices 0.., triangles 500..
  let rnd = randoms(20261205 + seed, 1100)
  let end-x(y) = lx * (edge - y / ly)

  // Rows of vertices from the paper edge down to the last row that still has room.
  let last = calc.floor(ly * (edge - 0.5 * side / lx) / h)
  let rows = ()
  for r in range(last + 1) {
    let y0 = r * h
    let slot(k) = (r * 12 + k) * 2
    let y = if r == 0 { 0 } else { y0 + (rnd.at(slot(0) + 1) - 0.5) * 2 * 0.18 * h }
    let xe = end-x(y) + (rnd.at(slot(11)) - 0.5) * 2 * wobble
    let xs = (0,)
    let shift = if calc.odd(r) { side / 2 } else { 0 }
    let k = if calc.even(r) { 1 } else { 0 }
    while k * side + shift < xe - 0.55 * side {
      xs.push(k * side + shift)
      k += 1
    }
    let row = ()
    for (i, x) in xs.enumerate() {
      let jx = if x == 0 { 0 } else { (rnd.at(slot(i + 1)) - 0.5) * 2 * 0.22 * side }
      let jy = if r == 0 { 0 } else { (rnd.at(slot(i + 1) + 1) - 0.5) * 2 * 0.18 * h }
      row.push((x + jx, y0 + jy))
    }
    row.push((xe, y))
    rows.push(row)
  }
  // The edge closes on the vertical paper edge.
  rows.push(((0, edge * ly),))

  // Triangles between neighbouring rows: advance whichever side is behind.
  let count = 0
  for r in range(rows.len() - 1) {
    let (up, down) = (rows.at(r), rows.at(r + 1))
    let (a, b) = (0, 0)
    while a < up.len() - 1 or b < down.len() - 1 {
      let advance-up = if a == up.len() - 1 { false } else if b == down.len() - 1 { true } else {
        (a + 1) / (up.len() - 1) <= (b + 1) / (down.len() - 1)
      }
      let tri = if advance-up { (up.at(a), up.at(a + 1), down.at(b)) } else { (up.at(a), down.at(b), down.at(b + 1)) }
      if advance-up { a += 1 } else { b += 1 }
      let (cx, cy) = (tri.map(p => p.at(0)).sum() / 3, tri.map(p => p.at(1)).sum() / 3)
      let t = calc.max(0, calc.min(1, 1 - reach((cx, cy), lx, ly) / edge))
      let use-b = rnd.at(500 + count * 2) < 0.55 - 0.4 * t
      let v = calc.min(1, cy / (edge * ly))
      let alpha = (0.05 + 0.12 * (0.3 + 0.7 * t) * (0.55 + 0.45 * rnd.at(501 + count * 2))) * (1 - 0.25 * v)
      count += 1
      shape(f, tri, fill: tone(if use-b { pal.b } else { pal.a }, alpha))
    }
  }

  // The thin line along the jagged edge.
  trace(f, rows.map(row => row.last()), 0.26mm + tone(pal.a, 0.35))

  // Loose triangles just outside the edge, as in the original: the centre sits
  // at share `u` along the edge, `gap` mm beyond it; vertices are page offsets
  // in mm so they keep their pose on the page in both corners. The small
  // pattern keeps the two stronger ones.
  let loose = (
    (0.30, ((-3.2, 2.4), (7.4, -0.3), (3.2, 7.1)), "a", 0.08),
    (0.74, ((-2.9, -3.6), (6.6, 1.7), (-1.3, 6.1)), "b", 0.12),
    (0.50, ((0, -3.7), (3.2, 1.9), (-3.2, 1.9)), "b", 1),
  )
  let keep = if lx > 90 { (0, 1, 2) } else { (1, 2) }
  let len = calc.sqrt(1 / (lx * lx) + 1 / (ly * ly))
  for k in keep {
    let (u, offs, c, a) = loose.at(k)
    let gap = zone * 0.9
    let centre = (u * edge * lx + gap / (lx * len), (1 - u) * edge * ly + gap / (ly * len))
    shape(f, offs.map(o => (centre.at(0) + f.sx * o.at(0), centre.at(1) + f.sy * o.at(1))), fill: tone(pal.at(c), a))
  }
}
