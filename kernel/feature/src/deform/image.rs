// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A body whose points a rule moves: every face and every edge is made anew from its exact shape.
//!
//! 1. Where the rule stops being smooth the faces are divided, so that each lies in one smooth part of it.
//! 2. Each corner goes where the rule puts it. Each edge and each face becomes the exact curve or surface that the rule
//!    makes of it when it has one, otherwise a spline of degree 5 that is measured against the rule.
//! 3. `body::faces::body` cuts the faces into triangles and closes them.

use super::affine;
use crate::boundary::{FaceKnife, split_face};
use crate::checks::known;
use body::exact::{self, Loop, Side};
use body::measure::Patch;
use body::{Body, Shapes, Topology, faces, topology};
use geom::{Curve, Frame, Segment, Spline, SplineSurface, Stops, Surface};
use num::{Error, Matrix, Result, Vec3};
use std::f64::consts::{FRAC_PI_2, TAU};
use std::sync::Arc;

/// Points closer to a border of the rule than this, in millimetres, lie on it.
pub(super) const ON: f64 = 1e-6;
/// By this share of its width a fitted surface reaches further than its face: at its very end places are found badly.
const MORE: f64 = 0.05;
/// The same where the old surface ends with its face and has to be drawn out for it.
const DRAWN: f64 = 0.01;
/// A curve is looked at in so many places to see how far it reaches.
const LOOKS: u32 = 32;
/// The least and the largest distance to the exact shape that can be asked for, in millimetres.
const LIMITS: [f64; 2] = [1e-7, 1e-2];
/// Nothing is fitted more coarsely than this, in millimetres, also where more is allowed. Two faces fitted 0.0003 mm apart
/// along their edge made a twisted bar with edges beside its faces, and closing it took fifteen times as long.
pub(super) const COARSEST: f64 = 1e-5;
/// A place whose surroundings keep less than this share of their volume counts as crushed.
const CRUSHED: f64 = 1e-6;

/// A body after a change of its shape.
#[derive(Clone, Debug)]
pub struct Deformed {
    /// The new body.
    pub body: Body,
    /// The largest distance, in millimetres, that was measured between a new face or edge and the place where the rule
    /// puts it; 0 when all of them are exact.
    pub gap: f64,
}

/// A rule that moves points.
pub(super) trait Rule {
    /// Where a point goes.
    fn point(&self, p: Vec3) -> Result<Vec3>;

    /// By which factor a tiny piece of volume there grows; 0 or less where the rule folds.
    fn growth(&self, p: Vec3) -> Result<f64>;

    /// The planes where the rule is not smooth.
    fn borders(&self) -> Vec<Frame> {
        Vec::new()
    }

    /// The matrix that does the same to all of these points and to what they enclose, if there is one.
    fn matrix(&self, _places: &[Vec3]) -> Option<Matrix> {
        None
    }

    /// The same smooth rule as beside this place, also for points that lie beyond its borders.
    fn smooth(&self, p: Vec3) -> Result<Vec3> {
        self.point(p)
    }

    /// The exact curve that becomes of an edge in the smooth part, walked in the same direction.
    fn curve(&self, _edge: &Segment) -> Option<Segment> {
        None
    }

    /// The exact surface that becomes of a face in the smooth part, and whether its normal has changed sides.
    /// `corners` are those of its triangles.
    fn surface(&self, _patch: &Patch, _corners: &[Vec3]) -> Result<Option<(Surface, bool)>> {
        Ok(None)
    }

    /// Along which direction the rule changes most, so that the lines of a flat face follow it.
    fn along(&self) -> Option<Vec3> {
        None
    }
}

/// The body with all its points moved by an affine matrix, on exact surfaces. `parts` are its faces and edges.
pub(crate) fn transformed(shapes: &mut Shapes, body: &Body, parts: &Topology, matrix: &Matrix) -> Result<Body> {
    let mut whole = exact::Body { solid: body.solid, ..exact::Body::default() };
    whole.corners = parts.corners.iter().map(|corner| matrix.point(*corner)).collect();
    for edge in &parts.edges {
        let curve = affine::curve(&edge.curve, matrix)?;
        put_edge(&mut whole, edge.corners, curve);
    }
    for (number, face) in parts.faces.iter().enumerate() {
        let patch = Patch::new(shapes, &body.mesh, parts, number)?;
        let surface = affine::surface(&patch, matrix)?;
        whole.faces.push(copied_face(face, surface, face.reversed, matrix.determinant() < 0.0));
    }
    faces::body(shapes, &whole)
}

