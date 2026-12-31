// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

use super::path::Path;
use super::skin::Piece;
use super::{SAME, missing};
use body::{Body, Mesh};
use num::{Error, Result, Vec2, Vec3};
use std::f64::consts::TAU;

/// Points beside each other along the path, with their parameters, rising. In a full circle the first one follows the
/// last one again. A row that lies on the axis is a single point.
#[derive(Clone, Debug)]
pub(crate) struct Row {
    pub at: Vec<f64>,
    points: Vec<u32>,
}

/// A closed body around an edge that is being made: rows along the edge, strips between them, and two ends.
pub(crate) struct Tool {
    path: Path,
    ends: [f64; 2],
    ring: bool,
    mesh: Mesh,
}

/// Which of two places in the same spot stays: an end, then a point of the body, then one of our own.
#[derive(Clone, Copy, PartialEq, PartialOrd)]
enum Rank {
    End,
    Body,
    Own,
}

impl Tool {
    pub fn new(path: Path, ends: [f64; 2], ring: bool) -> Tool {
        Tool { path, ends, ring, mesh: Mesh::default() }
    }

    /// A row between two parameters of a straight path.
    pub fn straight(&mut self, q: Vec2, ends: [f64; 2]) -> Row {
        let first = self.mesh.points.len() as u32;
        self.mesh.points.extend(ends.map(|at| self.path.point(at, q)));
        Row { at: ends.to_vec(), points: vec![first, first + 1] }
    }

    /// A row around an axis. Where the body already has points on it, they are taken; elsewhere it lies at `q`, with
    /// points at the parameters `grid`.
    pub fn round(&mut self, q: Vec2, pieces: &[Piece], grid: &[f64]) -> Row {
        let [low, high] = self.ends;
        let mut covered: Vec<[f64; 2]> = Vec::new();
        let mut stops: Vec<(f64, Rank, Vec2)> = Vec::new();
        for piece in pieces {
            let begin = geom::angle_near(piece.at[0], (low + high) / 2.0);
            let end = begin + (piece.at[1] - piece.at[0]);
            // A piece over the end of a turn also counts at its beginning.
            for shift in [0.0, -TAU] {
                let (from, to) = ((begin + shift).max(low), (end + shift).min(high));
                if to - from < 1e-12 {
                    continue;
                }
                covered.push([from, to]);
                for (at, own, corner) in [(from, begin + shift, 0), (to, end + shift, 1)] {
                    let q = if (at - own).abs() < 1e-12 { piece.q[corner] } else { between(piece, at) };
                    let is_end = at - low < 1e-12 || high - at < 1e-12;
                    stops.push((at, if is_end { Rank::End } else { Rank::Body }, q));
                }
            }
        }
        let free = |at: f64| !covered.iter().any(|[from, to]| at > from - 1e-9 && at < to + 1e-9);
        stops.extend(grid.iter().filter(|at| **at > low && **at < high && free(**at)).map(|at| (*at, Rank::Own, q)));
        stops.extend([low, high].into_iter().filter(|at| free(*at)).map(|at| (at, Rank::End, q)));
        stops.sort_by(|a, b| a.0.total_cmp(&b.0));

        let mut row: Vec<(f64, Rank, Vec3)> = Vec::new();
        for (at, rank, q) in stops {
            let point = self.path.point(at, q);
            match row.last_mut() {
                Some(last) if (last.2 - point).length() < SAME => {
                    if rank < last.1 {
                        *last = (at, rank, point);
                    }
                }
                _ => row.push((at, rank, point)),
            }
        }
        if self.ring && row.len() > 1 && (row[0].2 - row[row.len() - 1].2).length() < SAME {
            row.pop();
        }
        let first = self.mesh.points.len() as u32;
        self.mesh.points.extend(row.iter().map(|stop| stop.2));
        Row { points: (first..first + row.len() as u32).collect(), at: row.into_iter().map(|stop| stop.0).collect() }
    }

    /// The parameters at which a row lies at `q`, not a little beside it, and those of its ends.
    pub fn exact(&self, row: &Row, q: Vec2) -> Vec<f64> {
        let last = row.at.len() - 1;
        let lies = |i: usize| {
            let (_, own) = self.path.place(self.mesh.points[row.points[i] as usize]);
            i == 0 || i == last && !self.ring || (own - q).length() < SAME
        };
        (0..=last).filter(|i| lies(*i)).map(|i| row.at[i]).collect()
    }

    fn steps(&self, row: &Row) -> usize {
        if self.ring && row.at.len() > 1 { row.at.len() } else { row.at.len() - 1 }
    }

