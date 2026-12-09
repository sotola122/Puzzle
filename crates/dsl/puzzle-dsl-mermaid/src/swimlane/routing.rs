// Ported from sotola122/beautiful-mermaid src/swimlane/routing.ts (MIT, Copyright (c) 2026 Craft
// Docs; fork maintained by sotola122).

//! The swimlane edge router: ELK sections when they are clean, otherwise an orthogonal
//! shortest-path search on a sparse channel graph, with ring detours as the last resort.

use std::collections::{HashMap, HashSet};

use indexmap::IndexMap;
use puzzle_diag::Diagnostics;
use puzzle_dsl_core::{diagnostic_at, js_round, round_to};

use super::types::{Diagram, Direction, PlannedEdgeRoute, Rect, RoutedEdge, Side, SwimlaneLayout};
use crate::codes;
use crate::graph::types::Point;
use crate::text::{FONT_SIZE_EDGE_LABEL, measure_multiline};

const CLEAR: f64 = 8.0;
const LOOP: f64 = 18.0;
const BEND_COST: f64 = 80.0;
const ENDPOINT_PAD: f64 = 3.0;
const TRACK_LATERAL: f64 = 1.6;
const MAX_TRACK_OVERLAP: f64 = 4.0;
const TRACK_WEIGHT: f64 = 14.0;

fn round(value: f64) -> f64 {
    round_to(value, 2)
}

fn round_point(p: Point) -> Point {
    Point {
        x: round(p.x),
        y: round(p.y),
    }
}

fn rect(x: f64, y: f64, width: f64, height: f64) -> Rect {
    Rect {
        x,
        y,
        width,
        height,
    }
}

fn inflate(b: &Rect, pad: f64) -> Rect {
    rect(
        b.x - pad,
        b.y - pad,
        b.width + pad * 2.0,
        b.height + pad * 2.0,
    )
}

fn overlaps(a: &Rect, b: &Rect) -> bool {
    a.x < b.x + b.width && a.x + a.width > b.x && a.y < b.y + b.height && a.y + a.height > b.y
}

fn overlap_area(a: &Rect, b: &Rect) -> f64 {
    let width = (a.x + a.width).min(b.x + b.width) - a.x.max(b.x);
    let height = (a.y + a.height).min(b.y + b.height) - a.y.max(b.y);
    if width <= 0.0 || height <= 0.0 {
        return 0.0;
    }
    width * height
}

fn contains_point(b: &Rect, p: Point, pad: f64) -> bool {
    p.x > b.x + pad && p.x < b.x + b.width - pad && p.y > b.y + pad && p.y < b.y + b.height - pad
}

fn segment_box(p: Point, q: Point) -> Rect {
    rect(
        p.x.min(q.x) - 0.75,
        p.y.min(q.y) - 0.75,
        (q.x - p.x).abs() + 1.5,
        (q.y - p.y).abs() + 1.5,
    )
}

fn segment_hits(obstacles: &[Rect], p: Point, q: Point) -> bool {
    let seg = segment_box(p, q);
    obstacles.iter().any(|b| overlaps(b, &seg))
}

fn path_hits(obstacles: &[Rect], points: &[Point]) -> bool {
    points
        .windows(2)
        .any(|w| segment_hits(obstacles, w[0], w[1]))
}

fn unique_sorted(values: impl Iterator<Item = f64>) -> Vec<f64> {
    let mut v: Vec<f64> = values.map(round).collect();
    v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    v.dedup();
    v
}

#[derive(Clone, Copy)]
struct Track {
    key: f64,
    min: f64,
    max: f64,
}

/// Collinear edge segments already used by accepted routes, bucketed by 2 px.
#[derive(Default)]
pub struct TrackIndex {
    horizontal: HashMap<i64, Vec<Track>>,
    vertical: HashMap<i64, Vec<Track>>,
}

fn bucket_of(key: f64) -> i64 {
    js_round(key / 2.0) as i64
}

impl TrackIndex {
    pub fn add(&mut self, points: &[Point]) {
        for w in points.windows(2) {
            let (a, b) = (w[0], w[1]);
            if (a.y - b.y).abs() < 0.5 {
                Self::push(&mut self.horizontal, a.y, a.x.min(b.x), a.x.max(b.x));
            } else if (a.x - b.x).abs() < 0.5 {
                Self::push(&mut self.vertical, a.x, a.y.min(b.y), a.y.max(b.y));
            }
        }
    }

    fn push(map: &mut HashMap<i64, Vec<Track>>, key: f64, min: f64, max: f64) {
        map.entry(bucket_of(key))
            .or_default()
            .push(Track { key, min, max });
    }

    pub fn step_overlap(&self, p: Point, q: Point) -> f64 {
        let horizontal = (p.y - q.y).abs() < 0.5;
        let vertical = (p.x - q.x).abs() < 0.5;
        if !horizontal && !vertical {
            return 0.0;
        }
        let key = if horizontal { p.y } else { p.x };
        let map = if horizontal {
            &self.horizontal
        } else {
            &self.vertical
        };
        let (lo, hi) = if horizontal {
            (p.x.min(q.x), p.x.max(q.x))
        } else {
            (p.y.min(q.y), p.y.max(q.y))
        };
        let mut best = 0.0f64;
        let bucket = bucket_of(key);
        for offset in -1..=1 {
            if let Some(list) = map.get(&(bucket + offset)) {
                for t in list {
                    if (t.key - key).abs() > TRACK_LATERAL {
                        continue;
                    }
                    let overlap = (hi.min(t.max) - lo.max(t.min)).max(0.0);
                    if overlap > best {
                        best = overlap;
                    }
                }
            }
        }
        best
    }

    pub fn route_overlap(&self, points: &[Point]) -> f64 {
        points
            .windows(2)
            .map(|w| self.step_overlap(w[0], w[1]))
            .sum()
    }
}

fn clamp(value: f64, min: f64, max: f64) -> f64 {
    if max <= min {
        return f64::midpoint(min, max);
    }
    min.max(max.min(value))
}

