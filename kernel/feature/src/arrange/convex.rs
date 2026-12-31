// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Convex polygons: cutting a polygon with holes into them, their sums, and the border of their union.

use area2d::triangulate;
use num::{Error, Result, Vec2, side_of_line};
use std::cmp::Ordering;
use std::collections::BTreeMap;

/// A point this deep inside a polygon counts as inside, in millimetres. Below it the point is on the border.
pub const DEEP: f64 = 1e-7;

/// A convex polygon, counter-clockwise.
pub struct Convex {
    pub points: Vec<Vec2>,
    /// For each side the outward normal of length 1 and the height of the side along it.
    sides: Vec<(Vec2, f64)>,
    pub low: Vec2,
    pub high: Vec2,
}

impl Convex {
    pub fn new(points: Vec<Vec2>) -> Convex {
        let mut low = points[0];
        let mut high = points[0];
        for p in &points {
            low = Vec2::new(low.x.min(p.x), low.y.min(p.y));
            high = Vec2::new(high.x.max(p.x), high.y.max(p.y));
        }
        let sides = (0..points.len())
            .filter_map(|i| {
                let (a, b) = (points[i], points[(i + 1) % points.len()]);
                let way = b - a;
                let length = way.length();
                (length > 0.0).then(|| {
                    let normal = Vec2::new(way.y, -way.x) * (1.0 / length);
                    (normal, normal.dot(a))
                })
            })
            .collect();
        Convex { points, sides, low, high }
    }

    /// Whether the point lies inside, deeper than [`DEEP`].
    pub fn holds(&self, p: Vec2) -> bool {
        p.x > self.low.x + DEEP
            && p.x < self.high.x - DEEP
            && p.y > self.low.y + DEEP
            && p.y < self.high.y - DEEP
            && self.sides.iter().all(|(normal, height)| normal.dot(p) - height < -DEEP)
    }

    /// The part of the piece from `a` to `b` that lies inside, as shares of the way.
    fn inside(&self, a: Vec2, b: Vec2) -> Option<(f64, f64)> {
        let (mut from, mut to) = (0.0_f64, 1.0_f64);
        for (normal, height) in &self.sides {
            // Inside this side where start + t * change < 0.
            let start = normal.dot(a) - height + DEEP;
            let change = normal.dot(b - a);
            if change.abs() < 1e-12 {
                if start >= 0.0 {
                    return None;
                }
            } else if change > 0.0 {
                to = to.min(-start / change);
            } else {
                from = from.max(-start / change);
            }
            if from >= to {
                return None;
            }
        }
        Some((from, to))
    }
}

/// The parts of the sides of the polygons that lie inside none of them: the border of their union, with every place
/// where two sides of it cross as an end of its pieces.
pub fn border_of(polygons: &[Convex]) -> Vec<[Vec2; 2]> {
    let mut border = Vec::new();
    let mut hidden: Vec<(f64, f64)> = Vec::new();
    for (i, polygon) in polygons.iter().enumerate() {
        let count = polygon.points.len();
        // A segment, as the border of a plate gives it, has two sides that are one.
        for k in 0..if count == 2 { 1 } else { count } {
            let (a, b) = (polygon.points[k], polygon.points[(k + 1) % count]);
            hidden.clear();
            let (low, high) = (Vec2::new(a.x.min(b.x), a.y.min(b.y)), Vec2::new(a.x.max(b.x), a.y.max(b.y)));
            for (j, other) in polygons.iter().enumerate() {
                if j != i
                    && other.low.x < high.x + DEEP
                    && other.high.x > low.x - DEEP
                    && other.low.y < high.y + DEEP
                    && other.high.y > low.y - DEEP
                    && let Some(range) = other.inside(a, b)
                    && add(&mut hidden, range)
                {
                    break;
                }
            }
            let way = b - a;
            let mut done = 0.0;
            for &(from, to) in &hidden {
                if from > done {
                    border.push([a + way * done, a + way * from]);
                }
                done = f64::max(done, to);
            }
            if done < 1.0 {
                border.push([a + way * done, if done == 0.0 { b } else { a + way * 1.0 }]);
            }
        }
    }
    border
}

/// Adds a range to ranges that are apart and in order. True when they cover all from 0 to 1: then nothing is left
/// of the side, and the other polygons need no look.
fn add(ranges: &mut Vec<(f64, f64)>, (mut from, mut to): (f64, f64)) -> bool {
    let first = ranges.partition_point(|r| r.1 < from);
    let behind = ranges.partition_point(|r| r.0 <= to);
    if first < behind {
        from = from.min(ranges[first].0);
        to = to.max(ranges[behind - 1].1);
    }
    ranges.splice(first..behind, [(from, to)]);
    from <= 0.0 && to >= 1.0
}

