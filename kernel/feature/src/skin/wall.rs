// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The facets of a skin: points in rows across the loft and in columns along it, and the triangles between them.

use super::bands::Band;
use super::build::{store, weave};
use super::matching::{Joint, Stop, Track};
use super::pins::NEAR;
use super::surface::Face;
use body::{Mesh, Shapes};
use geom::{Curve, Segment, Surface};
use num::Vec3;

/// An edge of so many pieces between two free faces is found again at once.
const FEW: usize = 2;

/// The faces of one border of the loft with their numbers in `Shapes`.
pub(super) struct Wall<'a> {
    pub track: &'a Track,
    pub bands: &'a mut [Band],
    pub numbers: Vec<Vec<u32>>,
    /// The last section is the first one again.
    pub around: bool,
    /// The first and the last section are an edge.
    pub edges: [bool; 2],
}

struct Row {
    band: usize,
    v: f64,
    /// The section on which it lies, at the end of a band.
    stop: Option<usize>,
}

struct Column {
    face: usize,
    u: f64,
}

/// What a wall leaves behind.
pub(super) struct Raised {
    /// The points of the first and of the last section in the order of the outline.
    pub rims: [Vec<u32>; 2],
    /// For each new triangle its part of the way from the first section to the last one.
    pub places: Vec<f64>,
}

