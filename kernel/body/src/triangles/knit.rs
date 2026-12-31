// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The points and pieces of a regular net between its rows.

use super::part::{OWN, Part, Spot};
use super::wanted::{Pattern, size};
use super::work::pieces;
use geom::Surface;
use num::Vec3;

/// Rows from this many points on are worked out on several processors.
const MANY: usize = 20_000;

/// A point of a row: along it, and its number in `Part::spots`.
#[derive(Clone, Copy, Debug)]
struct Node {
    a: f64,
    spot: u32,
}

/// A surface with the parameter that goes along the rows first.
pub(super) struct Way<'a> {
    pub surface: &'a Surface,
    /// 0 when u runs along the rows.
    pub along: usize,
    pub period: f64,
}

impl Way<'_> {
    pub fn parameters(&self, a: f64, c: f64) -> [f64; 2] {
        let mut at = if self.along == 0 { [a, c] } else { [c, a] };
        if let Surface::Spline(spline) = self.surface {
            for (axis, (low, high)) in [spline.domain_u(), spline.domain_v()].into_iter().enumerate() {
                if axis == self.along && self.period > 0.0 && !(low..=high).contains(&at[axis]) {
                    at[axis] = low + (at[axis] - low).rem_euclid(high - low);
                }
                at[axis] = at[axis].clamp(low, high);
            }
        }
        at
    }

    pub fn point(&self, a: f64, c: f64) -> (Vec3, Option<Vec3>) {
        let [u, v] = self.parameters(a, c);
        self.surface.point_and_normal(u, v)
    }

    /// The first and second derivatives along a, then those along c.
    pub fn slopes(&self, a: f64, c: f64) -> [[Vec3; 2]; 2] {
        let [u, v] = self.parameters(a, c);
        let d = self.surface.derivatives(u, v);
        if self.along == 0 { [[d.u, d.uu], [d.v, d.vv]] } else { [[d.v, d.vv], [d.u, d.uu]] }
    }
}

/// Makes the points of the rows and the pieces between them. `border` gives the number of a point on an edge.
#[expect(clippy::too_many_arguments, reason = "one place that all regular nets go through")]
pub(super) fn put_together(
    way: &Way,
    rows: &[Vec<(f64, f64)>],
    border: &(dyn Fn(usize, usize) -> Option<u32> + Sync),
    points: &[Vec3],
    closed: bool,
    side: f64,
    pattern: Pattern,
    threads: usize,
) -> Part {
    let last = rows.len() - 1;
    // A surface that closes across the rows has the first row again as its last one
    let again = closed && last > 0 && border(0, 0).is_none() && rows[0].len() > 1 && rows[last].len() > 1 && {
        let a = way.point(rows[0][0].0, rows[0][0].1).0;
        let b = way.point(rows[last][0].0, rows[last][0].1).0;
        size(a - b) < 1e-6 && border(last, 0).is_none()
    };
    // Where each row begins among the corners, and among the points of the face alone
    let (mut spots, mut own) = (vec![0u32], vec![0u32]);
    for (row, nodes) in rows.iter().enumerate() {
        spots.push(spots[row] + nodes.len() as u32);
        let has_own = border(row, 0).is_none() || !closed;
        let count = if row == last && again || !has_own {
            0
        } else if closed && nodes.len() > 1 {
            nodes.len() - 1
        } else {
            (0..nodes.len()).filter(|i| border(row, *i).is_none()).count()
        };
        own.push(own[row] + count as u32);
    }
    let each = (MANY / rows[last / 2].len().max(1)).max(1);
    let made = pieces(rows.len(), each, threads, |range| {
        let mut places: Vec<Vec3> = Vec::new();
        let mut corners: Vec<Spot> = Vec::new();
        for row in range {
            let nodes = &rows[row];
            let mut next = own[row];
            for (i, &(a, c)) in nodes.iter().enumerate() {
                let is_last = closed && i > 0 && i + 1 == nodes.len();
                let (place, normal) = way.point(a, c);
                // At a tip the normal is that of the first row beside it
                let normal = normal.or_else(|| way.point(a, c + (rows[last / 2][0].1 - c) * 1e-4).1);
                let point = match border(row, i) {
                    Some(number) => number,
                    None if row == last && again => {
                        let count = nodes.len() as u32 - 1;
                        OWN | (own[0] + i as u32 % count)
                    }
                    None if is_last => OWN | own[row],
                    None => {
                        places.push(place);
                        next += 1;
                        OWN | (next - 1)
                    }
                };
                corners.push(Spot { point, normal: normal.unwrap_or(Vec3::ZERO), at: way.raw(a, c) });
            }
        }
        (places, corners)
    });
    let mut part = Part::default();
    for (places, corners) in made {
        part.own.extend(places);
        part.spots.extend(corners);
    }
    let quads = matches!(pattern, Pattern::Quads { .. });
    let strips = pieces(last, each, threads, |range| {
        let (mut triangles, mut quad) = (Vec::new(), Vec::new());
        let row = |k: usize| -> Vec<Node> {
            rows[k].iter().enumerate().map(|(i, (a, _))| Node { a: *a, spot: spots[k] + i as u32 }).collect()
        };
        for k in range {
            let (lower, upper) = (row(k), row(k + 1));
            let place = |node: &Node| part.place(points, node.spot);
            strip(&lower, &upper, quads, closed, &place, &mut triangles, &mut quad);
        }
        if side < 0.0 {
            triangles.iter_mut().for_each(|t: &mut [u32; 3]| t.swap(1, 2));
            quad.iter_mut().for_each(|q: &mut [u32; 4]| q.swap(1, 3));
        }
        (triangles, quad)
    });
    let count = strips.iter().map(|strip| strip.0.len()).sum();
    part.triangles.reserve_exact(count);
    for (triangles, quad) in strips {
        part.triangles.extend(triangles);
        part.quads.extend(quad);
    }
    // At a tip every triangle has a corner with its own direction
    for row in [0, last] {
        if rows[row].len() == 1 {
            tip(way, &mut part, spots[row]);
        }
    }
    part
}

