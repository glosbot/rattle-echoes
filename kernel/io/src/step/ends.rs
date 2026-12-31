// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Lets every edge end in its corners, and says how exact a product is.
//!
//! The curves of an edge and the corner that several edges share come from different calculations, and between spline
//! surfaces they can be 0.001 mm apart. A program that reads the file takes such a gap for a missing edge.
//!
//! Where a face runs out into a tip, two of its edges touch each other in the corner, and a distance of 1e-9 mm between
//! their ends lets them cross 1e-4 mm before it. So a spline ends in its corner to the last digits.

use super::scene::Pieces;
use super::start::turned;
use crate::exact::{Body, Loop, Product};
use geom::{Curve, Finder, Foot, Segment, Spline, SplineSurface, Surface};
use num::Vec3;
use std::f64::consts::TAU;
use std::sync::Arc;

/// Gaps up to this are none, in millimetres: the accuracy that `write` puts into a file.
const NOTHING: f64 = 1e-6;
/// The rounding of the numbers, in millimetres: a spline with a smaller gap ends in its corner.
const ROUNDING: f64 = 1e-12;
/// An arc with a gap up to this stays an arc.
const ROUND: f64 = 1e-5;
/// A spline bends over so many times the length of its gap.
const SLOPE: f64 = 200.0;
/// The largest gap that the car industry allows for design data, in millimetres, and what the files of other programs say.
pub const LEAST: f64 = 0.01;
/// A body with a larger gap is not written, in millimetres. Parts from other programs can have more than `LEAST`, and other
/// programs begin to refuse them here.
pub const MOST: f64 = 0.02;
/// An edge is held against its faces at so many places at most, and a line or an arc at this many.
const PLACES: usize = 400;
const FEW: usize = 16;
/// A walk along a spline surface that comes this close has found the place; otherwise the whole surface is searched.
const FOUND: f64 = 1e-6;

/// Moves the ends of curves into the corners. Returns how far the farthest one was from its corner, and where that is.
pub fn meet(pieces: &mut Pieces) -> (f64, Vec3) {
    let mut most = (0.0, Vec3::ZERO);
    for edge in &mut pieces.edges {
        let ends = [edge.start, edge.end].map(|corner| pieces.corners[corner as usize]);
        for (corner, end) in ends.into_iter().zip([edge.curve.start_point(), edge.curve.end_point()]) {
            let gap = (corner - end).length();
            if gap > most.0 {
                most = (gap, corner);
            }
        }
        if let Some(curve) = bent(&edge.curve, ends) {
            edge.curve = curve;
        }
    }
    most
}

/// Makes a whole turn of each arc that begins and ends in one corner, as other programs read it, and lets a circle count
/// its angles from there. An error, with the place, for a curve that does not come back to where it began.
pub fn close(pieces: &mut Pieces) -> Result<(), Vec3> {
    let mut used = vec![false; pieces.edges.len()];
    for border in pieces.faces.iter().flat_map(|face| &face.loops) {
        if let Loop::Edges(sides) = border {
            sides.iter().for_each(|side| used[side.edge as usize] = true);
        }
    }
    for (edge, used) in pieces.edges.iter_mut().zip(used) {
        if !used || edge.start != edge.end {
            continue;
        }
        let Segment { curve, start, end } = &mut edge.curve;
        let gap = (curve.point(*end) - curve.point(*start)).length();
        let is_whole = match curve {
            Curve::Line { .. } => false,
            Curve::Circle { .. } | Curve::Ellipse { .. } => {
                let is_whole = gap <= 2.0 * ROUND && (*end - *start).abs() > TAU / 2.0;
                let turn = TAU.copysign(*end - *start);
                if let Curve::Circle { frame, .. } = curve {
                    *frame = turned(*frame, *start);
                    *start = 0.0;
                }
                *end = *start + turn;
                is_whole
            }
            Curve::Spline(_) => gap <= 2.0 * NOTHING,
        };
        if !is_whole {
            return Err(pieces.corners[edge.start as usize]);
        }
    }
    Ok(())
}

