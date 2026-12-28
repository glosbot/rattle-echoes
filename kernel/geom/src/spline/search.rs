// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Finding places on curves and surfaces: the hull of the points of a piece says what the piece cannot reach, and only
//! the rest is cut finer.

use super::net::{Piece, bounds, outside};
use num::Vec3;
use std::cmp::Ordering;
use std::collections::BinaryHeap;

/// A part of a spline that still has to be searched.
#[derive(Clone, Debug)]
pub enum Node {
    /// A block of whole pieces in the boxes of a `Finder`.
    Block {
        level: usize,
        i: usize,
        j: usize,
        low: Vec3,
        high: Vec3,
    },
    Piece(Piece),
}

struct Entry {
    bound: f64,
    /// Equal bounds are taken in the order in which they came
    number: usize,
    node: Node,
}

impl PartialEq for Entry {
    fn eq(&self, other: &Entry) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for Entry {}

impl PartialOrd for Entry {
    fn partial_cmp(&self, other: &Entry) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Entry {
    /// The heap gives its largest entry first: the one with the smallest bound.
    fn cmp(&self, other: &Entry) -> Ordering {
        other.bound.total_cmp(&self.bound).then(other.number.cmp(&self.number))
    }
}

/// No point of the piece is nearer to p than this.
fn least_distance(node: &Node, p: Vec3) -> f64 {
    match node {
        Node::Block { low, high, .. } => outside(*low, *high, p),
        Node::Piece(piece) => {
            let hull = piece.hull();
            let (low, high) = bounds(&hull);
            let middle = hull.iter().fold(Vec3::ZERO, |sum, &q| sum + q) / hull.len() as f64;
            let ahead = match (middle - p).unit() {
                Some(direction) => hull.iter().map(|&q| (q - p).dot(direction)).fold(f64::INFINITY, f64::min),
                None => 0.0,
            };
            ahead.max(outside(low, high, p))
        }
    }
}

/// The nearest place of all, as u, v and the distance. `polish` walks downhill from a place, `open` gives the parts of
/// a block. A place that is less than 1e-6 mm nearer than the answer may be missed.
pub fn nearest(
    start: Vec<Node>,
    p: Vec3,
    polish: &dyn Fn(f64, f64) -> (f64, f64, f64),
    open: &dyn Fn(&Node) -> Vec<Node>,
) -> (f64, f64, f64) {
    let mut best = (0.0, 0.0, f64::INFINITY);
    let mut slack = 1e-6;
    let mut number = 0;
    let mut heap = BinaryHeap::new();
    for node in start {
        heap.push(Entry { bound: least_distance(&node, p), number, node });
        number += 1;
    }
    let mut seen = 0;
    while let Some(entry) = heap.pop() {
        if entry.bound >= best.2 - slack {
            break;
        }
        seen += 1;
        if seen % 2048 == 0 {
            // Many places are equally near, as around the middle of a ball
            slack *= 4.0;
        }
        let parts = match entry.node {
            Node::Block { .. } => open(&entry.node),
            Node::Piece(piece) => {
                let halves = piece.halves();
                // The second half begins at a place inside. Nothing is won by walking from one that is farther away than
                // the best one: a better place that hides here shows itself in a smaller part.
                let inside = &halves[1];
                if (inside.net[0].point() - p).length() < best.2 {
                    let found = polish(inside.window[0], inside.window[2]);
                    if found.2 < best.2 {
                        best = found;
                    }
                }
                halves.into_iter().map(Node::Piece).collect()
            }
        };
        for node in parts {
            let bound = least_distance(&node, p).max(entry.bound);
            if bound < best.2 - slack {
                heap.push(Entry { bound, number, node });
                number += 1;
            }
        }
    }
    best
}

/// Does the hull reach more than `slack` out of the box?
pub fn sticks_out(piece: &Piece, low: Vec3, high: Vec3, slack: f64) -> bool {
    piece.net.iter().any(|q| {
        let p = q.point();
        p.x < low.x - slack
            || p.y < low.y - slack
            || p.z < low.z - slack
            || p.x > high.x + slack
            || p.y > high.y + slack
            || p.z > high.z + slack
    })
}

/// The directions in which a piece can run along u or v: every derivative is a sum of these with positive factors.
///
/// With weights the derivative of P / w has the numerator P' w - P w'. Written out in the points it is a positive sum of
/// the ways from each point to each one further along, taken in pairs of rows.
pub fn ways(piece: &Piece, along_u: bool) -> Vec<Vec3> {
    let (count, rows) = if along_u { (piece.count_u, piece.count_v) } else { (piece.count_v, piece.count_u) };
    let at = |i: usize, row: usize| piece.net[if along_u { i * piece.count_v + row } else { row * piece.count_v + i }];
    let mut result = Vec::new();
    if piece.net.iter().all(|q| q.w == piece.net[0].w) {
        for row in 0..rows {
            for i in 1..count {
                result.push(at(i, row).p - at(i - 1, row).p);
            }
        }
        return result;
    }
    for i in 0..count {
        for j in i + 1..count {
            for k in 0..rows {
                for l in k..rows {
                    let (a, b, c, d) = (at(i, k), at(j, l), at(i, l), at(j, k));
                    result.push((b.point() - a.point()) * (a.w * b.w) + (d.point() - c.point()) * (c.w * d.w));
                }
            }
        }
    }
    result
}

/// The middle direction of vectors and the largest angle to it. `None` when they have none or fill half of all
/// directions. Vectors that are nothing but rounding count as nothing.
pub fn cone(ways: &[Vec3]) -> Option<(Vec3, f64)> {
    let longest = ways.iter().map(|w| w.length()).fold(0.0, f64::max);
    if longest == 0.0 {
        return None;
    }
    let real = |w: &&Vec3| w.length() > 1e-10 * longest;
    let middle = ways.iter().filter(real).fold(Vec3::ZERO, |sum, &w| sum + w / w.length()).unit()?;
    let angle = ways.iter().filter(real).map(|w| w.cross(middle).length().atan2(w.dot(middle))).fold(0.0, f64::max);
    if angle < 1.5 { Some((middle, angle)) } else { None }
}

/// Small pieces within `limit` of p that can hold a place where the distance to p stops falling along u and v. Each is
/// nearly straight.
pub fn slopes(start: Vec<Piece>, p: Vec3, limit: f64) -> Vec<Piece> {
    let mut result = Vec::new();
    let mut waiting: Vec<(Piece, usize)> = start.into_iter().rev().map(|piece| (piece, 0)).collect();
    while let Some((piece, depth)) = waiting.pop() {
        if least_distance(&Node::Piece(piece.clone()), p) > limit {
            continue;
        }
        let away: Vec<Vec3> = piece.net.iter().map(|q| q.point() - p).collect();
        let mut calm = true;
        let mut steep = false;
        for along_u in [true, false] {
            if !along_u && piece.count_v == 1 {
                continue;
            }
            let ways = ways(&piece, along_u);
            let (mut low, mut high) = (f64::INFINITY, f64::NEG_INFINITY);
            for a in &away {
                for w in &ways {
                    let slope = a.dot(*w);
                    low = low.min(slope);
                    high = high.max(slope);
                }
            }
            steep = steep || low > 0.0 || high < 0.0;
            // A piece that is only a point runs nowhere
            let short = ways.iter().all(|way| way.length() < 1e-9);
            calm = calm && (short || cone(&ways).is_some_and(|(_, angle)| angle < 0.2));
        }
        if steep {
            continue;
        }
        if (calm && depth >= 2) || depth > 24 {
            result.push(piece);
            continue;
        }
        let [one, two] = piece.halves();
        waiting.push((two, depth + 1));
        waiting.push((one, depth + 1));
    }
    result
}