/// The sum of two convex polygons: all p + q. Both counter-clockwise; a segment is one of two points.
pub fn sum(a: &[Vec2], b: &[Vec2]) -> Vec<Vec2> {
    let lowest = |points: &[Vec2]| {
        let lower = |p: &Vec2, q: &Vec2| p.y.total_cmp(&q.y).then(p.x.total_cmp(&q.x));
        points.iter().copied().min_by(lower).unwrap_or(Vec2::new(0.0, 0.0))
    };
    let mut ways: Vec<Vec2> = Vec::with_capacity(a.len() + b.len());
    for points in [a, b] {
        for i in 0..points.len() {
            ways.push(points[(i + 1) % points.len()] - points[i]);
        }
    }
    // By their angle from the direction of x.
    let half = |v: &Vec2| v.y < 0.0 || (v.y == 0.0 && v.x < 0.0);
    ways.sort_by(|u, v| half(u).cmp(&half(v)).then_with(|| v.cross(*u).total_cmp(&0.0)));
    let mut p = lowest(a) + lowest(b);
    let mut points: Vec<Vec2> = Vec::with_capacity(ways.len());
    for way in ways {
        if way.length() < 1e-12 {
            continue;
        }
        // Ways in one direction make one side.
        if let [.., before, last] = points[..] {
            let old = last - before;
            if (last - p).length() < 1e-12 && old.cross(way).abs() <= 1e-12 * old.length() * way.length() {
                points.pop();
            }
        }
        points.push(p);
        p = p + way;
    }
    points
}

/// A disc around 0 with sides that touch the circle of this radius, four of them square to the axes.
pub fn disc(radius: f64) -> Vec<Vec2> {
    // So many sides that the corners stand at most 0.01 mm over the circle, from 16 to 64, a multiple of 8.
    let sides = (std::f64::consts::PI / (2.0 * 0.01 / radius.max(0.01)).sqrt()).ceil().clamp(16.0, 64.0) as usize;
    let sides = sides.div_ceil(8) * 8;
    let turn = std::f64::consts::TAU / sides as f64;
    let corner = radius / (turn / 2.0).cos();
    let mut points: Vec<Vec2> = (0..sides)
        .map(|k| {
            let (sin, cos) = ((k as f64 + 0.5) * turn).sin_cos();
            Vec2::new(corner * cos, corner * sin)
        })
        .collect();
    // The corners beside an axis lie exactly at the radius.
    for p in &mut points {
        for c in [&mut p.x, &mut p.y] {
            if (c.abs() - radius).abs() < 1e-9 * radius {
                *c = radius.copysign(*c);
            }
        }
    }
    points
}

/// Cuts the area between the loops (outer counter-clockwise, holes clockwise) into convex polygons: triangles, and then
/// every side between two of them is taken away where the two together stay convex (Hertel and Mehlhorn, 1983).
pub fn pieces(loops: &[Vec<Vec2>]) -> Result<Vec<Vec<Vec2>>> {
    let mut points = Vec::new();
    let mut numbers = Vec::new();
    for ring in loops {
        let from = points.len() as u32;
        points.extend_from_slice(ring);
        numbers.push((from..points.len() as u32).collect::<Vec<u32>>());
    }
    let found = triangulate(&points, &numbers)?;
    if found.fault > 1e-6 {
        return Err(Error::limit("an outline is thinner than the tolerance of its polygons"));
    }
    let turns = |a: u32, b: u32, c: u32| side_of_line(points[a as usize], points[b as usize], points[c as usize]);
    let mut polygons: Vec<Vec<u32>> = found.triangles.iter().map(|t| t.to_vec()).collect();
    // Which polygon has the side from a to b.
    let mut owner = BTreeMap::new();
    for (i, polygon) in polygons.iter().enumerate() {
        for k in 0..polygon.len() {
            owner.insert((polygon[k], polygon[(k + 1) % polygon.len()]), i);
        }
    }
    let sides: Vec<(u32, u32)> = owner.keys().copied().filter(|&(a, b)| a < b).collect();
    for (a, b) in sides {
        let (Some(&one), Some(&two)) = (owner.get(&(a, b)), owner.get(&(b, a))) else { continue };
        if one == two {
            continue;
        }
        // Both ways start behind the side: `one` from b round to a, `two` from a round to b.
        let start = |polygon: &[u32], from: u32| polygon.iter().position(|&p| p == from).unwrap_or(0);
        let mut first = polygons[one].clone();
        first.rotate_left(start(&polygons[one], b));
        let mut second = polygons[two].clone();
        second.rotate_left(start(&polygons[two], a));
        let (n, m) = (first.len(), second.len());
        let convex =
            turns(first[n - 2], a, second[1]) != Ordering::Less && turns(second[m - 2], b, first[1]) != Ordering::Less;
        if !convex {
            continue;
        }
        let mut whole = first;
        whole.extend_from_slice(&second[1..m - 1]);
        owner.remove(&(a, b));
        owner.remove(&(b, a));
        for k in 0..whole.len() {
            owner.insert((whole[k], whole[(k + 1) % whole.len()]), one);
        }
        polygons[one] = whole;
        polygons[two] = Vec::new();
    }
    let mut result = Vec::new();
    for polygon in polygons.into_iter().filter(|p| !p.is_empty()) {
        // Corners in the middle of a side do nothing.
        let n = polygon.len();
        let kept: Vec<Vec2> = (0..n)
            .filter(|&k| turns(polygon[(k + n - 1) % n], polygon[k], polygon[(k + 1) % n]) == Ordering::Greater)
            .map(|k| points[polygon[k] as usize])
            .collect();
        if kept.len() >= 3 {
            result.push(kept);
        }
    }
    Ok(result)
}