/// `flowSides`: the faces edges leave and enter by in the flow direction.
pub fn flow_sides(direction: Direction) -> (Side, Side) {
    match direction {
        Direction::Rl => (Side::W, Side::E),
        Direction::Bt => (Side::N, Side::S),
        Direction::Tb => (Side::S, Side::N),
        Direction::Lr => (Side::E, Side::W),
    }
}

fn side_span(b: &Rect, side: Side) -> f64 {
    if matches!(side, Side::E | Side::W) {
        b.height
    } else {
        b.width
    }
}

/// `sidePort`: a port on a node face, shifted along the face.
pub fn side_port(b: &Rect, side: Side, shape: &str, shift: f64) -> Point {
    let cx = b.x + b.width / 2.0;
    let cy = b.y + b.height / 2.0;
    let inset = 6.0f64.min(b.width / 4.0).min(b.height / 4.0);

    if shape == "diamond" {
        let hw = b.width / 2.0;
        let hh = b.height / 2.0;
        let along = |span: f64| clamp(0.5 + shift / span.max(1.0), 0.05, 0.95);
        return match side {
            Side::E => {
                let t = along(b.height);
                Point {
                    x: cx + hw * (1.0 - 2.0 * (t - 0.5).abs()),
                    y: b.y + b.height * t,
                }
            }
            Side::W => {
                let t = along(b.height);
                Point {
                    x: cx - hw * (1.0 - 2.0 * (t - 0.5).abs()),
                    y: b.y + b.height * t,
                }
            }
            Side::S => {
                let t = along(b.width);
                Point {
                    x: b.x + b.width * t,
                    y: cy + hh * (1.0 - 2.0 * (t - 0.5).abs()),
                }
            }
            Side::N => {
                let t = along(b.width);
                Point {
                    x: b.x + b.width * t,
                    y: cy - hh * (1.0 - 2.0 * (t - 0.5).abs()),
                }
            }
        };
    }

    if shape == "circle" {
        let rx = b.width / 2.0;
        let ry = b.height / 2.0;
        return match side {
            Side::E => {
                let dy = clamp(shift, -ry * 0.85, ry * 0.85);
                Point {
                    x: cx + rx * (1.0 - (dy / ry).powi(2)).max(0.0).sqrt(),
                    y: cy + dy,
                }
            }
            Side::W => {
                let dy = clamp(shift, -ry * 0.85, ry * 0.85);
                Point {
                    x: cx - rx * (1.0 - (dy / ry).powi(2)).max(0.0).sqrt(),
                    y: cy + dy,
                }
            }
            Side::S => {
                let dx = clamp(shift, -rx * 0.85, rx * 0.85);
                Point {
                    x: cx + dx,
                    y: cy + ry * (1.0 - (dx / rx).powi(2)).max(0.0).sqrt(),
                }
            }
            Side::N => {
                let dx = clamp(shift, -rx * 0.85, rx * 0.85);
                Point {
                    x: cx + dx,
                    y: cy - ry * (1.0 - (dx / rx).powi(2)).max(0.0).sqrt(),
                }
            }
        };
    }

    if shape == "stadium" {
        let r = b.height / 2.0;
        if matches!(side, Side::E | Side::W) {
            let y = clamp(cy + shift, b.y + 2.0, b.y + b.height - 2.0);
            let dy = y - cy;
            let dx = (r * r - dy * dy).max(0.0).sqrt();
            return if side == Side::W {
                Point { x: b.x + r - dx, y }
            } else {
                Point {
                    x: b.x + b.width - r + dx,
                    y,
                }
            };
        }
        let x = clamp(cx + shift, b.x + r, b.x + b.width - r);
        return Point {
            x,
            y: if side == Side::N { b.y } else { b.y + b.height },
        };
    }

    if matches!(side, Side::E | Side::W) {
        let y = clamp(cy + shift, b.y + inset, b.y + b.height - inset);
        return Point {
            x: if side == Side::W { b.x } else { b.x + b.width },
            y,
        };
    }
    let x = clamp(cx + shift, b.x + inset, b.x + b.width - inset);
    Point {
        x,
        y: if side == Side::N { b.y } else { b.y + b.height },
    }
}

/// `sidePortOffsets`: evenly spread port offsets for `count` attachments on one face.
pub fn side_port_offsets(count: usize, b: &Rect, side: Side) -> Vec<f64> {
    if count == 0 {
        return Vec::new();
    }
    let span = side_span(b, side);
    let inset = 6.0f64.min(span / 4.0);
    let usable = (span - inset * 2.0).max(0.0);
    let step = if count > 1 {
        usable / count as f64
    } else {
        0.0
    };
    (0..count)
        .map(|index| (index as f64 - (count as f64 - 1.0) / 2.0) * step)
        .collect()
}