/// `None` for a curve that can stay as it is.
fn bent(segment: &Segment, ends: [Vec3; 2]) -> Option<Segment> {
    let off = [ends[0] - segment.start_point(), ends[1] - segment.end_point()];
    let gaps = off.map(Vec3::length);
    let gap = gaps[0].max(gaps[1]);
    let keeps = match &segment.curve {
        Curve::Line { .. } | Curve::Spline(_) => NOTHING,
        Curve::Circle { .. } | Curve::Ellipse { .. } => ROUND,
    };
    if gap <= keeps {
        return pushed(segment, off);
    }
    if matches!(segment.curve, Curve::Line { .. }) {
        let way = ends[1] - ends[0];
        let curve = Curve::Line { origin: ends[0], direction: way.unit()? };
        return Some(Segment { curve, start: 0.0, end: way.length() });
    }
    let whole = segment.to_spline();
    let (start, end) = whole.domain();
    let mut spline = whole.piece(start, end);
    // A curve of few poles gets some where it bends, so that the rest of it stays
    let length = spline.length(start, end);
    for (gap, from, way) in [(gaps[0], start, 1.0), (gaps[1], end, -1.0)] {
        for part in [0.125, 0.25, 0.5, 1.0] {
            let far = (SLOPE * gap).min(length / 2.0) * part;
            let t = from + way * far * (end - start) / length;
            if far > 0.0 && spline.knots.iter().all(|knot| (knot - t).abs() > 1e-3 * (t - from).abs()) {
                spline = spline.with_knot(t, 1);
            }
        }
    }
    // How far each pole is from both ends, along all of them
    let steps: Vec<f64> = spline.points.windows(2).map(|two| (two[1] - two[0]).length()).collect();
    let length: f64 = steps.iter().sum();
    let mut from_start = 0.0;
    for (i, point) in spline.points.iter_mut().enumerate() {
        for ((off, gap), far) in off.into_iter().zip(gaps).zip([from_start, length - from_start]) {
            let reach = (SLOPE * gap).min(length / 2.0);
            *point = *point + off * (1.0 - far / reach).max(0.0);
        }
        from_start += steps.get(i).unwrap_or(&0.0);
    }
    Some(Segment { curve: Curve::Spline(Arc::new(spline)), start, end })
}

/// A whole spline with a gap that is nothing, moved into its corners. The point beside each end goes along with it, so that
/// it arrives from the same direction. `None` for a curve that can stay as it is.
fn pushed(segment: &Segment, off: [Vec3; 2]) -> Option<Segment> {
    let Curve::Spline(spline) = &segment.curve else { return None };
    let (first, last) = spline.domain();
    let [at_first, at_last] = if segment.start <= segment.end { off } else { [off[1], off[0]] };
    let is_whole = segment.start.min(segment.end) == first && segment.start.max(segment.end) == last;
    let count = spline.points.len();
    let is_there = at_first.length() <= ROUNDING && at_last.length() <= ROUNDING;
    if is_there || !is_whole || count < 4 {
        return None;
    }
    // Not one whose points begin before the curve does
    let is_at = |i: usize, t: f64| (spline.points[i] - segment.curve.point(t)).length() <= ROUNDING;
    if !is_at(0, first) || !is_at(count - 1, last) {
        return None;
    }
    let mut spline = Spline::clone(spline);
    for (i, away) in [(0, at_first), (1, at_first), (count - 2, at_last), (count - 1, at_last)] {
        spline.points[i] = spline.points[i] + away;
    }
    Some(Segment { curve: Curve::Spline(Arc::new(spline)), ..*segment })
}

/// The largest distance of an edge from its corners and from its faces in millimetres, as 1, 2 or 5 of a decimal place
/// from 1e-6 to 0.02. When it is larger than that: how large, and where.
pub fn accuracy(product: &Product) -> Result<f64, (f64, Vec3)> {
    let (far, place) = farthest(&product.bodies);
    let steps = [1e-6, 1e-5, 1e-4, 1e-3].into_iter().flat_map(|place| [1.0, 2.0, 5.0].map(|times| times * place));
    steps.chain([LEAST, MOST]).find(|step| far <= *step).ok_or((far, place))
}

