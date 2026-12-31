// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Where a straight line meets a ball or a cone, by the roots of a quadratic. The general search fails at their poles and
//! tips, where the surface has no direction; the roots do not.

use crate::Subject;
use body::measure::{Thing, apart};
use geom::{Curve, Frame, Segment, Surface};
use num::{Error, Matrix, Result, Vec3};

/// A line this close to a surface, in millimetres, only touches it, as the general search has it.
const TOUCH: f64 = 1e-6;
/// An edge this close to a line along a face, in millimetres, cuts it there.
const CUT: f64 = 1e-5;
/// The facets lie this close to their surface, in millimetres.
const FACETS: f64 = 0.01;
/// A place this close beside an edge lies on it, in millimetres.
const BORDER: f64 = 1e-5;

/// What a straight line has in common with a face.
#[derive(Default)]
pub(crate) struct Found {
    /// Places with the parameter of the line, and whether it only touches there.
    pub places: Vec<(f64, bool)>,
    /// Ways in which the line runs in the face.
    pub along: Vec<(f64, f64)>,
}

/// The places of the whole surface on the line `origin + t way`, `way` with length 1. A ball and a cone only, else `None`.
/// Of a cone only the side that its radius belongs to counts.
pub(crate) fn roots(surface: &Surface, origin: Vec3, way: Vec3) -> Option<Vec<(f64, bool)>> {
    match surface {
        Surface::Sphere { frame, radius } => Some(ball(frame, *radius, origin, way)),
        Surface::Cone { frame, radius, half_angle } => Some(cone(frame, *radius, *half_angle, origin, way)),
        _ => None,
    }
}

fn ball(frame: &Frame, radius: f64, origin: Vec3, way: Vec3) -> Vec<(f64, bool)> {
    let from = origin - frame.origin;
    let middle = -from.dot(way);
    let beside = (from + way * middle).length();
    if (beside - radius).abs() <= TOUCH {
        vec![(middle, true)]
    } else if beside < radius {
        let half = ((radius - beside) * (radius + beside)).sqrt();
        vec![(middle - half, false), (middle + half, false)]
    } else {
        Vec::new()
    }
}

fn cone(frame: &Frame, radius: f64, half_angle: f64, origin: Vec3, way: Vec3) -> Vec<(f64, bool)> {
    let slope = half_angle.tan();
    let (a, d) = (frame.local(origin), Vec3::new(way.dot(frame.x), way.dot(frame.y), way.dot(frame.z)));
    let wide = radius + slope * a.z;
    let square = d.x * d.x + d.y * d.y - slope * slope * d.z * d.z;
    let half = a.x * d.x + a.y * d.y - slope * d.z * wide;
    let rest = a.x * a.x + a.y * a.y - wide * wide;
    // How far a place of the line lies from the surface, and how wide the cone is there.
    let off = |t: f64| {
        let p = a + d * t;
        let wide = radius + slope * p.z;
        ((p.x.hypot(p.y) - wide.abs()).abs() * half_angle.cos(), wide)
    };
    let mut found = Vec::new();
    if square.abs() <= 1e-12 {
        // Along the slope of the wall: once at the most.
        if half.abs() > 1e-12 {
            found.push((-rest / (2.0 * half), false));
        }
    } else {
        let middle = -half / square;
        let under = half * half - square * rest;
        if off(middle).0 <= TOUCH {
            found.push((middle, true));
        } else if under > 0.0 {
            let q = -(half + under.sqrt().copysign(half));
            found.extend([(q / square, false), (rest / q, false)]);
        }
    }
    found.retain(|&(t, _)| off(t).1 >= -TOUCH && t.is_finite());
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    found
}