impl Wall<'_> {
    pub fn raise(&mut self, mesh: &mut Mesh) -> Raised {
        self.match_edges();
        let (rows, columns) = (self.rows(), self.columns());
        let last = rows.len() - 1;
        let count = self.bands[0].faces.len();
        let is_tip = |row: usize| {
            (row == 0 || row == last)
                && rows[row].stop.is_some_and(|stop| matches!(self.track.stops[stop], Stop::Point(_)))
        };
        let is_edge = |row: usize| row == 0 && self.edges[0] || row == last && self.edges[1];
        // A strip that is a point in a section has the point of the column behind it
        let is_shut = |row: usize, face: usize| {
            rows[row].stop.is_some_and(|stop| self.track.is_shut(stop, self.bands[0].faces[face].strip))
        };
        let mut tips = [None, None];
        let mut numbers: Vec<Vec<Option<u32>>> = Vec::new();
        for (at, column) in columns.iter().enumerate() {
            let mut own = Vec::new();
            for (row, Row { band, v, .. }) in rows.iter().enumerate() {
                if self.around && row == last {
                    own.push(None);
                    continue;
                }
                let tip = if row == 0 { 0 } else { 1 };
                if is_tip(row) && tips[tip].is_some() {
                    own.push(tips[tip]);
                    continue;
                }
                let end = at + 1 == columns.len() && !self.track.closed;
                if !is_tip(row) && is_shut(row, column.face) && !end {
                    own.push(None);
                    continue;
                }
                let point = self.bands[*band].faces[column.face].point(column.u, *v);
                let known = || {
                    let mut before = numbers.iter().filter_map(|column: &Vec<Option<u32>>| column[row]);
                    before.find(|&i| (mesh.points[i as usize] - point).length() <= NEAR)
                };
                let known = if is_edge(row) { known() } else { None };
                let number = known.unwrap_or_else(|| {
                    mesh.points.push(point);
                    mesh.points.len() as u32 - 1
                });
                if is_tip(row) {
                    tips[tip] = Some(number);
                }
                own.push(Some(number));
            }
            numbers.push(own);
        }
        // Now the points that belong to other columns
        let wide = columns.len();
        let next = |at: usize, row: usize| (0..wide).find_map(|n| numbers[(at + n) % wide][row]).unwrap_or(0);
        let mut points: Vec<Vec<u32>> = (0..wide).map(|at| (0..=last).map(|row| next(at, row)).collect()).collect();
        if self.around {
            let turn = self.track.turn.unwrap_or(0);
            let starts: Vec<usize> =
                (0..count).map(|face| columns.iter().position(|column| column.face == face).unwrap_or(0)).collect();
            for (at, column) in columns.iter().enumerate() {
                let end = at + 1 == wide && !self.track.closed;
                let partner = starts[(column.face + turn) % count] + at - starts[column.face];
                points[at][last] = points[if end { at } else { partner }][0];
            }
        }
        let mut places = Vec::new();
        let pairs = if self.track.closed { wide } else { wide - 1 };
        for at in 0..pairs {
            weave(mesh, [&points[at], &points[(at + 1) % wide]], |row| self.numbers[rows[row].band][columns[at].face]);
            // The same steps once more, to know where each triangle lies
            let whole = |row: usize| {
                let band = &self.bands[rows[row].band];
                band.from + (band.to - band.from) * rows[row].v
            };
            let (one, two) = (&points[at], &points[(at + 1) % wide]);
            for row in 0..last {
                let corners = [[one[row], two[row], two[row + 1]], [one[row], two[row + 1], one[row + 1]]];
                let middle = (whole(row) + whole(row + 1)) / 2.0;
                places.extend(corners.iter().filter(|[a, b, c]| a != b && b != c && c != a).map(|_| middle));
            }
        }
        let rim = |row: usize| {
            let mut rim: Vec<u32> = points.iter().map(|column| column[row]).collect();
            rim.dedup();
            while rim.len() > 1 && self.track.closed && rim[0] == rim[rim.len() - 1] {
                rim.pop();
            }
            rim
        };
        Raised { rims: [rim(0), rim(last)], places }
    }

    /// The row between two bands belongs to the one behind it.
    fn rows(&self) -> Vec<Row> {
        let mut rows = Vec::new();
        for (band, own) in self.bands.iter().enumerate() {
            let last = own.levels.len() - 1;
            for (i, &v) in own.levels.iter().enumerate() {
                if i == last && band + 1 < self.bands.len() {
                    break;
                }
                let stop = if i == 0 {
                    own.stops[0]
                } else if i == last {
                    own.stops[1]
                } else {
                    None
                };
                rows.push(Row { band, v, stop });
            }
        }
        rows
    }

    fn columns(&self) -> Vec<Column> {
        let faces = &self.bands[0].faces;
        let mut columns = Vec::new();
        for (face, own) in faces.iter().enumerate() {
            columns.extend(own.cuts[..own.cuts.len() - 1].iter().map(|&u| Column { face, u }));
        }
        if !self.track.closed {
            let face = faces.len() - 1;
            columns.push(Column { face, u: faces[face].cuts[faces[face].cuts.len() - 1] });
        }
        columns
    }

    /// The end of the band and the v at which the loft begins (0) or ends (1).
    fn border(&self, end: usize) -> (usize, f64) {
        if end == 0 { (0, 0.0) } else { (self.bands.len() - 1, 1.0) }
    }

    /// An edge is walked there and back, so faces from both sides end in it. Both get the cuts of each other.
    fn match_edges(&mut self) {
        // A cut that comes from one edge can reach the other one, and from there come back
        for _ in 0..8 {
            let mut done = true;
            for end in (0..2).filter(|&end| self.edges[end]) {
                let (band, v) = self.border(end);
                let faces = &self.bands[band].faces;
                let points: Vec<Vec3> =
                    faces.iter().flat_map(|face| face.cuts.iter().map(move |&u| face.point(u, v))).collect();
                for k in 0..faces.len() {
                    let face = &self.bands[band].faces[k];
                    let mut cuts = face.cuts.clone();
                    let rising = cuts[cuts.len() - 1] > cuts[0];
                    for &point in &points {
                        let u = face.u_at(point, v);
                        let near = |other: Vec3| (other - point).length() <= NEAR;
                        if near(face.point(u, v)) && !cuts.iter().any(|&cut| near(face.point(cut, v))) {
                            let at = cuts.partition_point(|&cut| (cut < u) == rising);
                            cuts.insert(at, u);
                            done = false;
                        }
                    }
                    self.bands.iter_mut().for_each(|band| band.faces[k].cuts = cuts.clone());
                }
            }
            if done {
                break;
            }
        }
    }

    /// Where two faces touch without a corner, nobody finds the border afterwards. Between two free faces with a corner
    /// it can be found, but point by point. For one of many pieces that takes longer than the whole loft, so it is stored.
    pub fn store_borders(&self, shapes: &mut Shapes) {
        let count = self.bands[0].faces.len();
        for (band, numbers) in self.bands.iter().zip(&self.numbers) {
            for (i, face) in band.faces.iter().enumerate().filter(|(_, face)| !face.is_empty) {
                // Empty faces between two others count as their joint
                let reach = if self.track.closed { count } else { i + 1 };
                let Some(back) = (1..reach).find(|n| !band.faces[(i + count - n) % count].is_empty) else { continue };
                let touches = (0..back).any(|n| band.faces[(i + count - n) % count].joint == Joint::Touch);
                let before = &band.faces[(i + count - back) % count];
                let free = [before, face].iter().all(|face| matches!(face.surface, Surface::Spline(_)));
                if (touches || free)
                    && let Some(curve) = face.start()
                    && (touches || pieces(&curve) > FEW)
                {
                    store(shapes, [numbers[(i + count - back) % count], numbers[i]], curve);
                }
            }
        }
        let mut pairs = Vec::new();
        for band in 1..self.bands.len() {
            pairs.extend((0..count).map(|face| ([band - 1, face], [band, face])));
        }
        if self.around {
            let turn = self.track.turn.unwrap_or(0);
            pairs.extend((0..count).map(|face| ([self.bands.len() - 1, face], [0, (face + turn) % count])));
        }
        for (one, two) in pairs {
            self.join(shapes, one, two, two[0] == 0);
        }
        for end in (0..2).filter(|&end| self.edges[end]) {
            let (band, v) = self.border(end);
            for (i, face) in self.bands[band].faces.iter().enumerate() {
                let Some((curve, middle)) = rim(face, v) else { continue };
                for (k, other) in self.bands[band].faces.iter().enumerate().skip(i + 1) {
                    let there = other.point(other.u_at(middle, v), v);
                    if (there - middle).length() <= NEAR && face.goes_on(other, middle) {
                        store(shapes, [self.numbers[band][i], self.numbers[band][k]], curve.clone());
                    }
                }
            }
        }
    }

    /// The border between a face and the one behind it in the next band.
    fn join(&self, shapes: &mut Shapes, one: [usize; 2], two: [usize; 2], wraps: bool) {
        let (before, behind) = (&self.bands[one[0]].faces[one[1]], &self.bands[two[0]].faces[two[1]]);
        if before.is_empty || behind.is_empty || one == two && wraps {
            return;
        }
        if let Some((curve, middle)) = rim(behind, 0.0)
            && before.goes_on(behind, middle)
        {
            store(shapes, [self.numbers[one[0]][one[1]], self.numbers[two[0]][two[1]]], curve);
        }
    }
}

/// How many pieces a curve has.
fn pieces(segment: &Segment) -> usize {
    let Curve::Spline(spline) = &segment.curve else { return 1 };
    let (first, last) = spline.domain();
    spline.knots.windows(2).filter(|ends| ends[0] < ends[1] && ends[0] >= first && ends[1] <= last).count()
}

/// The border of a face at the start or the end of its band, and a point of it.
fn rim(face: &Face, v: f64) -> Option<(Segment, Vec3)> {
    let curve = face.rim(v)?;
    // Not the middle: there two faces could meet
    let u = face.cuts[0] + (face.cuts[face.cuts.len() - 1] - face.cuts[0]) * 0.37;
    Some((curve, face.point(u, v)))
}
