#import "../cover-kit.typ": *

// ワイヤーフレーム (F5 of the original set): a network of nodes on a jittered
// grid, each linked to its three nearest neighbours, with pale triangles, a few
// rings and dots. The original fades out towards the lower left with an SVG mask;
// restated for a corner: the grid starts at the corner, only nodes up to
// `reach` 1.0 are kept, and every line, triangle and dot is faded by its own
// middle's reach (full up to 0.45, nothing at 1.0). Pitch, jitter, link rules
// and the ring / triangle / dot rules are the original's, in millimetres.
#let pattern(f, lx, ly, seed, pal) = {
  let (pitch-x, pitch-y, jitter) = (25.5, 26.5, 17) // 96 x 100 px, +-32 px
  let (x0, y0) = (7, 7)
  let cols = calc.ceil(lx / pitch-x) + 1
  let rows = calc.ceil(ly / pitch-y) + 1
  let rnd = randoms(987654 + seed, rows * cols * 2)

  let nodes = ()
  let n = 0
  for r in range(rows) {
    for c in range(cols) {
      let (jx, jy) = (rnd.at(n), rnd.at(n + 1))
      n += 2
      // never nearer the paper edge than the ring's radius
      let p = (
        calc.max(3.2, x0 + c * pitch-x + (jx - 0.5) * jitter),
        calc.max(3.2, y0 + r * pitch-y + (jy - 0.5) * jitter),
      )
      if reach(p, lx, ly) <= 1.0 { nodes.push(p) }
    }
  }

  // The original numbers its nodes row by row, so its every-fifth triangle and
  // every-ninth ring land anywhere; numbered from the corner outwards they
  // keep a ring near the corner and one further out, and a triangle every few nodes.
  nodes = nodes.sorted(key: p => reach(p, lx, ly))

  // 1 near the corner, falling to 0 at the diagonal edge
  let fade(p) = calc.max(0, calc.min(1, (1.0 - reach(p, lx, ly)) / 0.55))
  let mid(..ps) = {
    let ps = ps.pos()
    (ps.map(p => p.at(0)).sum() / ps.len(), ps.map(p => p.at(1)).sum() / ps.len())
  }
  let dist(p, q) = calc.sqrt(calc.pow(p.at(0) - q.at(0), 2) + calc.pow(p.at(1) - q.at(1), 2))

  let faces = ()
  let links = ()
  let seen = (:)
  for (i, p) in nodes.enumerate() {
    let all = nodes
      .enumerate()
      .filter(e => e.at(0) != i and dist(p, e.at(1)) < 46)
      .sorted(key: e => dist(p, e.at(1)))
    let near = all.slice(0, calc.min(3, all.len()))
    for (j, q) in near {
      let key = str(calc.min(i, j)) + "-" + str(calc.max(i, j))
      if key in seen { continue }
      seen.insert(key, true)
      links.push((p, q))
    }
    if calc.rem(i, 5) == 2 and near.len() >= 2 {
      faces.push((p, nodes.at(near.at(0).at(0)), nodes.at(near.at(1).at(0)), calc.rem(i, 10) == 2))
    }
  }

  // A ring on every ninth node as in the original; a net too small for that
  // still gets its ring, on its second node.
  let ring-at = if nodes.len() > 9 { i => calc.rem(i, 9) == 4 } else { i => i == calc.min(1, nodes.len() - 1) }

  for (p, q, w, second) in faces {
    let k = fade(mid(p, q, w))
    if k <= 0.01 { continue }
    shape(f, (p, q, w), fill: tone(if second { pal.b } else { pal.a }, if second { 0.14 } else { 0.08 } * k))
  }
  for (p, q) in links {
    let k = fade(mid(p, q))
    if k <= 0.01 { continue }
    seg(f, p, q, (paint: tone(pal.a, 0.32 * k), thickness: 0.26mm))
  }
  for (i, p) in nodes.enumerate() {
    let k = fade(p)
    if k <= 0.01 { continue }
    if ring-at(i) {
      // the solid accent keeps a floor, so a ring out in the thin part stays legible
      let k = calc.max(k, 0.6)
      disc(f, p, 2.8, fill: white, stroke: (paint: tone(pal.b, 0.6 * k), thickness: 0.26mm))
      disc(f, p, 1.3, fill: tone(pal.b, k))
    } else {
      disc(f, p, 0.8, fill: tone(pal.a, 0.7 * k))
    }
  }
}
