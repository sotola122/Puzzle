#import "../cover-kit.typ": *

// バウハウス・タイル (F6 of the original set): square tiles of quarter circles,
// half discs, right triangles, a hatched tile, a tile with a round hole, a ring
// and one solid dot. Restated for a corner as a staircase of n = round(lx / 18)
// steps of square tiles (T = lx / n, 18 mm in both corners): tile (c, r) exists
// while c + r < n. The tiles are composed by hand in `plan` (row 0 along the
// horizontal edge): the full circle of four quarters sits in the corner, the
// small pattern is the first three steps of the same plan.
//
// Tile kinds: Q00 Q10 Q01 Q11 quarter disc centred on that corner of the tile
// (x, y in {0, 1} of the tile, in corner space); T00 .. T11 right triangle with
// its right angle there; Hn Hs Hw He half disc standing on the tile's north
// (y = 0), south, west (x = 0) or east side; hatch, hole, dot, ring; "." empty.
// Paints: a10 a12 a16 are the main colour, b12 b16 the second colour, solid
// the second colour at full strength.
#let plan = (
  ("Q11 a12", "Q01 a12", "hatch", "Q10 b16", "Q00 b16", ".", "T00 a16", "."),
  ("Q10 a12", "Q00 a12", "hole", "Q00 a10", "Q10 a10", "T00 b12", "."),
  ("dot", "ring", "T00 a16", "Q01 a10", "Q11 a10", ".", "."),
  ("Q01 b16", "Hn b12", ".", "T11 b12", ".", ".", ".", "."),
  ("Q00 b16", ".", "Hw b16", ".", ".", ".", ".", "."),
  (".", "T00 a12", ".", ".", ".", ".", ".", "."),
  (".", ".", ".", ".", ".", ".", ".", "."),
  (".", ".", ".", ".", ".", ".", ".", "."),
)

#let pattern(f, lx, ly, seed, pal) = {
  let n = int(calc.round(lx / 18))
  let T = lx / n
  let h = T / 2
  let colour(name) = (
    a10: tone(pal.a, 0.10), a12: tone(pal.a, 0.12), a16: tone(pal.a, 0.16),
    b12: tone(pal.b, 0.12), b16: tone(pal.b, 0.16), solid: pal.b,
  ).at(name)

  for r in range(n) {
    for c in range(n - r) {
      let (x, y) = (c * T, r * T)
      let spec = plan.at(r).at(c).split(" ")
      let kind = spec.at(0)
      if kind == "." { continue }
      let fill = if spec.len() > 1 { colour(spec.at(1)) } else { none }
      let at(u, v) = (x + u * T, y + v * T)
      let quarter(cu, cv) = {
        let a0 = if cu == 0 and cv == 0 { 0 } else if cu == 1 and cv == 0 { 90 } else if cu == 1 { 180 } else { 270 }
        shape(f, (at(cu, cv), ..arc(at(cu, cv), T, a0, a0 + 90)), fill: fill)
      }
      if kind.starts-with("Q") {
        quarter(int(kind.at(1)), int(kind.at(2)))
      } else if kind.starts-with("T") {
        let (cu, cv) = (int(kind.at(1)), int(kind.at(2)))
        shape(f, (at(cu, cv), at(1 - cu, cv), at(cu, 1 - cv)), fill: fill)
      } else if kind.starts-with("H") {
        let side = kind.at(1)
        let (centre, a0) = (
          n: (at(0.5, 0), 0), s: (at(0.5, 1), 180), w: (at(0, 0.5), 270), e: (at(1, 0.5), 90),
        ).at(side)
        shape(f, arc(centre, h, a0, a0 + 180), fill: fill)
      } else if kind == "hatch" {
        hatch(f, (at(0, 0), at(1, 0), at(1, 1), at(0, 1)), tone(pal.a, 0.35), pitch: 2.1, weight: 0.26, rising: false)
      } else if kind == "hole" {
        shape(f, (at(0, 0), at(1, 0), at(1, 1), at(0, 1)), fill: tone(pal.a, 0.06))
        disc(f, at(0.5, 0.5), T / 3, fill: white)
      } else if kind == "dot" {
        disc(f, at(0.5, 0.5), T * 10 / 96, fill: pal.b)
      } else if kind == "ring" {
        disc(f, at(0.5, 0.5), T * 31.25 / 96, stroke: (paint: tone(pal.a, 0.4), thickness: 0.4mm))
      }
    }
  }
}