/// `projectPort`: a port ELK placed on the bounding box, moved onto the real outline.
pub fn project_port(b: &Rect, side: Side, shape: &str, point: Point) -> Point {
    let cx = b.x + b.width / 2.0;
    let cy = b.y + b.height / 2.0;
    match shape {
        "diamond" => {
            let hw = b.width / 2.0;
            let hh = b.height / 2.0;
            if matches!(side, Side::E | Side::W) {
                let t = clamp(0.5 + (point.y - cy) / b.height, 0.05, 0.95);
                let reach = hw * (1.0 - 2.0 * (t - 0.5).abs());
                return Point {
                    x: if side == Side::E {
                        cx + reach
                    } else {
                        cx - reach
                    },
                    y: b.y + b.height * t,
                };
            }
            let t = clamp(0.5 + (point.x - cx) / b.width, 0.05, 0.95);
            let reach = hh * (1.0 - 2.0 * (t - 0.5).abs());
            Point {
                x: b.x + b.width * t,
                y: if side == Side::S {
                    cy + reach
                } else {
                    cy - reach
                },
            }
        }
        "circle" => {
            let rx = b.width / 2.0;
            let ry = b.height / 2.0;
            if matches!(side, Side::E | Side::W) {
                let dy = clamp(point.y - cy, -ry * 0.98, ry * 0.98);
                let reach = rx * (1.0 - (dy / ry).powi(2)).max(0.0).sqrt();
                return Point {
                    x: if side == Side::E {
                        cx + reach
                    } else {
                        cx - reach
                    },
                    y: cy + dy,
                };
            }
            let dx = clamp(point.x - cx, -rx * 0.98, rx * 0.98);
            let reach = ry * (1.0 - (dx / rx).powi(2)).max(0.0).sqrt();
            Point {
                x: cx + dx,
                y: if side == Side::S {
                    cy + reach
                } else {
                    cy - reach
                },
            }
        }
        "stadium" | "rounded" => {
            let radius = if shape == "stadium" {
                b.height / 2.0
            } else {
                6.0
            };
            let straight = if matches!(side, Side::E | Side::W) {
                (b.height / 2.0 - radius).max(0.0)
            } else {
                (b.width / 2.0 - radius).max(0.0)
            };
            if matches!(side, Side::E | Side::W) {
                let dy = clamp(point.y - cy, -b.height / 2.0, b.height / 2.0);
                let beyond = (dy.abs() - straight).max(0.0);
                let dx = (radius * radius - beyond * beyond).max(0.0).sqrt();
                return Point {
                    x: if side == Side::E {
                        b.x + b.width - radius + dx
                    } else {
                        b.x + radius - dx
                    },
                    y: cy + dy,
                };
            }
            let dx = clamp(point.x - cx, -b.width / 2.0, b.width / 2.0);
            let beyond = (dx.abs() - straight).max(0.0);
            let dy_arc = (radius * radius - beyond * beyond).max(0.0).sqrt();
            Point {
                x: cx + dx,
                y: if side == Side::S {
                    b.y + b.height - radius + dy_arc
                } else {
                    b.y + radius - dy_arc
                },
            }
        }
        _ => {
            if matches!(side, Side::E | Side::W) {
                let y = clamp(point.y, b.y + 0.5, b.y + b.height - 0.5);
                return Point {
                    x: if side == Side::E { b.x + b.width } else { b.x },
                    y,
                };
            }
            let x = clamp(point.x, b.x + 0.5, b.x + b.width - 0.5);
            Point {
                x,
                y: if side == Side::S { b.y + b.height } else { b.y },
            }
        }
    }
}

fn outer_stub(p: Point, side: Side, dist: f64) -> Point {
    match side {
        Side::E => Point {
            x: p.x + dist,
            y: p.y,
        },
        Side::W => Point {
            x: p.x - dist,
            y: p.y,
        },
        Side::S => Point {
            x: p.x,
            y: p.y + dist,
        },
        Side::N => Point {
            x: p.x,
            y: p.y - dist,
        },
    }
}

fn stub_distance(p: Point, side: Side, b: &Rect) -> f64 {
    match side {
        Side::E => CLEAR.max(b.x + b.width + ENDPOINT_PAD + CLEAR - p.x),
        Side::W => CLEAR.max(p.x - (b.x - ENDPOINT_PAD - CLEAR)),
        Side::S => CLEAR.max(b.y + b.height + ENDPOINT_PAD + CLEAR - p.y),
        Side::N => CLEAR.max(p.y - (b.y - ENDPOINT_PAD - CLEAR)),
    }
}

/// The three-point test shared by both `collapse` functions: (collinear on one axis, between).
fn collinear_between(prev: Point, cur: Point, next: Point) -> (bool, bool) {
    let collinear_x = (prev.x - cur.x).abs() < 0.05 && (cur.x - next.x).abs() < 0.05;
    let collinear_y = (prev.y - cur.y).abs() < 0.05 && (cur.y - next.y).abs() < 0.05;
    let between =
        (collinear_x && cur.y >= prev.y.min(next.y) - 0.05 && cur.y <= prev.y.max(next.y) + 0.05)
            || (collinear_y
                && cur.x >= prev.x.min(next.x) - 0.05
                && cur.x <= prev.x.max(next.x) + 0.05);
    (collinear_x || collinear_y, between)
}

/// `collapse` of `routing.ts`: collinear points and spikes removed.
pub fn collapse(points: &[Point]) -> Vec<Point> {
    if points.len() < 3 {
        return points.to_vec();
    }
    let mut out = vec![points[0]];
    for i in 1..points.len() - 1 {
        let prev = out[out.len() - 1];
        let (_, between) = collinear_between(prev, points[i], points[i + 1]);
        if !between {
            out.push(points[i]);
        }
    }
    out.push(points[points.len() - 1]);
    let mut changed = true;
    while changed && out.len() > 2 {
        changed = false;
        for i in 1..out.len() - 1 {
            let (collinear, between) = collinear_between(out[i - 1], out[i], out[i + 1]);
            if collinear && !between {
                out.remove(i);
                changed = true;
                break;
            }
        }
    }
    out
}

