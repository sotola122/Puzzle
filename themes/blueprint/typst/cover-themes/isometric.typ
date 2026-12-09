#import "../cover-kit.typ": *

// アイソメトリック (F4 of the original set): translucent cubes in isometric
// projection, faces in the main colour at 0.05 (top), 0.11 (left), 0.17 (right),
// a few in the second colour at 0.14 / 0.24 / 0.34, and two small loose cubes.
// The original's pile in the middle of the page cannot sit in a corner, so the
// cubes stand on a lattice of pointy-top hexagons (each cube is a hexagon of
// three rhombi; such hexagons tile the plane and read as stepped cubes). Cells
// are all present near the corner and drop out towards the diagonal edge, which
// leaves steps and a few single cubes; a cube is dropped as soon as any of its
// corners would pass reach 1.05. Every cube keeps its pale face up on the page
// at both corners. Cube edge and the small loose cubes are the original's.
#let pattern(f, lx, ly, seed, pal) = {
  let big = 10.6 // cube edge (40px)
  let small = 5.8 // loose cube edge (22px)
  let step = big * calc.sqrt(3)
  let rowh = 1.5 * big
  let (x0, y0) = (step / 2, big)
  let full = full-depth(lx, ly)
  let rows = calc.ceil(ly / rowh) + 1
  let cols = calc.ceil(lx / step) + 1
  let navy = (tone(pal.a, 0.05), tone(pal.a, 0.11), tone(pal.a, 0.17))
  let sky = (tone(pal.b, 0.14), tone(pal.b, 0.24), tone(pal.b, 0.34))

  // How far a cube reaches towards the diagonal edge from its centre, per unit of edge.
  let norm = calc.sqrt(1 / (lx * lx) + 1 / (ly * ly))
  let (nx, ny) = (1 / lx / norm, 1 / ly / norm)
  let toward = calc.max(ny, 0.866 * nx + 0.5 * ny)

  // One cube centred on (cx, cy), upright on the page: offsets are given in
  // page directions and turned into corner space with the frame's signs.
  let cube(cx, cy, L, tones) = {
    let P(dx, dy) = (cx + f.sx * dx * 0.866 * L, cy + f.sy * dy * L)
    shape(f, (P(0, -1), P(1, -0.5), P(0, 0), P(-1, -0.5)), fill: tones.at(0))
    shape(f, (P(-1, -0.5), P(0, 0), P(0, 1), P(-1, 0.5)), fill: tones.at(1))
    shape(f, (P(0, 0), P(1, -0.5), P(1, 0.5), P(0, 1)), fill: tones.at(2))
  }
  let centre(row, col) = (x0 + col * step + if calc.odd(row) { step / 2 } else { 0 }, y0 + row * rowh)
  let room(c, L) = depth(c, lx, ly) - L * toward + 0.05 * full

  // Cubes in the second colour, placed as shares of the two edges and snapped to a cell.
  let marks = if lx > 90 { ((0.50, 0.12), (0.17, 0.36), (0.27, 0.62)) } else { ((0.30, 0.16),) }
  let sky-cells = (:)
  for (u, v) in marks {
    let row = calc.max(0, int(calc.round((v * ly - y0) / rowh)))
    let col = calc.max(0, int(calc.round((u * lx - x0 - if calc.odd(row) { step / 2 } else { 0 }) / step)))
    sky-cells.insert(str(row) + "," + str(col), true)
  }

  let rnd = randoms(31337 + seed, rows * cols)
  let present = (:)
  let cells = ()
  for row in range(rows) {
    for col in range(cols) {
      let c = centre(row, col)
      let dv = room(c, big)
      if dv < 0 { continue }
      let key = str(row) + "," + str(col)
      let p = calc.min(1, 0.4 + dv / (0.3 * full))
      if key not in sky-cells and rnd.at(row * cols + col) > p { continue }
      present.insert(key, true)
      cells.push((c, key))
    }
  }
  // Loose cubes: free cells near the diagonal edge, away from present cubes.
  // They are smaller, so they may stand closer to the edge than the big cubes.
  // When no free cell is left (the small pattern), the outermost big cube is
  // swapped for the loose one, so it still ends in a single small cube.
  let loose = if lx > 90 { ((0.56, 0.46, sky), (0.30, 0.72, navy)) } else { ((0.35, 0.50, navy),) }
  let taken = present
  let gone = (:)
  let loose-cubes = ()
  for (u, v, tones) in loose {
    let best = none
    let best-key = none
    let best-score = 1e9
    for row in range(rows + 1) {
      for col in range(cols + 1) {
        let key = str(row) + "," + str(col)
        if key in taken { continue }
        let c = centre(row, col)
        if room(c, small) < 0 or depth(c, lx, ly) > 0.4 * full { continue }
        let up = if calc.odd(row) { 0 } else { -1 }
        let near = 0
        for (dr, dc) in ((0, -1), (0, 1), (-1, up), (-1, up + 1), (1, up), (1, up + 1)) {
          if str(row + dr) + "," + str(col + dc) in present { near += 1 }
        }
        let score = calc.pow(c.at(0) - u * lx, 2) + calc.pow(c.at(1) - v * ly, 2) + 500 * near
        if score < best-score { best = c; best-key = key; best-score = score }
      }
    }
    if best == none {
      for (c, key) in cells {
        if key in gone or key in sky-cells { continue }
        let score = depth(c, lx, ly)
        if score < best-score or best == none { best = c; best-key = key; best-score = score }
      }
      if best != none { gone.insert(best-key, true) }
    }
    if best != none {
      loose-cubes.push((best, tones))
      taken.insert(best-key, true)
    }
  }

  for (c, key) in cells {
    if key in gone { continue }
    cube(c.at(0), c.at(1), big, if key in sky-cells { sky } else { navy })
  }
  for (c, tones) in loose-cubes { cube(c.at(0), c.at(1), small, tones) }
}
