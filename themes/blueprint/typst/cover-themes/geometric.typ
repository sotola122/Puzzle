#import "../cover-kit.typ": *

// ジオメトリック (F of the original set): a hatched triangle, ten overlapping
// translucent facets forming one shard, and a small solid triangle. It is one
// fixed composition, so each corner draws the whole of it scaled by lx / 118
// (118mm is the shard's width in the original), moved into corner space with
// the shard's top-right point on the corner. Strokes keep their millimetre
// weight at both sizes. The scale is eased so that no point passes reach 1.05.
#let pattern(f, lx, ly, seed, pal) = {
  let px = 0.2646 // mm per source pixel
  // A source point (x, y) of the original, in corner space at scale 1.
  let src(p) = ((746 - p.at(0)) * px, p.at(1) * px)

  let hatch-tri = ((300, 0), (500, 0), (430, 230))
  let facets = (
    (((500, 0), (560, 120), (430, 230)), "b", 0.08),
    (((500, 0), (640, 0), (560, 120)), "a", 0.10),
    (((640, 0), (746, 0), (746, 150)), "a", 0.16),
    (((640, 0), (746, 150), (560, 120)), "b", 0.16),
    (((560, 120), (746, 150), (650, 280)), "a", 0.12),
    (((746, 150), (746, 360), (650, 280)), "b", 0.10),
    (((560, 120), (650, 280), (430, 230)), "a", 0.06),
    (((430, 230), (650, 280), (560, 420)), "b", 0.05),
    (((650, 280), (746, 360), (560, 420)), "a", 0.07),
    (((746, 360), (746, 560), (560, 420)), "b", 0.06),
  )
  // The solid triangle, as offsets from its centre in page mm, so it points up on the page.
  let mark-centre = (624, 479)
  let mark = ((0, -3.7), (3.2, 1.85), (-3.2, 1.85))

  // The farthest point of the whole composition sets how far it may be scaled.
  let all-points = facets.map(t => t.at(0)).sum() + hatch-tri + (mark-centre,)
  let full = lx / 118
  let worst = calc.max(..all-points.map(p => reach(src(p).map(v => v * full), lx, ly)))
  let k = full * calc.min(1, 1.05 / worst)
  let put(p) = {
    let q = src(p)
    (q.at(0) * k, q.at(1) * k)
  }

  let hatch-pts = hatch-tri.map(put)
  shape(f, hatch-pts, fill: tone(pal.a, 0.04))
  hatch(f, hatch-pts, tone(pal.a, 0.3))
  for (tri, c, a) in facets {
    shape(f, tri.map(put), fill: tone(pal.at(c), a))
  }
  let m = put(mark-centre)
  shape(f, mark.map(o => (m.at(0) + f.sx * o.at(0) * calc.min(1, 0.5 + k), m.at(1) + f.sy * o.at(1) * calc.min(1, 0.5 + k))), fill: pal.b)
}
