// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Where a face, seen along a level around the axis, comes farthest from the axis between its edges.

use super::half::{Half, half};
use super::trace::Trace;
use body::measure::Patch;
use body::{Body, Shapes, Topology, Trimmed};
use geom::{Curve, Frame, Segment, Surface};
use num::{Result, Vec3};
use std::f64::consts::{PI, TAU};

/// An axis this close to another one, in millimetres, is the same, and so is a direction whose sine is this small.
const SAME: f64 = 1e-9;

/// The curves in the half plane on which the faces come farthest from the axis. Flat faces have none: the farthest place of
/// a level through them lies on their edges.
pub(super) fn turns(
    shapes: &Shapes,
    body: &Body,
    topology: &Topology,
    around: &Half,
    limit: f64,
) -> Result<Vec<Segment>> {
    let mut found = Vec::new();
    for number in 0..topology.faces.len() {
        let patch = Patch::new(shapes, &body.mesh, topology, number)?;
        let face = Face { shapes, body, topology, number: number as u32, patch, around };
        let curves = match face.patch.surface() {
            Surface::Plane { .. } => continue,
            Surface::Sphere { frame, radius } => face.ball(frame, *radius)?,
            Surface::Cylinder { frame, .. } | Surface::Cone { frame, .. } | Surface::Torus { frame, .. } => {
                match face.beside(frame)? {
                    Some(curves) => curves,
                    None => {
                        let trace = Trace::new(body, topology, number, face.patch.surface(), around);
                        found.extend(trace.curves(limit)?);
                        continue;
                    }
                }
            }
            surface @ Surface::Spline(_) => {
                let trace = Trace::new(body, topology, number, surface, around);
                if trace.is_round() {
                    vec![face.meridian()?]
                } else {
                    found.extend(trace.curves(limit)?);
                    continue;
                }
            }
        };
        for curve in curves {
            found.extend(half(around, &curve, limit)?);
        }
    }
    Ok(found)
}

struct Face<'a> {
    shapes: &'a Shapes,
    body: &'a Body,
    topology: &'a Topology,
    number: u32,
    patch: Patch<'a>,
    around: &'a Half,
}

impl Face<'_> {
    /// The parts of a curve on the surface that lie on the face.
    fn cut(&self, curve: &Segment) -> Result<Vec<Segment>> {
        Trimmed::new(self.shapes, self.body, self.topology, Some(&[self.number]))?.on_face(self.number, curve)
    }

    /// On a ball the farthest places lie in the plane through the axis and its centre.
    fn ball(&self, frame: &Frame, radius: f64) -> Result<Vec<Segment>> {
        let along = self.around.along;
        let out = self.around.out(frame.origin);
        if out.length() > SAME {
            let Some(x) = out.unit() else { return Ok(Vec::new()) };
            let frame = Frame { origin: frame.origin, x, y: along, z: x.cross(along) };
            return self.cut(&Segment { curve: Curve::Circle { frame, radius }, start: -PI, end: PI });
        }
        // Around the axis: every level of the face has one distance, so its lowest and its highest one say all
        let mut heights: Vec<f64> = Vec::new();
        for (edge, _) in self.topology.faces[self.number as usize].loops.iter().flat_map(|own| &own.edges) {
            let curve = &self.topology.edges[*edge as usize].curve;
            let (low, high) = levels(self.around, curve);
            heights.extend([low, high]);
        }
        let middle = self.around.height(frame.origin);
        for pole in [-1.0, 1.0] {
            let foot = self.patch.surface().nearest(frame.origin + along * (pole * radius));
            if self.patch.has(foot.u, foot.v) {
                heights.push(middle + pole * radius);
            }
        }
        let Some(x) = Frame::around(frame.origin, along).map(|frame| frame.x) else { return Ok(Vec::new()) };
        let angle = |height: f64| ((height - middle) / radius).clamp(-1.0, 1.0).asin();
        let low = heights.iter().copied().fold(f64::INFINITY, f64::min);
        let high = heights.iter().copied().fold(-f64::INFINITY, f64::max);
        if low >= high {
            return Ok(Vec::new());
        }
        let frame = Frame { origin: frame.origin, x, y: along, z: x.cross(along) };
        Ok(vec![Segment { curve: Curve::Circle { frame, radius }, start: angle(low), end: angle(high) }])
    }

    /// A cylinder, a cone or a ring whose own axis runs along this one, or is this one; and a cylinder or a cone whose axis
    /// meets it. None when it stands elsewhere.
    fn beside(&self, frame: &Frame) -> Result<Option<Vec<Segment>>> {
        let out = self.around.out(frame.origin);
        let across = self.around.along.cross(frame.z);
        if across.length() > SAME {
            let is_ring = matches!(self.patch.surface(), Surface::Torus { .. });
            let Some(across) = across.unit().filter(|across| !is_ring && out.dot(*across).abs() <= SAME) else {
                return Ok(None);
            };
            // Each level is a conic whose long axis lies in the plane of both axes, and so does its farthest place
            let away = across.cross(frame.z);
            let angle = away.dot(frame.y).atan2(away.dot(frame.x));
            let [_, range] = self.patch.range()?;
            let mut lines = Vec::new();
            for angle in [angle, angle + PI] {
                lines.extend(self.cut(&self.patch.surface().line_at_u(angle, range))?);
            }
            return Ok(Some(lines));
        }
        if out.length() <= SAME {
            return Ok(Some(vec![self.meridian()?]));
        }
        // Farthest on the side that looks away from the axis
        let angle = out.dot(frame.y).atan2(out.dot(frame.x));
        let [_, range] = self.patch.range()?;
        let line = self.patch.surface().line_at_u(angle, range);
        Ok(Some(self.cut(&line)?))
    }

    /// The outline of a face that was made by turning a curve around the axis.
    fn meridian(&self) -> Result<Segment> {
        let surface = self.patch.surface();
        let [u, v] = self.patch.range()?;
        let middle = |(a, b): (f64, f64)| (a + b) / 2.0;
        if let Surface::Spline(_) = surface {
            // One of the two parameters is the angle
            let d = surface.derivatives(middle(u), middle(v));
            let sideways = self.around.along.cross(self.around.out(d.point)).unit().unwrap_or(Vec3::ZERO);
            let share = |way: Vec3| way.unit().map_or(1.0, |way| way.dot(sideways).abs());
            if share(d.u) < share(d.v)
                && let Some(line) = surface.line_at_v(middle(v), u)
            {
                return Ok(line);
            }
        }
        Ok(surface.line_at_u(middle(u), v))
    }
}

/// The lowest and the highest place of a curve along the axis.
fn levels(around: &Half, curve: &Segment) -> (f64, f64) {
    let mut low = f64::INFINITY;
    let mut high = -f64::INFINITY;
    let mut put = |t: f64| {
        let height = around.height(curve.curve.point(t));
        (low, high) = (low.min(height), high.max(height));
    };
    put(curve.start);
    put(curve.end);
    match &curve.curve {
        Curve::Circle { frame, .. } => {
            let top = frame.y.dot(around.along).atan2(frame.x.dot(around.along));
            let (first, last) = (curve.start.min(curve.end), curve.start.max(curve.end));
            for turn in [top, top + PI] {
                let mut t = first + (turn - first).rem_euclid(TAU);
                while t < last {
                    put(t);
                    t += TAU;
                }
            }
        }
        _ => super::half::looks(curve).into_iter().for_each(put),
    }
    (low, high)
}