fn put_edge(whole: &mut exact::Body, corners: Option<[u32; 2]>, curve: Segment) {
    let [start, end] = corners.unwrap_or_else(|| {
        whole.corners.push(curve.start_point());
        [whole.corners.len() as u32 - 1; 2]
    });
    whole.edges.push(exact::Edge { curve, start, end });
}

/// The edges and corners of a body as they are.
pub(super) fn copied_edges(parts: &Topology) -> exact::Body {
    let mut whole = exact::Body { corners: parts.corners.clone(), ..exact::Body::default() };
    parts.edges.iter().for_each(|edge| put_edge(&mut whole, edge.corners, edge.curve.clone()));
    whole
}

/// A face with a new surface and the same borders, whose edges keep their numbers. In a mirror the way around a face with the face on its left is the other way.
pub(super) fn copied_face(face: &body::Face, surface: Surface, flipped: bool, mirrored: bool) -> exact::Face {
    let border = |border: &body::Loop| {
        let side = |&(edge, back): &(u32, bool)| Side { edge, forward: back == mirrored };
        let mut sides: Vec<Side> = border.edges.iter().map(side).collect();
        if mirrored {
            sides.reverse();
        }
        Loop::Edges(sides)
    };
    let loops = face.loops.iter().map(border).collect();
    exact::Face { name: String::new(), color: None, surface, flipped, loops }
}

/// The body with all its points moved by a rule. No face and no edge lies further than `within` millimetres from where
/// the rule puts it.
pub(super) fn deformed(shapes: &mut Shapes, body: &Body, rule: &dyn Rule, within: f64) -> Result<Deformed> {
    if !(LIMITS[0]..=LIMITS[1]).contains(&within) {
        return Err(Error::refused(format!(
            "a largest distance of {within} mm to the exact shape: it has to lie between {} and {} mm",
            LIMITS[0], LIMITS[1]
        )));
    }
    known(shapes, Some(body), None)?;
    let within = within.min(COARSEST);
    if body.mesh.triangles.is_empty() {
        return Ok(Deformed { body: body.clone(), gap: 0.0 });
    }
    let body = &divided(shapes, body, rule)?;
    for p in &body.mesh.points {
        let growth = rule.growth(*p)?;
        if growth.is_nan() || growth < CRUSHED {
            return Err(Error::refused(format!("the change folds or crushes the body near {}", place(*p))));
        }
    }
    let parts = topology(shapes, body)?;
    let mut whole = exact::Body { solid: body.solid, ..exact::Body::default() };
    for corner in &parts.corners {
        whole.corners.push(rule.point(*corner)?);
    }
    let mut gap = 0.0f64;
    for edge in &parts.edges {
        let curve = match rule.matrix(&places(&edge.curve)) {
            Some(matrix) => affine::curve(&edge.curve, &matrix)?,
            None => match rule.curve(&edge.curve) {
                Some(curve) => curve,
                None => {
                    let (curve, off) = fitted_curve(&edge.curve, rule, within)?;
                    gap = gap.max(off);
                    curve
                }
            },
        };
        put_edge(&mut whole, edge.corners, curve);
    }
    for (number, face) in parts.faces.iter().enumerate() {
        let patch = Patch::new(shapes, &body.mesh, &parts, number)?;
        let corners = corners(body, face);
        let (surface, turned) = if let Some(matrix) = rule.matrix(&corners) {
            (affine::surface(&patch, &matrix)?, false)
        } else if let Some(exact) = rule.surface(&patch, &corners)? {
            exact
        } else {
            let (surface, off) = fitted_surface(&patch, &corners, rule, within)
                .map_err(|error| Error { text: format!("face {number}: {}", error.text), ..error })?;
            gap = gap.max(off);
            (Surface::Spline(Arc::new(surface)), false)
        };
        whole.faces.push(copied_face(face, surface, face.reversed != turned, false));
    }
    // The places themselves are sound, so what does not fit together here is a face that meets itself
    let body = faces::body(shapes, &whole).map_err(|error| Error {
        text: format!("the change makes a part of the skin run into itself, or bend too sharply: {}", error.text),
        ..error
    })?;
    Ok(Deformed { body, gap })
}

