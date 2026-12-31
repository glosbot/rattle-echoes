// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Bosses: round pins that stand on a face.

use super::holes::Hole;
use super::look::{Form, Line, Look, PARALLEL, SAME};
use super::walls::Wall;
use crate::Subject;
use feature::Axis;
use num::{Result, Vec3};
use std::f64::consts::PI;

/// Both a pin and the face that it stands on reach more than half a turn around its axis, by this in radians.
const HALF: f64 = 0.01;

/// A round pin standing on a face.
#[derive(Clone, Debug, PartialEq)]
pub struct Boss {
    /// The origin lies where the axis meets the face on which it stands, the direction points to its free end.
    pub axis: Axis,
    /// Of the widest cylinder, or of the wide end of a drafted pin, in millimetres.
    pub diameter: f64,
    /// From the face to the free end along the axis, in millimetres.
    pub height: f64,
    /// The number in [`Subject::holes`] of a hole in its free end on the same axis.
    pub hole: Option<usize>,
    /// Walls, roundings at both ends and the flat end, in rising order.
    pub faces: Vec<u32>,
}

impl Subject<'_> {
    /// The round pins that stand on a face, sorted by the lowest number of their faces.
    ///
    /// A boss is a group of round walls about one axis that look away from it and cover more than half a turn, of which
    /// **exactly one end** stands on another face: there the body goes on beyond the wall in a hollow corner or a rounded
    /// one, all around. The outer wall of a turned part whose both ends are free is therefore no boss, and neither is a
    /// strut that stands on faces at both ends.
    pub fn bosses(&self) -> Result<Vec<Boss>> {
        let look = Look::new(self)?;
        let holes = look.holes()?;
        look.bosses(&holes)
    }
}

impl Look<'_, '_> {
    pub(super) fn bosses(&self, holes: &[Hole]) -> Result<Vec<Boss>> {
        let mut found = Vec::new();
        for wall in self.walls(false) {
            if let Some(boss) = self.boss(&wall, holes)? {
                found.push(boss);
            }
        }
        found.sort_by_key(|boss| boss.faces.first().copied());
        Ok(found)
    }

    fn boss(&self, wall: &Wall, holes: &[Hole]) -> Result<Option<Boss>> {
        let line = wall.line;
        let straight: Vec<u32> = wall
            .faces
            .iter()
            .copied()
            .filter(|&f| match self.faces[f as usize].form {
                Form::Cylinder { .. } => true,
                // A drafted pin, not the slant of a chamfer.
                Form::Cone { slope, .. } => slope.abs() < 0.36,
                _ => false,
            })
            .collect();
        if straight.is_empty() || self.turn(&straight, &line) <= PI + HALF {
            return Ok(None);
        }
        let ranges: Vec<[f64; 2]> = wall.faces.iter().map(|&f| self.range(f, line.dir, line.origin)).collect();
        let low = ranges.iter().map(|r| r[0]).fold(f64::INFINITY, f64::min);
        let high = ranges.iter().map(|r| r[1]).fold(f64::NEG_INFINITY, f64::max);
        // The borders with the faces around, each with its place along the line.
        let mut borders: Vec<(u32, u32, [f64; 3])> = Vec::new();
        for &face in &wall.faces {
            for &(other, edge) in &self.faces[face as usize].next {
                if wall.faces.binary_search(&other).is_err() {
                    borders.push((other, edge, self.places(edge, &line)));
                }
            }
        }
        let middle = 0.5 * (low + high);
        let mut foot = [false; 2];
        for (end, (stands, at)) in foot.iter_mut().zip([low, high]).enumerate() {
            let here = |mean: f64| (mean < middle) == (end == 0);
            let hollow = borders.iter().filter(|b| here(b.2[1]) && self.links[b.1 as usize].fold < -HALF);
            let mut around: f64 = hollow.map(|b| self.sweep(b.1, &line)).sum();
            for (&face, range) in wall.faces.iter().zip(&ranges) {
                let reaches = (range[end] - at).abs() < SAME;
                if reaches && matches!(self.faces[face as usize].form, Form::Torus { .. }) && self.concave(face)? {
                    around += self.turn(&[face], &line);
                }
            }
            *stands = around > PI + HALF;
        }
        let base = match foot {
            [true, false] => 0,
            [false, true] => 1,
            _ => return Ok(None),
        };
        let (from_side, to_side) = (if base == 0 { -1.0 } else { 1.0 }, if base == 0 { 1.0 } else { -1.0 });
        let ends = [low, high];
        // Where the axis meets the face on which the pin stands.
        let mut from: Option<f64> = None;
        for b in borders.iter().filter(|b| (b.2[1] < middle) == (base == 0)) {
            if matches!(self.faces[b.0 as usize].form, Form::Torus { .. }) {
                continue;
            }
            if let Some(t) = self.meets(b.0, &line, b.2[1]) {
                from = Some(from.map_or(t, |f| if from_side * t > from_side * f { t } else { f }));
            }
        }
        let from = from.unwrap_or(ends[base]);
        // The flat end, and where it lies.
        let mut to = ends[1 - base];
        let mut faces = wall.faces.clone();
        for b in &borders {
            let Form::Plane { point, normal } = self.faces[b.0 as usize].form else { continue };
            let flat = normal.cross(line.dir).length() < PARALLEL;
            let free = (b.2[1] < middle) != (base == 0);
            if flat && free && self.rim(b.0)[0].iter().all(|f| wall.faces.binary_search(f).is_ok()) {
                faces.push(b.0);
                let t = line.along(point) + normal.dot(point - line.point(line.along(point))) / normal.dot(line.dir);
                if to_side * (t - ends[1 - base]) > -0.01 {
                    to = t;
                }
            }
        }
        faces.sort_unstable();
        faces.dedup();
        let diameter = straight
            .iter()
            .map(|&f| {
                let form = self.faces[f as usize].form;
                let range = self.range(f, line.dir, line.origin);
                2.0 * form.radius_at(&line, range[0]).max(form.radius_at(&line, range[1]))
            })
            .fold(0.0, f64::max);
        let direction = line.dir * if to > from { 1.0 } else { -1.0 };
        let top = line.point(to);
        let hole = holes.iter().position(|h| {
            let own = Line { origin: h.axis.origin, dir: h.axis.direction };
            own.same(&line) && (h.axis.origin - top).length() < 1e-3
        });
        let axis = Axis { origin: line.point(from), direction };
        Ok(Some(Boss { axis, diameter, height: (to - from).abs(), hole, faces }))
    }

    /// The angle around a line that an edge sweeps, in radians.
    fn sweep(&self, edge: u32, line: &Line) -> f64 {
        let points: Vec<Vec3> = self.edge_points(edge, 16).into_iter().map(|p| line.across(p)).collect();
        points.windows(2).map(|w| w[0].cross(w[1]).dot(line.dir).atan2(w[0].dot(w[1])).abs()).sum()
    }
}