    /// Triangles between two rows.
    pub fn strip(&mut self, a: &Row, b: &Row, surface: u32) {
        let (last_a, last_b) = (self.steps(a), self.steps(b));
        let at = |row: &Row, i: usize| {
            if i < row.at.len() { row.at[i] } else { row.at[i - row.at.len()] + TAU }
        };
        let point = |row: &Row, i: usize| row.points[i % row.points.len()];
        let (mut i, mut j) = (0, 0);
        while i < last_a || j < last_b {
            // The side whose next step has its middle first, so that no triangle leans more than half a step.
            let first = j == last_b || i < last_a && at(a, i) + at(a, i + 1) <= at(b, j) + at(b, j + 1);
            if first {
                self.add([point(a, i), point(a, i + 1), point(b, j)], surface);
                i += 1;
            } else {
                self.add([point(a, i), point(b, j + 1), point(b, j)], surface);
                j += 1;
            }
        }
    }

    fn add(&mut self, triangle: [u32; 3], surface: u32) {
        self.mesh.triangles.push(triangle);
        self.mesh.surfaces.push(surface);
    }

    /// Closes the tool around rows in their order around the cross-section. `surfaces` belong to the strips, each from
    /// its row to the next. `inside` are the triangles between the rows at both ends, and `caps` their surfaces.
    pub fn finish(mut self, rows: &[Row], surfaces: &[u32], inside: &[[usize; 3]], caps: [u32; 2]) -> Result<Body> {
        for (k, surface) in surfaces.iter().enumerate() {
            self.strip(&rows[k], &rows[(k + 1) % rows.len()], *surface);
        }
        if !self.ring {
            for corners in inside {
                let ends = |row: &Row| [row.points[0], row.points[row.points.len() - 1]];
                let [a, b, c] = corners.map(|k| ends(&rows[k]));
                self.add([a[0], b[0], c[0]], caps[0]);
                self.add([b[1], a[1], c[1]], caps[1]);
            }
        }
        closed(self.mesh)
    }
}

/// The triangles between places in a ring that all can be seen from one of them, the `hub`.
pub(crate) fn fan(count: usize, hub: usize) -> Vec<[usize; 3]> {
    let seen = |k: &usize| *k != hub && (k + 1) % count != hub;
    (0..count).filter(seen).map(|k| [k, (k + 1) % count, hub]).collect()
}

/// The triangles inside of a ring of places that not all see each other.
pub(crate) fn filled(ring: &[Vec2]) -> Result<Vec<[usize; 3]>> {
    let count = ring.len();
    let area: f64 = (0..count).map(|k| ring[k].cross(ring[(k + 1) % count])).sum();
    let mut order: Vec<u32> = (0..count as u32).collect();
    if area < 0.0 {
        order.reverse();
    }
    let found = area2d::triangulate(ring, &[order])?;
    if found.fault > 0.0 {
        return Err(missing("a rounding that runs almost along a face beside it"));
    }
    let turned = |[a, b, c]: [u32; 3]| if area < 0.0 { [a, c, b] } else { [a, b, c] };
    Ok(found.triangles.into_iter().map(|t| turned(t).map(|k| k as usize)).collect())
}

/// A solid from a closed mesh whose triangles agree with each other; the outside may still be inside.
pub(crate) fn closed(mut mesh: Mesh) -> Result<Body> {
    let base = mesh.points[0];
    let volume: f64 = mesh
        .triangles
        .iter()
        .map(|t| t.map(|point| mesh.points[point as usize] - base))
        .map(|[a, b, c]| a.dot(b.cross(c)))
        .sum();
    if volume < 0.0 {
        mesh.triangles.iter_mut().for_each(|t| t.swap(1, 2));
    }
    mesh.check().map_err(|why| Error::broken(format!("the tool along an edge: {why}")))?;
    Ok(Body { mesh, solid: true })
}

/// Where a straight piece crosses an angle, or would do so if it were a little longer.
pub(crate) fn between(piece: &Piece, at: f64) -> Vec2 {
    let [p, q] = piece.q;
    // Distances across the direction of the angle.
    let (one, other) = (p.x * (at - piece.at[0]).sin(), q.x * (piece.at[1] - at).sin());
    let share = one / (one + other);
    let along = p.x * (at - piece.at[0]).cos() * (1.0 - share) + q.x * (piece.at[1] - at).cos() * share;
    Vec2::new(along, p.y + (q.y - p.y) * share)
}

/// The parameters of a row and as many between them as a circle of this radius needs to stay within a distance.
pub(crate) fn finer(at: &[f64], ring: bool, radius: f64, distance: f64) -> Vec<f64> {
    let mut all = at.to_vec();
    if ring {
        all.push(at[0] + TAU);
    }
    let largest = 2.0 * (1.0 - (distance / radius).min(1.0)).acos();
    let mut fine = Vec::new();
    for ends in all.windows(2) {
        let width = ends[1] - ends[0];
        let count = (width / largest).ceil().max(1.0) as u32;
        fine.extend((0..count).map(|i| ends[0] + width * f64::from(i) / f64::from(count)));
    }
    fine.push(all[all.len() - 1]);
    fine
}