fn key_of(x: f64, y: f64) -> (u64, u64) {
    ((round(x) + 0.0).to_bits(), (round(y) + 0.0).to_bits())
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Dir {
    H,
    V,
    S,
}

struct HeapItem {
    key: (u64, u64),
    x: f64,
    y: f64,
    cost: f64,
}

fn sift_up(heap: &mut [HeapItem], mut index: usize) {
    while index > 0 {
        let parent = (index - 1) >> 1;
        if heap[parent].cost <= heap[index].cost {
            break;
        }
        heap.swap(parent, index);
        index = parent;
    }
}

fn sift_down(heap: &mut [HeapItem], mut index: usize) {
    loop {
        let left = index * 2 + 1;
        let right = left + 1;
        let mut smallest = index;
        if left < heap.len() && heap[left].cost < heap[smallest].cost {
            smallest = left;
        }
        if right < heap.len() && heap[right].cost < heap[smallest].cost {
            smallest = right;
        }
        if smallest == index {
            break;
        }
        heap.swap(index, smallest);
        index = smallest;
    }
}

/// `findOrthogonalPath`: Dijkstra on the intersections of candidate X and Y channels.
#[allow(clippy::expect_used, reason = "invariant: non-empty")]
pub fn find_orthogonal_path(
    start: Point,
    goal: Point,
    obstacles: &[Rect],
    xs: &[f64],
    ys: &[f64],
    tracks: Option<&TrackIndex>,
) -> Option<Vec<Point>> {
    let start = Point {
        x: round(start.x),
        y: round(start.y),
    };
    let goal = Point {
        x: round(goal.x),
        y: round(goal.y),
    };
    let grid_x = unique_sorted(xs.iter().copied().chain([start.x, goal.x]));
    let grid_y = unique_sorted(ys.iter().copied().chain([start.y, goal.y]));
    if grid_x.is_empty() || grid_y.is_empty() {
        return None;
    }

    let start_key = key_of(start.x, start.y);
    let goal_key = key_of(goal.x, goal.y);
    let mut dist: HashMap<(u64, u64), f64> = HashMap::new();
    let mut prev: HashMap<(u64, u64), (u64, u64)> = HashMap::new();
    let mut dir_of: HashMap<(u64, u64), Dir> = HashMap::new();
    let mut coords: HashMap<(u64, u64), Point> = HashMap::new();
    dist.insert(start_key, 0.0);
    dir_of.insert(start_key, Dir::S);
    coords.insert(
        start_key,
        Point {
            x: round(start.x),
            y: round(start.y),
        },
    );

    let mut heap: Vec<HeapItem> = vec![HeapItem {
        key: start_key,
        x: start.x,
        y: start.y,
        cost: 0.0,
    }];
    let mut seen: HashSet<(u64, u64)> = HashSet::new();

    while !heap.is_empty() {
        let (ckey, cx, cy, ccost) = {
            let c = &heap[0];
            (c.key, c.x, c.y, c.cost)
        };
        let last = heap.pop().expect("non-empty");
        if !heap.is_empty() {
            heap[0] = last;
            sift_down(&mut heap, 0);
        }
        if !seen.insert(ckey) {
            continue;
        }
        if ckey == goal_key {
            break;
        }

        let incoming = dir_of.get(&ckey).copied().unwrap_or(Dir::S);
        let xi = grid_x.iter().position(|&v| v == round(cx));
        let yi = grid_y.iter().position(|&v| v == round(cy));
        let mut neighbors: Vec<(f64, f64, Dir)> = Vec::new();
        if let Some(xi) = xi {
            if xi > 0 {
                neighbors.push((grid_x[xi - 1], cy, Dir::H));
            }
            if xi < grid_x.len() - 1 {
                neighbors.push((grid_x[xi + 1], cy, Dir::H));
            }
        }
        if let Some(yi) = yi {
            if yi > 0 {
                neighbors.push((cx, grid_y[yi - 1], Dir::V));
            }
            if yi < grid_y.len() - 1 {
                neighbors.push((cx, grid_y[yi + 1], Dir::V));
            }
        }

        for (nx, ny, ndir) in neighbors {
            let next_key = key_of(nx, ny);
            if seen.contains(&next_key) {
                continue;
            }
            let from = Point { x: cx, y: cy };
            let next = Point { x: nx, y: ny };
            if segment_hits(obstacles, from, next) {
                continue;
            }
            if next_key != goal_key && obstacles.iter().any(|b| contains_point(b, next, 0.5)) {
                continue;
            }
            let length = (nx - cx).abs() + (ny - cy).abs();
            let bend = if incoming != Dir::S && incoming != ndir {
                BEND_COST
            } else {
                0.0
            };
            let stable = if ndir == Dir::H {
                ny * 0.001
            } else {
                nx * 0.001
            };
            let shared = tracks.map_or(0.0, |t| t.step_overlap(from, next));
            let track_cost = if shared > 0.5 {
                length * TRACK_WEIGHT
            } else {
                0.0
            };
            let cost = ccost + length + bend + stable + track_cost;
            if let Some(&prev_cost) = dist.get(&next_key)
                && prev_cost <= cost
            {
                continue;
            }
            dist.insert(next_key, cost);
            prev.insert(next_key, ckey);
            dir_of.insert(next_key, ndir);
            coords.insert(
                next_key,
                Point {
                    x: round(nx),
                    y: round(ny),
                },
            );
            heap.push(HeapItem {
                key: next_key,
                x: nx,
                y: ny,
                cost,
            });
            let n = heap.len();
            sift_up(&mut heap, n - 1);
        }
    }

    if !dist.contains_key(&goal_key) {
        return None;
    }
    let mut keys = vec![goal_key];
    while keys[0] != start_key {
        let parent = *prev.get(&keys[0])?;
        keys.insert(0, parent);
    }
    let mut points: Vec<Point> = keys.iter().map(|k| coords[k]).collect();
    points[0] = start;
    let n = points.len();
    points[n - 1] = goal;
    Some(collapse(&points))
}

fn nearby_obstacles(
    layout: &SwimlaneLayout,
    source: usize,
    target: usize,
    extra_gutter: f64,
) -> Vec<&super::types::PositionedNode> {
    let s = &layout.nodes[source];
    let t = &layout.nodes[target];
    let pad = CLEAR + extra_gutter + 48.0;
    let left = s.box_.x.min(t.box_.x) - pad;
    let top = s.box_.y.min(t.box_.y) - pad;
    let union = rect(
        left,
        top,
        (s.box_.x + s.box_.width).max(t.box_.x + t.box_.width) - left + pad,
        (s.box_.y + s.box_.height).max(t.box_.y + t.box_.height) - top + pad,
    );
    let mut hits: Vec<&super::types::PositionedNode> = layout
        .nodes
        .iter()
        .filter(|n| n.node.id != s.node.id && n.node.id != t.node.id && overlaps(&n.box_, &union))
        .collect();
    if hits.len() <= 16 {
        return hits;
    }
    let sx = s.box_.x + s.box_.width / 2.0;
    let sy = s.box_.y + s.box_.height / 2.0;
    let tx = t.box_.x + t.box_.width / 2.0;
    let ty = t.box_.y + t.box_.height / 2.0;
    let dist = |n: &super::types::PositionedNode| -> f64 {
        let nx = n.box_.x + n.box_.width / 2.0;
        let ny = n.box_.y + n.box_.height / 2.0;
        let dx = tx - sx;
        let dy = ty - sy;
        let len2 = {
            let v = dx * dx + dy * dy;
            if v == 0.0 { 1.0 } else { v }
        };
        let k = (((nx - sx) * dx + (ny - sy) * dy) / len2).clamp(0.0, 1.0);
        (nx - (sx + dx * k)).hypot(ny - (sy + dy * k))
    };
    hits.sort_by(|a, b| {
        dist(a)
            .partial_cmp(&dist(b))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    hits.truncate(16);
    hits
}

fn channel_axes(
    layout: &SwimlaneLayout,
    source: usize,
    target: usize,
    extra_gutter: f64,
) -> (Vec<f64>, Vec<f64>) {
    let mut xs: Vec<f64> = Vec::new();
    let mut ys: Vec<f64> = Vec::new();
    for lane in &layout.lanes {
        xs.push(lane.box_.x);
        xs.push(lane.box_.x + lane.box_.width);
        ys.push(lane.header_box.y + lane.header_box.height + CLEAR);
    }
    let mut nodes: Vec<&super::types::PositionedNode> =
        vec![&layout.nodes[source], &layout.nodes[target]];
    nodes.extend(nearby_obstacles(layout, source, target, extra_gutter));
    for n in nodes {
        xs.push(n.box_.x - CLEAR);
        xs.push(n.box_.x + n.box_.width / 2.0);
        xs.push(n.box_.x + n.box_.width + CLEAR);
        ys.push(n.box_.y - CLEAR);
        ys.push(n.box_.y + n.box_.height / 2.0);
        ys.push(n.box_.y + n.box_.height + CLEAR);
    }
    let s = &layout.nodes[source].box_;
    let t = &layout.nodes[target].box_;
    let fold = |init: f64, items: Vec<f64>, f: fn(f64, f64) -> f64| items.into_iter().fold(init, f);
    let min_x = fold(
        f64::INFINITY,
        layout
            .lanes
            .iter()
            .map(|l| l.box_.x)
            .chain([s.x, t.x])
            .collect(),
        f64::min,
    );
    let max_x = fold(
        f64::NEG_INFINITY,
        layout
            .lanes
            .iter()
            .map(|l| l.box_.x + l.box_.width)
            .chain([s.x + s.width, t.x + t.width])
            .collect(),
        f64::max,
    );
    let min_y = fold(
        f64::INFINITY,
        layout
            .lanes
            .iter()
            .map(|l| l.box_.y)
            .chain([s.y, t.y])
            .collect(),
        f64::min,
    );
    let max_y = fold(
        f64::NEG_INFINITY,
        layout
            .lanes
            .iter()
            .map(|l| l.box_.y + l.box_.height)
            .chain([s.y + s.height, t.y + t.height])
            .collect(),
        f64::max,
    );
    xs.push(min_x - CLEAR - extra_gutter);
    xs.push(max_x + CLEAR + extra_gutter);
    ys.push(min_y - CLEAR - extra_gutter);
    ys.push(max_y + CLEAR + extra_gutter);
    (xs, ys)
}

struct Ring {
    left: f64,
    right: f64,
    top: f64,
    bottom: f64,
}

fn perimeter_coord(p: Point, ring: &Ring) -> f64 {
    let width = ring.right - ring.left;
    let height = ring.bottom - ring.top;
    if (p.y - ring.top).abs() < 0.01 {
        return p.x - ring.left;
    }
    if (p.x - ring.right).abs() < 0.01 {
        return width + (p.y - ring.top);
    }
    if (p.y - ring.bottom).abs() < 0.01 {
        return width + height + (ring.right - p.x);
    }
    2.0 * width + height + (ring.bottom - p.y)
}

fn ring_corners(ring: &Ring) -> [(f64, Point); 4] {
    let width = ring.right - ring.left;
    let height = ring.bottom - ring.top;
    [
        (
            0.0,
            Point {
                x: ring.left,
                y: ring.top,
            },
        ),
        (
            width,
            Point {
                x: ring.right,
                y: ring.top,
            },
        ),
        (
            width + height,
            Point {
                x: ring.right,
                y: ring.bottom,
            },
        ),
        (
            2.0 * width + height,
            Point {
                x: ring.left,
                y: ring.bottom,
            },
        ),
    ]
}

fn ring_arcs(from: Point, to: Point, ring: &Ring) -> Vec<Vec<Point>> {
    let width = ring.right - ring.left;
    let height = ring.bottom - ring.top;
    let perimeter = 2.0 * (width + height);
    if perimeter <= 0.0 {
        return vec![vec![from, to]];
    }
    let corners = ring_corners(ring);
    let from_coord = perimeter_coord(from, ring);
    let to_coord = perimeter_coord(to, ring);

    let collect = |start: f64, end: f64, forward: bool| -> Vec<Point> {
        let span = if forward {
            if end >= start {
                end - start
            } else {
                perimeter - start + end
            }
        } else if start >= end {
            start - end
        } else {
            perimeter - end + start
        };
        let mut points = vec![from];
        let mut entries: Vec<(f64, Point)> = Vec::new();
        for (coord, point) in corners {
            let delta = if forward {
                if coord >= start {
                    coord - start
                } else {
                    perimeter - start + coord
                }
            } else if coord <= start {
                start - coord
            } else {
                perimeter - coord + start
            };
            if delta > 0.01 && delta < span - 0.01 {
                entries.push((delta, point));
            }
        }
        entries.push((span, to));
        entries.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        points.extend(entries.into_iter().map(|e| e.1));
        points
    };
    vec![
        collect(from_coord, to_coord, true),
        collect(from_coord, to_coord, false),
    ]
}

fn ring_exit(p: Point, side: Side, ring: &Ring) -> Point {
    match side {
        Side::E => Point {
            x: ring.right,
            y: p.y,
        },
        Side::W => Point {
            x: ring.left,
            y: p.y,
        },
        Side::S => Point {
            x: p.x,
            y: ring.bottom,
        },
        Side::N => Point {
            x: p.x,
            y: ring.top,
        },
    }
}

#[allow(clippy::expect_used, reason = "invariant: one path")]
fn shortest(paths: Vec<Vec<Point>>) -> Vec<Point> {
    let mut best = 0;
    let mut best_len = f64::INFINITY;
    for (i, points) in paths.iter().enumerate() {
        let mut length = 0.0;
        for w in points.windows(2) {
            length += (w[1].x - w[0].x).abs() + (w[1].y - w[0].y).abs();
        }
        if length < best_len {
            best = i;
            best_len = length;
        }
    }
    paths.into_iter().nth(best).expect("one path")
}

fn route_is_clean(
    points: &[Point],
    obstacles: &[Rect],
    tracks: Option<&TrackIndex>,
    strict: bool,
) -> bool {
    if points.len() < 2 {
        return false;
    }
    if points.iter().any(|p| !p.x.is_finite() || !p.y.is_finite()) {
        return false;
    }
    if path_hits(obstacles, points) {
        return false;
    }
    if strict
        && let Some(t) = tracks
        && t.route_overlap(points) > MAX_TRACK_OVERLAP
    {
        return false;
    }
    true
}

#[allow(clippy::too_many_arguments)]
fn self_loop(
    source: Point,
    from: Side,
    target: Point,
    to: Side,
    b: &Rect,
    obstacles: &[Rect],
    tracks: Option<&TrackIndex>,
    strict: bool,
) -> Option<Vec<Point>> {
    for extra in [0.0, 16.0, 32.0, 56.0, 96.0, 160.0] {
        let reach = LOOP + (source.y - target.y).abs() / 2.0 + extra;
        let ring = Ring {
            left: b.x - reach,
            right: b.x + b.width + reach,
            top: b.y - reach,
            bottom: b.y + b.height + reach,
        };
        let exit = ring_exit(source, from, &ring);
        let entry = ring_exit(target, to, &ring);
        let clean: Vec<Vec<Point>> = ring_arcs(exit, entry, &ring)
            .into_iter()
            .map(|arc| {
                let mut all = vec![source];
                all.extend(arc);
                all.push(target);
                collapse(&all)
            })
            .filter(|points| route_is_clean(points, obstacles, tracks, strict))
            .collect();
        if !clean.is_empty() {
            return Some(shortest(clean));
        }
    }
    None
}

#[allow(clippy::too_many_arguments)]
fn hull_fallback(
    sp: Point,
    from: Side,
    tp: Point,
    to: Side,
    obstacles: &[Rect],
    extra: f64,
    tracks: Option<&TrackIndex>,
    strict: bool,
    bounds: &[Rect],
) -> Option<Vec<Point>> {
    let mut xs = vec![sp.x, tp.x];
    let mut ys = vec![sp.y, tp.y];
    for b in bounds {
        xs.push(b.x);
        xs.push(b.x + b.width);
        ys.push(b.y);
        ys.push(b.y + b.height);
    }
    let base = Ring {
        left: xs.iter().copied().fold(f64::INFINITY, f64::min) - CLEAR,
        right: xs.iter().copied().fold(f64::NEG_INFINITY, f64::max) + CLEAR,
        top: ys.iter().copied().fold(f64::INFINITY, f64::min) - CLEAR,
        bottom: ys.iter().copied().fold(f64::NEG_INFINITY, f64::max) + CLEAR,
    };
    for expand in [
        extra,
        extra + 24.0,
        extra + 56.0,
        extra + 96.0,
        extra + 160.0,
    ] {
        let ring = Ring {
            left: base.left - expand,
            right: base.right + expand,
            top: base.top - expand,
            bottom: base.bottom + expand,
        };
        let exit = ring_exit(sp, from, &ring);
        let entry = ring_exit(tp, to, &ring);
        let candidates: Vec<Vec<Point>> = ring_arcs(exit, entry, &ring)
            .into_iter()
            .map(|arc| {
                let mut all = vec![sp];
                all.extend(arc);
                all.push(tp);
                collapse(&all)
            })
            .filter(|points| route_is_clean(points, obstacles, tracks, strict))
            .collect();
        if !candidates.is_empty() {
            return Some(shortest(candidates));
        }
    }
    None
}

fn label_candidates(points: &[Point], label: &str) -> Vec<Rect> {
    let metrics = measure_multiline(label, FONT_SIZE_EDGE_LABEL, 500.0);
    let width = metrics.width + 16.0;
    let height = metrics.height + 16.0;
    let count = points.len().saturating_sub(1);
    let mut order: Vec<usize> = (0..count).collect();
    let center = (count as f64 - 1.0) / 2.0;
    order.sort_by(|&a, &b| {
        let ka = (a as f64 - center).abs();
        let kb = (b as f64 - center).abs();
        ka.partial_cmp(&kb).unwrap_or(std::cmp::Ordering::Equal)
    });
    let mut boxes: Vec<Rect> = Vec::new();
    for index in order {
        let a = points[index];
        let b = points[index + 1];
        let length = (b.x - a.x).hypot(b.y - a.y);
        let horizontal = (a.y - b.y).abs() < 0.5;
        for t in [0.5, 0.35, 0.65, 0.2, 0.8] {
            let cx = a.x + (b.x - a.x) * t;
            let cy = a.y + (b.y - a.y) * t;
            boxes.push(rect(cx - width / 2.0, cy - height - 4.0, width, height));
            boxes.push(rect(cx - width / 2.0, cy + 4.0, width, height));
            if !horizontal {
                boxes.push(rect(cx - width - 4.0, cy - height / 2.0, width, height));
                boxes.push(rect(cx + 4.0, cy - height / 2.0, width, height));
            }
            if length < width + 8.0 {
                break;
            }
        }
    }
    if boxes.is_empty() {
        let mid = points[points.len() / 2];
        boxes.push(rect(
            mid.x - width / 2.0,
            mid.y - height - 4.0,
            width,
            height,
        ));
    }
    boxes
}

fn place_label(points: &[Point], label: Option<&str>, obstacles: &[Rect]) -> Option<Rect> {
    let label = label.filter(|l| !l.is_empty())?;
    let candidates = label_candidates(points, label);
    let mut best = candidates[0];
    let mut best_penalty = f64::INFINITY;
    for b in &candidates {
        let penalty: f64 = obstacles.iter().map(|o| overlap_area(o, b)).sum();
        if penalty < best_penalty - 1e-9 {
            best = *b;
            best_penalty = penalty;
            if penalty == 0.0 {
                break;
            }
        }
    }
    Some(best)
}

fn routing_error(message: String, line: Option<u32>) -> Diagnostics {
    match line {
        Some(l) => diagnostic_at(codes::SWL_E_ROUTING, message, l, 0).into(),
        None => puzzle_dsl_core::diagnostic(codes::SWL_E_ROUTING, message).into(),
    }
}

pub struct RouteEdgesResult {
    pub edges: Vec<RoutedEdge>,
    pub rerouted_edges: usize,
    pub overlapping_edges: usize,
}

fn shape_name(shape: super::types::Shape) -> &'static str {
    shape.as_str()
}

#[allow(clippy::expect_used, reason = "invariant: key has a colon")]
fn fallback_offsets(
    diagram: &Diagram,
    layout: &SwimlaneLayout,
    planned: &HashMap<&str, &PlannedEdgeRoute>,
) -> HashMap<String, f64> {
    let by_id: HashMap<&str, usize> = layout
        .nodes
        .iter()
        .enumerate()
        .map(|(i, n)| (n.node.id.as_str(), i))
        .collect();
    let mut groups: IndexMap<String, Vec<usize>> = IndexMap::new();
    for (order, edge) in diagram.edges.iter().enumerate() {
        let (Some(&si), Some(&ti)) = (
            by_id.get(edge.source.as_str()),
            by_id.get(edge.target.as_str()),
        ) else {
            continue;
        };
        let Some(entry) = planned.get(edge.id.as_str()) else {
            continue;
        };
        let is_self = entry.self_loop;
        let source_key = format!("{}:{}", layout.nodes[si].node.id, side_char(entry.from));
        let target_key = format!("{}:{}", layout.nodes[ti].node.id, side_char(entry.to));
        groups.entry(source_key).or_default().push(order);
        if !is_self {
            groups.entry(target_key).or_default().push(order);
        }
    }
    let mut offsets = HashMap::new();
    for (key, order_list) in &groups {
        let idx = key.rfind(':').expect("key has a colon");
        let node_id = &key[..idx];
        let side = side_from_char(&key[idx + 1..]);
        let Some(&ni) = by_id.get(node_id) else {
            continue;
        };
        let mut list = order_list.clone();
        list.sort_unstable();
        let spread = side_port_offsets(list.len(), &layout.nodes[ni].box_, side);
        for (at, order) in list.iter().enumerate() {
            offsets.insert(
                format!(
                    "{}@{}:{}",
                    diagram.edges[*order].id,
                    node_id,
                    side_char(side)
                ),
                spread[at],
            );
        }
    }
    offsets
}

fn side_char(side: Side) -> &'static str {
    match side {
        Side::N => "N",
        Side::S => "S",
        Side::E => "E",
        Side::W => "W",
    }
}

fn side_from_char(s: &str) -> Side {
    match s {
        "N" => Side::N,
        "S" => Side::S,
        "E" => Side::E,
        _ => Side::W,
    }
}

/// `routeEdges`: every edge of the diagram, in order. `plan` has one entry per edge.
pub fn route_edges(
    diagram: &Diagram,
    layout: &SwimlaneLayout,
    plan: &[PlannedEdgeRoute],
) -> Result<RouteEdgesResult, Diagnostics> {
    let by_id: HashMap<&str, usize> = layout
        .nodes
        .iter()
        .enumerate()
        .map(|(i, n)| (n.node.id.as_str(), i))
        .collect();
    let planned: HashMap<&str, &PlannedEdgeRoute> =
        plan.iter().map(|p| (p.edge_id.as_str(), p)).collect();
    let offsets = fallback_offsets(diagram, layout, &planned);

    let mut tracks = TrackIndex::default();
    let mut placed_labels: Vec<Rect> = Vec::new();
    let mut routed: Vec<RoutedEdge> = Vec::new();
    let mut rerouted = 0usize;
    let mut overlapping = 0usize;
    let extra_gutter = 0.0;

    for edge in &diagram.edges {
        let (Some(&si), Some(&ti)) = (
            by_id.get(edge.source.as_str()),
            by_id.get(edge.target.as_str()),
        ) else {
            return Err(routing_error(
                format!("Missing endpoint for {}", edge.id),
                Some(edge.span.line),
            ));
        };
        let source = &layout.nodes[si];
        let target = &layout.nodes[ti];
        let Some(entry) = planned.get(edge.id.as_str()).copied() else {
            return Err(routing_error(
                format!("Missing route plan for {}", edge.id),
                Some(edge.span.line),
            ));
        };
        let is_self = entry.self_loop;
        let is_feedback = entry.feedback;
        let (from, to) = (entry.from, entry.to);

        let mut others: Vec<Rect> = layout
            .nodes
            .iter()
            .filter(|n| n.node.id != source.node.id && n.node.id != target.node.id)
            .map(|n| inflate(&n.box_, CLEAR))
            .collect();
        others.extend(placed_labels.iter().copied());
        let mut keep_out = others.clone();
        keep_out.push(inflate(&source.box_, ENDPOINT_PAD));
        keep_out.push(inflate(&target.box_, ENDPOINT_PAD));
        let mut label_obstacles = others.clone();
        label_obstacles.push(inflate(&source.box_, 2.0));
        label_obstacles.push(inflate(&target.box_, 2.0));

        if is_self {
            let offset = offsets
                .get(&format!(
                    "{}@{}:{}",
                    edge.id,
                    source.node.id,
                    side_char(from)
                ))
                .copied()
                .unwrap_or(0.0);
            let sp = round_point(entry.from_port.unwrap_or_else(|| {
                side_port(&source.box_, from, shape_name(source.node.shape), offset)
            }));
            let tp = round_point(entry.to_port.unwrap_or_else(|| {
                side_port(&target.box_, to, shape_name(target.node.shape), 0.0)
            }));
            let mut points =
                self_loop(sp, from, tp, to, &source.box_, &others, Some(&tracks), true);
            let mut relaxed = false;
            if points.is_none() {
                points = self_loop(
                    sp,
                    from,
                    tp,
                    to,
                    &source.box_,
                    &others,
                    Some(&tracks),
                    false,
                );
                relaxed = points.is_some();
            }
            let Some(points) = points else {
                return Err(routing_error(
                    format!("SWL_E_ROUTING: no collision-free self-loop for {}", edge.id),
                    Some(edge.span.line),
                ));
            };
            let label_box = place_label(&points, edge.label.as_deref(), &label_obstacles);
            if let Some(b) = label_box {
                placed_labels.push(b);
            }
            tracks.add(&points);
            rerouted += 1;
            if relaxed {
                overlapping += 1;
            }
            routed.push(RoutedEdge {
                edge: edge.clone(),
                points: points.into_iter().map(round_point).collect(),
                label_box,
            });
            continue;
        }

        let off_s = offsets
            .get(&format!(
                "{}@{}:{}",
                edge.id,
                source.node.id,
                side_char(from)
            ))
            .copied()
            .unwrap_or(0.0);
        let off_t = offsets
            .get(&format!("{}@{}:{}", edge.id, target.node.id, side_char(to)))
            .copied()
            .unwrap_or(0.0);
        let sp = round_point(entry.from_port.unwrap_or_else(|| {
            side_port(&source.box_, from, shape_name(source.node.shape), off_s)
        }));
        let tp =
            round_point(entry.to_port.unwrap_or_else(|| {
                side_port(&target.box_, to, shape_name(target.node.shape), off_t)
            }));
        let s_stub = round_point(outer_stub(sp, from, stub_distance(sp, from, &source.box_)));
        let t_stub = round_point(outer_stub(tp, to, stub_distance(tp, to, &target.box_)));

        let elk_points = if is_feedback {
            None
        } else {
            entry
                .elk_points
                .as_deref()
                .and_then(|p| normalize_elk_section(p, sp, tp))
        };
        if let Some(elk_points) = elk_points
            && route_is_clean(&elk_points, &others, Some(&tracks), true)
        {
            let label_box = place_label(&elk_points, edge.label.as_deref(), &label_obstacles);
            if let Some(b) = label_box {
                placed_labels.push(b);
            }
            tracks.add(&elk_points);
            routed.push(RoutedEdge {
                edge: edge.clone(),
                points: elk_points.into_iter().map(round_point).collect(),
                label_box,
            });
            continue;
        }

        let mut gutter = extra_gutter;
        if is_feedback {
            gutter = f64::max(gutter, 28.0);
        }
        let gutters = [
            gutter,
            gutter + 24.0,
            gutter + 48.0,
            gutter + 80.0,
            gutter + 140.0,
        ];
        let own_bounds = [inflate(&source.box_, 2.0), inflate(&target.box_, 2.0)];
        let mut points: Option<Vec<Point>> = None;
        let mut relaxed = false;
        for strict in [true, false] {
            for gutter_pad in gutters {
                let (mut xs, mut ys) = channel_axes(layout, si, ti, gutter_pad);
                xs.push(s_stub.x);
                xs.push(t_stub.x);
                ys.push(s_stub.y);
                ys.push(t_stub.y);
                let Some(mid) =
                    find_orthogonal_path(s_stub, t_stub, &keep_out, &xs, &ys, Some(&tracks))
                else {
                    continue;
                };
                let mut all = vec![sp];
                all.extend(mid);
                all.push(tp);
                let candidate = collapse(&all);
                if route_is_clean(&candidate, &others, Some(&tracks), strict) {
                    points = Some(candidate);
                    relaxed = !strict;
                    break;
                }
            }
            if points.is_some() {
                break;
            }
            let mut bounds = others.clone();
            bounds.extend(own_bounds);
            points = hull_fallback(
                sp,
                from,
                tp,
                to,
                &others,
                f64::max(gutter, 28.0),
                Some(&tracks),
                strict,
                &bounds,
            );
            if points.is_some() {
                relaxed = !strict;
                break;
            }
        }
        let Some(points) = points else {
            return Err(routing_error(
                format!(
                    "SWL_E_ROUTING: no collision-free route for {} ({}->{})",
                    edge.id, edge.source, edge.target
                ),
                Some(edge.span.line),
            ));
        };
        rerouted += 1;
        if relaxed {
            overlapping += 1;
        }
        let label_box = place_label(&points, edge.label.as_deref(), &label_obstacles);
        if let Some(b) = label_box {
            placed_labels.push(b);
        }
        tracks.add(&points);
        routed.push(RoutedEdge {
            edge: edge.clone(),
            points: points.into_iter().map(round_point).collect(),
            label_box,
        });
    }
    Ok(RouteEdgesResult {
        edges: routed,
        rerouted_edges: rerouted,
        overlapping_edges: overlapping,
    })
}

fn normalize_elk_section(points: &[Point], sp: Point, tp: Point) -> Option<Vec<Point>> {
    if points.len() < 2 {
        return None;
    }
    let mut all = vec![sp];
    all.extend_from_slice(&points[1..points.len() - 1]);
    all.push(tp);
    if all.iter().any(|p| !p.x.is_finite() || !p.y.is_finite()) {
        return None;
    }
    for w in all.windows(2) {
        let horizontal = (w[0].y - w[1].y).abs() < 0.75;
        let vertical = (w[0].x - w[1].x).abs() < 0.75;
        if !horizontal && !vertical {
            return None;
        }
    }
    Some(collapse(&all).into_iter().map(round_point).collect())
}
