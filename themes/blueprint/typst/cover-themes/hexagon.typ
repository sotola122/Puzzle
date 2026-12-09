#import "../cover-kit.typ": *

// ヘキサゴン (F3 of the original set): pointy-top hexagon tiles on a lattice,
// each drawn smaller than its cell so neighbours do not touch. Per cell 45%
// pale fill, 30% outline only, the rest empty, plus a few solid accents.
// For the corners the lattice starts at the corner with the first hexagons
// against both edges, and the original's falloff from the page edge is restated
// as the depth from the pattern's diagonal edge: presence is full near the
// corner, thins out towards the edge, and a hexagon is dropped as soon as any
// of its corners would pass reach 1.05. Lattice, hexagon size, shares and the
// fill opacity rule are the original's.
#let pattern(f, lx, ly, seed, pal) = {
  let big = 8.47 // lattice radius (32px)
  let r = 7.67 // radius of the drawn hexagon (29px)
  let step = big * calc.sqrt(3)
  let half = r * calc.sqrt(3) / 2
  let rowh = 1.5 * big
  let (x0, y0) = (half, r)
  let full = full-depth(lx, ly)
  let rows = calc.ceil(ly / rowh) + 1
  let cols = calc.ceil(lx / step) + 1

  // How far a hexagon of radius r reaches towards the diagonal edge from its centre.
  let norm = calc.sqrt(1 / (lx * lx) + 1 / (ly * ly))
  let (nx, ny) = (1 / lx / norm, 1 / ly / norm)
  let ext = r * calc.max(ny, 0.866 * nx + 0.5 * ny)
  let hex(cx, cy, rr) = (
    (cx, cy - rr), (cx + 0.866 * rr, cy - rr / 2), (cx + 0.866 * rr, cy + rr / 2),
    (cx, cy + rr), (cx - 0.866 * rr, cy + rr / 2), (cx - 0.866 * rr, cy - rr / 2),
  )
  let centre(row, col) = (x0 + col * step + if calc.odd(row) { step / 2 } else { 0 }, y0 + row * rowh)

  // Solid accents, placed as shares of the two edges and snapped to a cell:
  // the second colour in two places, the main colour between them. Spread out.
  let marks = if lx > 90 {
    ((0.52, 0.10, "b"), (0.14, 0.50, "b"), (0.30, 0.27, "a"))
  } else {
    ((0.30, 0.28, "b"),)
  }
  let solid = (:)
  for (u, v, colour) in marks {
    let row = calc.max(0, int(calc.round((v * ly - y0) / rowh)))
    let col = calc.max(0, int(calc.round((u * lx - x0 - if calc.odd(row) { step / 2 } else { 0 }) / step)))
    solid.insert(str(row) + "," + str(col), colour)
  }

  let rnd = randoms(69621 + seed, rows * cols * 4)
  let n = 0
  for row in range(rows) {
    for col in range(cols) {
      let (roll, kind, shade, pick) = (rnd.at(n), rnd.at(n + 1), rnd.at(n + 2), rnd.at(n + 3))
      n += 4
      let (cx, cy) = centre(row, col)
      let dv = depth((cx, cy), lx, ly) - ext + 0.05 * full
      if dv < 0 { continue }
      let key = str(row) + "," + str(col)
      if key in solid {
        shape(f, hex(cx, cy, r), fill: tone(pal.at(solid.at(key)), 0.85))
        continue
      }
      let p = calc.min(1, dv / (0.7 * full))
      if roll > calc.min(1, p + 0.2) * 0.95 { continue }
      if kind < 0.45 {
        shape(f, hex(cx, cy, r), fill: tone(if pick < 0.35 { pal.b } else { pal.a }, 0.05 + 0.12 * p * (0.5 + 0.5 * shade)))
      } else if kind < 0.75 {
        shape(f, hex(cx, cy, r - 0.17), stroke: 0.3mm + tone(pal.a, 0.35))
      }
    }
  }
}