/// What is wrong with a body that has this gap here.
pub fn too_far(gap: f64, p: Vec3) -> String {
    let place = if p == Vec3::ZERO { String::new() } else { format!(" at {:.4}, {:.4}, {:.4}", p.x, p.y, p.z) };
    format!("an edge is {gap:.4} mm beside its corner or its face{place}, and a file may have gaps up to {MOST} mm")
}

/// What a note says about a gap that is written, but larger than it should be.
pub fn above(gap: f64) -> String {
    if gap > LEAST { format!(", more than the {LEAST} mm that the car industry allows") } else { String::new() }
}

/// The largest gap of several bodies, and where that is.
pub fn farthest(bodies: &[Body]) -> (f64, Vec3) {
    let all = bodies.iter().map(largest);
    all.fold((0.0, Vec3::ZERO), |most, next| if next.0 > most.0 || next.0.is_nan() { next } else { most })
}

/// How far the edges of a body are from their corners and from their faces at most, and where that is.
pub fn largest(body: &Body) -> (f64, Vec3) {
    let mut most = (body.gap, Vec3::ZERO);
    let mut lines: Vec<Option<Vec<Vec3>>> = vec![None; body.edges.len()];
    for face in &body.faces {
        let ground = Ground::new(&face.surface);
        for border in &face.loops {
            let Loop::Edges(sides) = border else { continue };
            for side in sides {
                let segment = &body.edges[side.edge as usize].curve;
                let line = lines[side.edge as usize].get_or_insert_with(|| places(segment));
                let mut last = None;
                for &p in line.iter() {
                    let far = ground.distance(p, &mut last);
                    if far > most.0 {
                        most = (far, p);
                    }
                }
            }
        }
    }
    most
}

/// Places along a curve, with both ends. Between two places that a spline was laid through it is farthest off, so it has
/// some in each of its pieces.
pub(super) fn places(segment: &Segment) -> Vec<Vec3> {
    let Segment { curve, start, end } = segment;
    let even = |count: usize| (0..=count).map(|i| start + (end - start) * i as f64 / count as f64).collect::<Vec<_>>();
    let at = match curve {
        Curve::Spline(spline) => {
            let (low, high) = (start.min(*end), start.max(*end));
            let mut knots = vec![low];
            knots.extend(spline.knots.iter().copied().filter(|knot| *knot > low && *knot < high));
            knots.push(high);
            knots.dedup();
            if 4 * knots.len() > PLACES {
                even(PLACES)
            } else {
                let parts = |two: &[f64]| [0.0, 0.25, 0.5, 0.75].map(|part| two[0] + (two[1] - two[0]) * part);
                knots.windows(2).flat_map(parts).chain([high]).collect()
            }
        }
        _ => even(FEW),
    };
    at.into_iter().map(|t| curve.point(t)).collect()
}

/// A surface that is asked for places beside each other.
pub(super) struct Ground<'a> {
    surface: &'a Surface,
    spline: Option<(&'a SplineSurface, Finder<'a>)>,
}