impl Way<'_> {
    /// The parameters as they are on the unrolled surface.
    fn raw(&self, a: f64, c: f64) -> [f64; 2] {
        if self.along == 0 { [a, c] } else { [c, a] }
    }
}

/// Gives each triangle at a tip a corner of its own there, with the direction of its middle.
fn tip(way: &Way, part: &mut Part, spot: u32) {
    let old = part.spots[spot as usize];
    for t in 0..part.triangles.len() {
        let corners = part.triangles[t];
        let Some(k) = corners.iter().position(|corner| *corner == spot) else { continue };
        let others = [corners[(k + 1) % 3], corners[(k + 2) % 3]].map(|i| part.spots[i as usize]);
        let mut at = old.at;
        at[way.along] = (others[0].at[way.along] + others[1].at[way.along]) * 0.5;
        let beside = {
            let across = 1 - way.along;
            let mut beside = at;
            beside[across] += (others[0].at[across] - at[across]) * 1e-3;
            beside
        };
        let normal = match way.surface {
            Surface::Cone { .. } => way.surface.normal(beside[0], beside[1]),
            _ => way.surface.normal(at[0], at[1]).or_else(|| way.surface.normal(beside[0], beside[1])),
        };
        part.spots.push(Spot { point: old.point, normal: normal.unwrap_or(old.normal), at });
        part.triangles[t][k] = part.spots.len() as u32 - 1;
    }
}

/// The pieces between two rows. The row whose next step has its middle first takes that step.
fn strip(
    lower: &[Node],
    upper: &[Node],
    quads: bool,
    closed: bool,
    place: &dyn Fn(&Node) -> Vec3,
    triangles: &mut Vec<[u32; 3]>,
    quad: &mut Vec<[u32; 4]>,
) {
    let fits = lower.len() == upper.len() && lower.len() > 1 && {
        let step = (lower[lower.len() - 1].a - lower[0].a).abs() / (lower.len() - 1) as f64;
        !closed || lower.iter().zip(upper).all(|(a, b)| (a.a - b.a).abs() < 0.35 * step)
    };
    if fits {
        for i in 0..lower.len() - 1 {
            let [a, b, c, d] = [&lower[i], &lower[i + 1], &upper[i + 1], &upper[i]];
            if quads {
                quad.push([a.spot, b.spot, c.spot, d.spot]);
                continue;
            }
            let (one, other) = (place(c) - place(a), place(d) - place(b));
            // Of two equally long ways always the same one
            if one.dot(one) <= other.dot(other) * (1.0 + 1e-9) {
                triangles.extend([[a.spot, b.spot, c.spot], [a.spot, c.spot, d.spot]]);
            } else {
                triangles.extend([[a.spot, b.spot, d.spot], [b.spot, c.spot, d.spot]]);
            }
        }
        return;
    }
    let middle = |row: &[Node], i: usize| row[i].a + row[i + 1].a;
    let (mut i, mut j) = (0, 0);
    while i + 1 < lower.len() || j + 1 < upper.len() {
        if j + 1 == upper.len() || i + 1 < lower.len() && middle(lower, i) <= middle(upper, j) {
            triangles.push([lower[i].spot, lower[i + 1].spot, upper[j].spot]);
            i += 1;
        } else {
            triangles.push([lower[i].spot, upper[j + 1].spot, upper[j].spot]);
            j += 1;
        }
    }
}
