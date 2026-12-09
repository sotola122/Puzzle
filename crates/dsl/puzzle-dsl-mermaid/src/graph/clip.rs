// Ported from sotola122/beautiful-mermaid src/shape-clipping.ts (MIT, Copyright (c) 2026 Craft
// Docs; fork maintained by sotola122).

//! Clips edge end points to the outline of non-rectangular shapes.

use super::types::{NodeShape, Point, PositionedNode};

/// `clipEdgeToShape`: a new point list with the start (or end) clipped to the shape.
pub fn clip_edge_to_shape(points: &[Point], node: &PositionedNode, is_start: bool) -> Vec<Point> {
    if points.len() < 2 {
        return points.to_vec();
    }
    if matches!(
        node.shape,
        NodeShape::Rectangle | NodeShape::Rounded | NodeShape::Stadium
    ) {
        return points.to_vec();
    }
    let mut result = points.to_vec();
    if node.shape == NodeShape::Diamond {
        if is_start {
            result[0] = clip_to_diamond(points[0], points[1], node);
        } else {
            let last = points.len() - 1;
            result[last] = clip_to_diamond(points[last], points[last - 1], node);
        }
    }
    result
}

fn clip_to_diamond(endpoint: Point, adjacent: Point, node: &PositionedNode) -> Point {
    let cx = node.x + node.width / 2.0;
    let cy = node.y + node.height / 2.0;

    let top = Point { x: cx, y: node.y };
    let right = Point {
        x: node.x + node.width,
        y: cy,
    };
    let bottom = Point {
        x: cx,
        y: node.y + node.height,
    };
    let left = Point { x: node.x, y: cy };

    let dx = endpoint.x - adjacent.x;
    let dy = endpoint.y - adjacent.y;
    let is_vertical = dx.abs() < dy.abs();

    if is_vertical {
        let ray_x = endpoint.x;
        if dy > 0.0 {
            if ray_x <= cx {
                intersect_vertical(ray_x, left, top).unwrap_or(top)
            } else {
                intersect_vertical(ray_x, top, right).unwrap_or(top)
            }
        } else if ray_x <= cx {
            intersect_vertical(ray_x, bottom, left).unwrap_or(bottom)
        } else {
            intersect_vertical(ray_x, right, bottom).unwrap_or(bottom)
        }
    } else {
        let ray_y = endpoint.y;
        if dx > 0.0 {
            if ray_y <= cy {
                intersect_horizontal(ray_y, top, left).unwrap_or(left)
            } else {
                intersect_horizontal(ray_y, left, bottom).unwrap_or(left)
            }
        } else if ray_y <= cy {
            intersect_horizontal(ray_y, top, right).unwrap_or(right)
        } else {
            intersect_horizontal(ray_y, right, bottom).unwrap_or(right)
        }
    }
}

fn intersect_horizontal(ray_y: f64, p1: Point, p2: Point) -> Option<Point> {
    let dy = p2.y - p1.y;
    if dy.abs() < 0.001 {
        return None;
    }
    let t = (ray_y - p1.y) / dy;
    if !(0.0..=1.0).contains(&t) {
        return None;
    }
    Some(Point {
        x: p1.x + t * (p2.x - p1.x),
        y: ray_y,
    })
}

fn intersect_vertical(ray_x: f64, p1: Point, p2: Point) -> Option<Point> {
    let dx = p2.x - p1.x;
    if dx.abs() < 0.001 {
        return None;
    }
    let t = (ray_x - p1.x) / dx;
    if !(0.0..=1.0).contains(&t) {
        return None;
    }
    Some(Point {
        x: ray_x,
        y: p1.y + t * (p2.y - p1.y),
    })
}