impl<'a> Ground<'a> {
    pub fn new(surface: &'a Surface) -> Ground<'a> {
        let spline = if let Surface::Spline(spline) = surface { Some((&**spline, spline.finder())) } else { None };
        Ground { surface, spline }
    }

    /// How far a place is from the surface. `last` keeps where the place before it was.
    pub fn distance(&self, p: Vec3, last: &mut Option<(f64, f64)>) -> f64 {
        let (u, v) = self.foot(p, last);
        (self.surface.point(u, v) - p).length()
    }

    /// The normal under a place, and how far the place is along it. `None` where the surface has no normal.
    pub fn height(&self, p: Vec3, last: &mut Option<(f64, f64)>) -> (Option<Vec3>, f64) {
        let (u, v) = self.foot(p, last);
        let normal = self.surface.normal(u, v);
        (normal, normal.map_or(0.0, |normal| (p - self.surface.point(u, v)).dot(normal)))
    }

    /// The parameters of the nearest point.
    fn foot(&self, p: Vec3, last: &mut Option<(f64, f64)>) -> (f64, f64) {
        let far = |foot: &Foot| (self.surface.point(foot.u, foot.v) - p).length();
        let Some((spline, finder)) = &self.spline else {
            let foot = self.surface.nearest(p);
            return (foot.u, foot.v);
        };
        let beside = last.map(|(u, v)| spline.nearest_from(p, u, v)).filter(|foot| far(foot) <= FOUND);
        let foot = beside.unwrap_or_else(|| finder.nearest(p));
        *last = Some((foot.u, foot.v));
        (foot.u, foot.v)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exact::{Edge, Face, Side};
    use geom::Frame;
    use std::f64::consts::PI;

    /// 10 mm along x, as a spline of degree 3 with a pole at every millimetre.
    fn straight() -> Spline {
        let points: Vec<Vec3> = (0..=10).map(|x| Vec3::new(f64::from(x), 0.0, 0.0)).collect();
        let inner = (1..8).map(f64::from);
        let knots = [0.0; 4].into_iter().chain(inner).chain([8.0; 4]).collect();
        Spline { degree: 3, knots, points, weights: Vec::new() }
    }

    #[test]
    fn a_curve_ends_in_its_corners_and_stays_as_it_is_far_from_them() {
        let curve = Curve::Spline(Arc::new(straight()));
        // Of the whole curve, and of a piece of it that is walked the other way
        for (start, end, sideways) in [(0.0, 8.0, 1e-3), (7.0, 1.0, 2e-3)] {
            let segment = Segment { curve: curve.clone(), start, end };
            let ends =
                [segment.start_point() + Vec3::Y * sideways, segment.end_point() + Vec3::new(1e-4, 0.0, -sideways)];
            let new = bent(&segment, ends).unwrap();
            assert!((new.start_point() - ends[0]).length() < 1e-12 && (new.end_point() - ends[1]).length() < 1e-12);
            for i in 0..=100 {
                let p = new.curve.point(new.start + (new.end - new.start) * f64::from(i) / 100.0);
                let off = p.y.hypot(p.z);
                assert!(off <= sideways + 1e-12, "{p:?}");
                assert!(off == 0.0 || !(4.0..6.0).contains(&p.x), "{p:?}");
            }
        }
    }

    #[test]
    fn a_spline_ends_in_its_corners_to_the_last_digits() {
        let curve = Curve::Spline(Arc::new(straight()));
        let off = [Vec3::new(0.0, 3e-9, 0.0), Vec3::new(0.0, 0.0, -5e-7)];
        for (start, end) in [(0.0, 8.0), (8.0, 0.0)] {
            let segment = Segment { curve: curve.clone(), start, end };
            let ends = [segment.start_point() + off[0], segment.end_point() + off[1]];
            let new = bent(&segment, ends).unwrap();
            assert!((new.start_point() - ends[0]).length() < 1e-15 && (new.end_point() - ends[1]).length() < 1e-15);
            // It leaves both ends in the direction that it had
            let ways = |segment: &Segment| [segment.start, segment.end].map(|t| segment.curve.derivatives(t)[1]);
            for (new, old) in ways(&new).into_iter().zip(ways(&segment)) {
                assert!(new.cross(old).length() < 1e-12, "{new:?} {old:?}");
            }
            assert_eq!(bent(&new, ends), None);
        }
        // A piece of a longer curve stays as it is
        let piece = Segment { curve, start: 1.0, end: 7.0 };
        assert_eq!(bent(&piece, [piece.start_point() + off[0], piece.end_point()]), None);
    }

    #[test]
    fn the_farthest_end_is_named() {
        let line = |start: Vec3, end: Vec3, corners: [u32; 2]| {
            let way = end - start;
            let curve = Curve::Line { origin: start, direction: way.unit().unwrap() };
            let [start, end] = corners;
            Edge { curve: Segment { curve, start: 0.0, end: way.length() }, start, end }
        };
        let corners = vec![Vec3::ZERO, Vec3::X, Vec3::new(1.0, 1.0, 0.0)];
        let edges = vec![
            line(Vec3::ZERO, Vec3::new(1.0, 0.002, 0.0), [0, 1]),
            line(Vec3::X, Vec3::new(1.0, 1.0, 0.03), [1, 2]),
        ];
        let mut pieces = Pieces { edges, corners, ..Pieces::default() };
        let (gap, place) = meet(&mut pieces);
        assert!((gap - 0.03).abs() < 1e-12 && place == Vec3::new(1.0, 1.0, 0.0));
        assert!((pieces.edges[1].curve.end_point() - place).length() < 1e-12);
        assert!(meet(&mut pieces).0 < 1e-12);
    }

    #[test]
    fn an_edge_with_one_corner_is_a_whole_turn() {
        let one = |end: f64, corners: [u32; 2]| {
            let curve = Curve::Circle { frame: Frame::WORLD, radius: 3.0 };
            let [start, end_corner] = corners;
            let edge = Edge { curve: Segment { curve, start: 1.0, end }, start, end: end_corner };
            let side = Side { edge: 0, forward: true };
            let face = Face {
                name: String::new(),
                color: None,
                surface: Surface::Plane { frame: Frame::WORLD },
                flipped: false,
                loops: vec![Loop::Edges(vec![side])],
            };
            Pieces { faces: vec![face], edges: vec![edge], corners: vec![Vec3::X, Vec3::Y], ..Pieces::default() }
        };
        // A gap of 3e-6 mm in either direction goes
        for (end, whole) in [(1.0 + TAU - 1e-6, TAU), (1.0 - TAU + 1e-6, -TAU)] {
            let mut pieces = one(end, [0, 0]);
            let before = pieces.edges[0].curve.clone();
            assert_eq!(close(&mut pieces), Ok(()));
            // The same circle from the same place on, which is now the angle 0 of its frame
            let after = &pieces.edges[0].curve;
            assert_eq!((after.start, after.end), (0.0, whole));
            for part in [0.0, 0.25, 0.5] {
                let far = after.curve.point(whole * part) - before.curve.point(1.0 + whole * part);
                assert!(far.length() < 1e-14, "{part}: {far:?}");
            }
        }
        // This one is a third of a turn, and nearly nothing
        for end in [3.0, 1.0 + 1e-6] {
            assert_eq!(close(&mut one(end, [0, 0])), Err(Vec3::X));
            assert_eq!(close(&mut one(end, [0, 1])), Ok(()));
        }
    }

    #[test]
    fn an_exact_curve_stays_the_curve_that_it_is() {
        let line = Segment { curve: Curve::Line { origin: Vec3::ZERO, direction: Vec3::X }, start: 2.0, end: 5.0 };
        let ends = |segment: &Segment, off: Vec3| [segment.start_point() + off, segment.end_point()];
        assert_eq!(bent(&line, ends(&line, Vec3::Y * 1e-7)), None);
        let moved = bent(&line, ends(&line, Vec3::Y * 1e-5)).unwrap();
        assert!(matches!(moved.curve, Curve::Line { .. }) && moved.start_point() == Vec3::new(2.0, 1e-5, 0.0));

        let arc = Segment { curve: Curve::Circle { frame: Frame::WORLD, radius: 3.0 }, start: 0.0, end: PI };
        assert_eq!(bent(&arc, ends(&arc, Vec3::Z * 9e-6)), None);
        let moved = bent(&arc, ends(&arc, Vec3::Z * 1e-4)).unwrap();
        assert!((moved.start_point() - Vec3::new(3.0, 0.0, 1e-4)).length() < 1e-12);
        assert!((moved.end_point() - arc.end_point()).length() < 1e-12);
    }
}