impl Subject<'_> {
    /// What the piece of a line from `ends[0]` to `ends[1]` has in common with a face on a ball or a cone, else `None`.
    pub(crate) fn line_on(&self, face: u32, origin: Vec3, way: Vec3, ends: [f64; 2]) -> Result<Option<Found>> {
        let surface = self.ground(face)?.surface;
        let Some(roots) = roots(surface, origin, way) else { return Ok(None) };
        let mut found = Found::default();
        if self.runs_in(surface, origin, way, ends) {
            found.along = self.ways_in(face, origin, way, ends)?;
            return Ok(Some(found));
        }
        for (t, touches) in roots {
            if t >= ends[0] - TOUCH && t <= ends[1] + TOUCH && self.holds_place(face, origin + way * t)? {
                found.places.push((t.clamp(ends[0], ends[1]), touches));
            }
        }
        Ok(Some(found))
    }

    /// Whether a place on the surface of a face lies on the face itself; its border counts. Away from the edges the
    /// facets say so. Close to them the place has to lie to the left of the nearest edge, seen from outside, or on it: the
    /// polygons of the facets are not exact enough there. Only in a corner between two edges the whole border is asked.
    pub(crate) fn holds_place(&self, face: u32, p: Vec3) -> Result<bool> {
        let near = self.boxes.near(p, FACETS);
        let is_own = |t: &u32| self.owner[*t as usize] == face;
        if !near.iter().any(is_own) {
            return Ok(false);
        }
        if self.body.solid && near.iter().all(is_own) {
            return Ok(true);
        }
        let mut best: Option<(f64, &Segment, f64, bool)> = None;
        for &(number, is_back) in self.topology.faces[face as usize].loops.iter().flat_map(|own| &own.edges) {
            let edge = &self.topology.edges[number as usize];
            // An edge can only be near when the face beyond it is.
            let beyond = |t: &u32| edge.faces.contains(&self.owner[*t as usize]) && !is_own(t);
            if matches!(edge.faces[..], [a, b] if a != b) && !near.iter().any(beyond) {
                continue;
            }
            let t = self.rails[number as usize].nearest(p);
            let away = (edge.curve.curve.point(t) - p).length();
            if best.is_none_or(|(least, ..)| away < least) {
                best = Some((away, &edge.curve, t, is_back));
            }
        }
        let Some((away, edge, t, is_back)) = best else { return self.trimmed.has(face, p) };
        if away <= TOUCH {
            return Ok(true);
        }
        let q = edge.curve.point(t);
        let ends = [edge.start_point(), edge.end_point()];
        let is_corner = (ends[0] - ends[1]).length() > TOUCH && ends.iter().any(|end| (*end - q).length() <= TOUCH);
        let ground = self.ground(face)?;
        let foot = ground.place(q);
        let normal = if is_corner { None } else { ground.out(foot.u, foot.v) };
        let Some(normal) = normal else { return self.trimmed.has(face, p) };
        // An edge may lie a little above or below the surface: only how far it is beside the place counts.
        let beside = (p - q) - normal * (p - q).dot(normal);
        if beside.length() <= BORDER {
            return Ok(true);
        }
        let back = if is_back { -1.0 } else { 1.0 };
        let way = edge.curve.derivatives(t)[1] * ((edge.end - edge.start).signum() * back);
        Ok(normal.cross(way).dot(beside) > 0.0)
    }

    /// Whether the line lies on a cone: a generator of it.
    fn runs_in(&self, surface: &Surface, origin: Vec3, way: Vec3, [from, to]: [f64; 2]) -> bool {
        matches!(surface, Surface::Cone { .. })
            && [0.0, 0.3, 1.0]
                .iter()
                .all(|share| surface.nearest(origin + way * (from + (to - from) * share)).distance.abs() <= TOUCH)
    }

    /// The parts of a line on the surface of a face that are on the face: cut where it meets the edges.
    fn ways_in(&self, face: u32, origin: Vec3, way: Vec3, [from, to]: [f64; 2]) -> Result<Vec<(f64, f64)>> {
        let line = Thing::Edge(Segment { curve: Curve::Line { origin, direction: way }, start: from, end: to });
        let own = self.topology.faces.get(face as usize).ok_or_else(|| Error::argument("the body has no such face"))?;
        let mut cuts = vec![from, to];
        for &(edge, _) in own.loops.iter().flat_map(|own| &own.edges) {
            let curve = &self.topology.edges[edge as usize].curve;
            for end in [curve.start_point(), curve.end_point()] {
                if (end - origin).cross(way).length() <= CUT {
                    cuts.push((end - origin).dot(way));
                }
            }
            let gap = apart(&line, &Thing::Edge(curve.clone()), &Matrix::IDENTITY)?;
            if gap.distance <= CUT {
                cuts.push((gap.points[0] - origin).dot(way));
            }
        }
        // The tip is a place of its own.
        if let Surface::Cone { frame, radius, half_angle } = self.ground(face)?.surface {
            let tip = frame.origin - frame.z * (radius / half_angle.tan());
            cuts.push((tip - origin).dot(way));
        }
        cuts.retain(|t| *t >= from && *t <= to);
        cuts.sort_by(f64::total_cmp);
        let mut ways: Vec<(f64, f64)> = Vec::new();
        for pair in cuts.windows(2) {
            if pair[1] - pair[0] > CUT && self.holds_place(face, origin + way * (0.5 * (pair[0] + pair[1])))? {
                match ways.last_mut() {
                    Some(last) if pair[0] - last.1 <= CUT => last.1 = pair[1],
                    _ => ways.push((pair[0], pair[1])),
                }
            }
        }
        Ok(ways)
    }
}
