// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Triangles for the twisted walls. Left to itself `body::faces` divides such a saddle evenly in all directions; a grid
//! along the outline and up the height needs a fraction of the triangles and of the time.

use body::exact::{self, Loop};
use body::faces::{self, Kept, body_with};
use body::{Mesh, Shapes};
use geom::{DISTANCE, Surface};
use num::{Error, Result, Vec3};
use std::collections::BTreeMap;

/// The fewest steps each way, so that the measures of a tiny body are not rough.
const FEW: usize = 16;
/// The most triangles of the walls.
const MOST: usize = 2_000_000;

/// How finely the walls of a smooth twisted body are divided.
pub(super) struct Turning {
    /// The angle of twist and the largest size of a level against the start.
    pub twist: f64,
    pub size: f64,
    /// How fast the sizes change from start to end, along x or y.
    pub change: f64,
    /// The largest distance of a border, or of its control points, from the axis.
    pub reach: f64,
    /// The sizes of the end along x and y.
    pub scale: [f64; 2],
}

impl Turning {
    /// How many of the steps along a piece are needed at this share of the height: fewer where the level is small, so
    /// that the cells keep their shape towards a tip.
    fn share_along(&self, t: f64) -> f64 {
        let size = self.scale.iter().map(|s| 1.0 + (s - 1.0) * t).fold(0.0, f64::max);
        let turning = (self.change + size * self.twist.abs()) / (self.change + self.size * self.twist.abs());
        (size / self.size).max(turning.min(1.0))
    }

    /// Steps up the height: the chord of a helix that also grows stays within a quarter of `DISTANCE`, from the bound
    /// of its second derivative.
    fn steps_up(&self) -> usize {
        let bend = self.reach * (self.size * self.twist * self.twist + 2.0 * self.change * self.twist.abs());
        ((bend / (2.0 * DISTANCE)).sqrt().ceil() as usize).max(FEW)
    }

    /// Steps along a piece: its own chords within a quarter of `DISTANCE`, and cells that are twisted by little enough
    /// that both triangles of a cell stay within three quarters of it.
    fn steps_along(&self, piece: &geom::Segment, up: usize) -> Result<usize> {
        let straight = matches!(piece.curve, geom::Curve::Line { .. });
        let sag = if straight { 1 } else { (piece.facets(DISTANCE / (4.0 * self.size), &[])?.len() * 5 / 4).max(4) };
        let turning = self.change + self.size * self.twist.abs();
        let skew = (piece.length() * turning / (3.0 * DISTANCE * up as f64)).ceil() as usize;
        // A piece that is small beside the body needs fewer, such as a flank of a tooth
        let few = ((FEW as f64 * piece.length() / self.reach).ceil() as usize).clamp(2, FEW);
        Ok(sag.max(skew).max(few))
    }
}