/// The body with its faces divided along the borders of a rule.
fn divided(shapes: &mut Shapes, body: &Body, rule: &dyn Rule) -> Result<Body> {
    let mut body = body.clone();
    for border in rule.borders() {
        let parts = topology(shapes, &body)?;
        let mut crossed = Vec::new();
        for (number, face) in (0..).zip(&parts.faces) {
            let heights = corners(&body, face).into_iter().map(|p| border.local(p).z);
            let (low, high) = heights.fold((f64::MAX, f64::MIN), |(low, high), z| (low.min(z), high.max(z)));
            if low < -ON && high > ON {
                crossed.push(number);
            }
        }
        if !crossed.is_empty() {
            body = split_face(shapes, &body, &parts, &crossed, FaceKnife::Plane(&border))?;
        }
    }
    Ok(body)
}

/// The corners of the triangles of a face.
fn corners(body: &Body, face: &body::Face) -> Vec<Vec3> {
    let points = face.triangles.iter().flat_map(|t| body.mesh.triangles[*t as usize]);
    points.map(|i| body.mesh.points[i as usize]).collect()
}

/// Places along a curve.
fn places(curve: &Segment) -> Vec<Vec3> {
    let step = |i: u32| curve.start + (curve.end - curve.start) * f64::from(i) / f64::from(LOOKS);
    (0..=LOOKS).map(|i| curve.curve.point(step(i))).collect()
}

fn fitted_curve(edge: &Segment, rule: &dyn Rule, within: f64) -> Result<(Segment, f64)> {
    let span = (edge.end - edge.start).abs();
    let way = (edge.end - edge.start).signum();
    let closed = (edge.start_point() - edge.end_point()).length() < ON;
    let point = |t: f64| {
        // So that a closed curve closes to the last digit
        let t = if closed && t == span { 0.0 } else { t };
        rule.smooth(edge.curve.point(edge.start + way * t))
    };
    let mut stops = Vec::new();
    if let Curve::Spline(spline) = &edge.curve {
        let rough = |knot: &&f64| spline.knots.iter().filter(|other| other == knot).count() + 1 >= spline.degree;
        stops.extend(spline.knots.iter().filter(rough).map(|knot| (knot - edge.start) * way));
        stops.retain(|t| *t > 0.0 && *t < span);
        stops.sort_unstable_by(f64::total_cmp);
        stops.dedup();
    }
    // `along` looks at five places in each piece, the check below at others: together they keep the limit
    let curve = Spline::along(span, &stops, 0.5 * within, &point)?;
    let mut gap = 0.0f64;
    for pair in curve.knots.windows(2).filter(|pair| pair[0] < pair[1]) {
        for share in [0.15, 0.4, 0.6, 0.85] {
            let t = pair[0] + (pair[1] - pair[0]) * share;
            gap = gap.max((point(t)? - curve.point(t)).length());
        }
    }
    if gap.is_nan() || gap > within {
        return Err(Error::refused(format!("an edge could not be followed within {within} mm, but within {gap} mm")));
    }
    Ok((Segment { curve: Curve::Spline(Arc::new(curve)), start: 0.0, end: span }, gap))
}

/// The knots of one direction that has none: a few even steps.
fn even((from, to): (f64, f64), steps: u32) -> Vec<f64> {
    let inner = (1..steps).map(|i| from + (to - from) * f64::from(i) / f64::from(steps));
    std::iter::repeat_n(from, 6).chain(inner).chain(std::iter::repeat_n(to, 6)).collect()
}

fn fitted_surface(patch: &Patch, corners: &[Vec3], rule: &dyn Rule, within: f64) -> Result<(SplineSurface, f64)> {
    let old = patch.surface();
    let wider = |(from, to): (f64, f64)| {
        let more = (MORE * (to - from)).max(10.0 * ON);
        (from - more, to + more)
    };
    // The part of a closed direction that is a whole turn ends where it began
    let place = |surface: &Surface, u: f64, v: f64, ends: [(f64, f64); 2], round: [bool; 2]| {
        let back = |t: f64, (from, to): (f64, f64), round: bool| if round && t == to { from } else { t };
        rule.smooth(surface.point(back(u, ends[0], round[0]), back(v, ends[1], round[1])))
    };
    if let Surface::Plane { frame } = old {
        let frame = rule.along().and_then(|way| Frame::new(frame.origin, frame.z, way)).unwrap_or(*frame);
        let mut ends = [(f64::MAX, f64::MIN); 2];
        for p in corners {
            let local = frame.local(*p);
            for (end, t) in ends.iter_mut().zip([local.x, local.y]) {
                *end = (end.0.min(t), end.1.max(t));
            }
        }
        let ends = ends.map(wider);
        let flat = Surface::Plane { frame };
        let [u, v] = ends.map(|end| even(end, 1));
        return SplineSurface::along_function(
            Stops { knots: &u, degree: 5 },
            Stops { knots: &v, degree: 5 },
            within,
            &|u, v| place(&flat, u, v, ends, [false; 2]),
        );
    }
    let [mut u, mut v] = patch.range()?;
    if let Surface::Spline(spline) = old {
        let spline = &drawn_out(spline, [u, v]);
        let old = &Surface::Spline(Arc::new(spline.clone()));
        let (whole_u, whole_v) = (spline.domain_u(), spline.domain_v());
        let inside = |range: (f64, f64), (first, last): (f64, f64)| {
            // A face that goes over the seam of its surface needs all of it
            if range.0 < first || range.1 > last {
                return (first, last);
            }
            let (from, to) = wider(range);
            (from.max(first), to.min(last))
        };
        (u, v) = (inside(u, whole_u), inside(v, whole_v));
        let piece = spline.piece(u, v);
        let round = [u == whole_u && spline.is_closed_u(), v == whole_v && spline.is_closed_v()];
        return SplineSurface::along_function(
            Stops { knots: &piece.knots_u, degree: piece.degree_u },
            Stops { knots: &piece.knots_v, degree: piece.degree_v },
            within,
            &|a, b| place(old, a, b, [u, v], round),
        );
    }
    let turn = |(from, to): (f64, f64)| {
        if to - from >= TAU - 1e-9 {
            return ((from, from + TAU), true);
        }
        let more = (0.5 * (TAU - (to - from))).min(MORE * (to - from));
        ((from - more, to + more), false)
    };
    let (wide, round_u) = turn(u);
    let mut round_v = false;
    u = wide;
    match old {
        Surface::Torus { .. } => (v, round_v) = turn(v),
        Surface::Sphere { .. } => {
            let (low, high) = wider(v);
            v = (low.max(-FRAC_PI_2), high.min(FRAC_PI_2));
        }
        Surface::Cone { radius, half_angle, .. } => {
            let tip = -radius / half_angle.tan();
            let (low, high) = wider(v);
            v = (if v.0 >= tip - ON { low.max(tip) } else { low }, if v.1 <= tip + ON { high.min(tip) } else { high });
        }
        _ => v = wider(v),
    }
    let steps = |round: bool| if round { 4 } else { 1 };
    let (a, b) = (even(u, steps(round_u)), even(v, steps(round_v)));
    SplineSurface::along_function(Stops { knots: &a, degree: 5 }, Stops { knots: &b, degree: 5 }, within, &|s, t| {
        place(old, s, t, [u, v], [round_u, round_v])
    })
}

/// A spline surface that reaches a little beyond the borders of its face. An edge at the very end of a fitted surface may
/// lie a millionth beyond it, and then no place is found there that is on both faces. A closed direction and one that
/// ends in a point stay as they are.
fn drawn_out(spline: &SplineSurface, range: [(f64, f64); 2]) -> SplineSurface {
    let further = |(from, to): (f64, f64), (first, last): (f64, f64)| {
        let more = DRAWN * (last - first);
        (if from <= first + more { first - more } else { first }, if to >= last - more { last + more } else { last })
    };
    let one = spline.longer(further(range[0], spline.domain_u()), spline.domain_v()).unwrap_or_else(|_| spline.clone());
    one.longer(one.domain_u(), further(range[1], one.domain_v())).unwrap_or(one)
}

/// A place in words, for messages.
pub(super) fn place(p: Vec3) -> String {
    // Adding zero turns -0 into 0
    let [x, y, z] = [p.x, p.y, p.z].map(|v| (v * 1000.0).round() / 1000.0 + 0.0);
    format!("({x}, {y}, {z})")
}