/// The body, with the faces on spline surfaces as grids. `walls` gives for each edge at the bottom the piece of the
/// border there and the wall that ends exactly with it. A face on a spline surface has the loop bottom, right side, top (none at a tip), left side.
pub(super) fn body(
    shapes: &mut Shapes,
    exact: &exact::Body,
    turning: &Turning,
    walls: &BTreeMap<u32, (geom::Segment, Surface)>,
) -> Result<body::Body> {
    let up = turning.steps_up();
    let mut mesh = Mesh::default();
    let mut lines: Vec<Vec<u32>> = vec![Vec::new(); exact.edges.len()];
    let mut corners: BTreeMap<u32, u32> = BTreeMap::new();
    let mut ranges: Vec<Option<(usize, usize)>> = vec![None; exact.faces.len()];
    for (number, face) in exact.faces.iter().enumerate() {
        let [Loop::Edges(sides)] = &face.loops[..] else { continue };
        let wall = sides.first().and_then(|side| walls.get(&side.edge));
        let Some((piece, Surface::Spline(spline))) = wall else { continue };
        if !matches!(face.surface, Surface::Spline(_)) {
            continue;
        }
        let along = turning.steps_along(piece, up)?;
        if mesh.triangles.len() + 2 * along.saturating_mul(up) > MOST {
            return Err(Error::limit("twisted walls with too many triangles"));
        }
        let (bottom, right, top, left) = match sides[..] {
            [bottom, right, top, left] => (bottom.edge, right.edge, Some(top.edge), left.edge),
            [bottom, right, left] => (bottom.edge, right.edge, None, left.edge),
            _ => return Err(Error::broken("a twisted wall with a strange border")),
        };
        let ((u0, u1), (v0, v1)) = (spline.domain_u(), spline.domain_v());
        let at = |i: usize, j: usize| {
            let part =
                |k: usize, of: usize, a: f64, b: f64| if k == of { b } else { a + (b - a) * k as f64 / of as f64 };
            spline.point(part(i, along, u0, u1), part(j, up, v0, v1))
        };
        let put = |mesh: &mut Mesh, p: Vec3| {
            mesh.points.push(p);
            mesh.points.len() as u32 - 1
        };
        let mut corner = |mesh: &mut Mesh, edge: u32, end: bool| {
            let edge = &exact.edges[edge as usize];
            let corner = if end { edge.end } else { edge.start };
            *corners.entry(corner).or_insert_with(|| put(mesh, exact.corners[corner as usize]))
        };
        let [a, b] = [corner(&mut mesh, bottom, false), corner(&mut mesh, bottom, true)];
        let [d, c] = [corner(&mut mesh, left, true), corner(&mut mesh, right, true)];
        // The points of a side from one corner to the other, made once for both faces beside it
        let mut side = |mesh: &mut Mesh, edge: u32, ends: [u32; 2], count: usize, place: &dyn Fn(usize) -> Vec3| {
            if lines[edge as usize].is_empty() {
                let mut line = vec![ends[0]];
                line.extend((1..count).map(|k| put(mesh, place(k))));
                line.push(ends[1]);
                lines[edge as usize] = line;
            }
            lines[edge as usize].clone()
        };
        let low = side(&mut mesh, bottom, [a, b], along, &|i| at(i, 0));
        let high = match top {
            Some(top) => side(&mut mesh, top, [d, c], along, &|i| at(i, up)),
            None => vec![d; along + 1],
        };
        let west = side(&mut mesh, left, [a, d], up, &|j| at(0, j));
        let east = side(&mut mesh, right, [b, c], up, &|j| at(along, j));
        let first = mesh.triangles.len();
        let mut row = low;
        for j in 1..=up {
            let next: Vec<u32> = if j == up {
                high.clone()
            } else {
                let count =
                    ((along as f64 * turning.share_along(j as f64 / up as f64)).ceil() as usize).clamp(2, along);
                let v = |i: usize| {
                    let part = if i == count { u1 } else { u0 + (u1 - u0) * i as f64 / count as f64 };
                    spline.point(part, v0 + (v1 - v0) * j as f64 / up as f64)
                };
                let inner: Vec<u32> = (1..count).map(|i| put(&mut mesh, v(i))).collect();
                [vec![west[j]], inner, vec![east[j]]].concat()
            };
            stitch(&mut mesh, &row, &next);
            row = next;
        }
        ranges[number] = Some((first, mesh.triangles.len()));
    }
    mesh.surfaces = vec![0; mesh.triangles.len()];
    let numbers: Vec<u32> = (0..mesh.triangles.len() as u32).collect();
    let kept_faces: Vec<Option<&[u32]>> = ranges.iter().map(|r| r.map(|(from, to)| &numbers[from..to])).collect();
    if kept_faces.iter().all(Option::is_none) {
        return faces::body(shapes, exact);
    }
    body_with(shapes, exact, &Kept { mesh: &mesh, lines: &lines, faces: &kept_faces })
}

/// The triangles between two rows of points that stand evenly along the same piece, the lower row first.
fn stitch(mesh: &mut Mesh, low: &[u32], high: &[u32]) {
    let (m, n) = (low.len() - 1, high.len() - 1);
    let (mut i, mut j) = (0, 0);
    while i < m || j < n {
        // The row whose next point comes first goes on; together, the upper one
        let t = if j < n && (i == m || (j + 1) * m <= (i + 1) * n) {
            j += 1;
            [low[i], high[j], high[j - 1]]
        } else {
            i += 1;
            [low[i - 1], low[i], high[j]]
        };
        if t[0] != t[1] && t[1] != t[2] && t[2] != t[0] {
            mesh.triangles.push(t);
        }
    }
}
