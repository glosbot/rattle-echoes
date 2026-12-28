// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Edges that run along a line of a spline surface.
//!
//! The rim of an extruded spline, and the first and the last outline of a loft, are lines of the surface: one of its two
//! parameters stays the same. Such a line has the points of the curve from which the surface was made, a few dozen, and
//! lies on the surface exactly. `body::topology` finds the same edge as thousands of points.

use geom::{Segment, Spline, SplineSurface};

/// So far, in millimetres, may an edge be from the line. `body::topology` is no more exact between the places through
/// which it puts a curve.
const NEAR: f64 = 1e-6;
/// A piece of a line that is shorter than this, as a part of the line, is none.
const NOTHING: f64 = 1e-9;
/// An edge is looked at in so many places.
const PLACES: usize = 64;

/// The line of the surface that runs along an edge, from its start to its end.
///
/// With `alone` no other edge ends in its corners. Then a closed curve may begin somewhere else: where the surface does,
/// so that a seam can end there.
pub fn line(surface: &SplineSurface, edge: &Segment, alone: bool) -> Option<Spline> {
    let at = |part: f64| edge.curve.point(edge.start + (edge.end - edge.start) * part);
    let middle = surface.nearest(at(0.5));
    if middle.distance.abs() > NEAR {
        return None;
    }
    let is_ring = (at(0.0) - at(1.0)).length() <= NEAR;
    [false, true].into_iter().find_map(|along_v| {
        let whole = if along_v { surface.line_at_u(middle.u) } else { surface.line_at_v(middle.v) };
        let (first, last) = whole.domain();
        let place = |part: f64| {
            let t = whole.nearest(at(part));
            let end = [first, last].into_iter().find(|end| (end - t).abs() < NOTHING * (last - first));
            ((whole.point(t) - at(part)).length() <= NEAR).then_some(end.unwrap_or(t))
        };
        let quarters = [0.0, 0.25, 0.5, 0.75, 1.0].map(place);
        let [Some(from), Some(before), Some(half), Some(behind), Some(to)] = quarters else { return None };
        let part = if is_ring && whole.is_closed() {
            let is_forward = [before < half, half < behind, behind < before].iter().filter(|rises| **rises).count() > 1;
            let part = if alone { whole } else { over(&whole, from, from)? };
            if is_forward { part } else { part.reversed() }
        } else {
            piece(&whole, [from, half, to])?
        };
        // From the places on the edge to the line, and from place to place it goes on
        let (start, end) = part.domain();
        let on_way = (1..PLACES).all(|i| {
            let p = at(i as f64 / PLACES as f64);
            (part.point(part.nearest(p)) - p).length() <= NEAR
        });
        let is_as_long = (part.length(start, end) - edge.length()).abs() <= 1e-3 * edge.length();
        (on_way && is_as_long).then_some(part)
    })
}

/// The part of a line from the first over the second to the third of these places.
fn piece(whole: &Spline, [from, half, to]: [f64; 3]) -> Option<Spline> {
    if from < half && half < to {
        return Some(whole.piece(from, to));
    }
    if from > half && half > to {
        return Some(whole.piece(to, from).reversed());
    }
    if !whole.is_closed() {
        return None;
    }
    if to < from && (half > from || half < to) {
        over(whole, from, to)
    } else if from < to && (half < from || half > to) {
        Some(over(whole, to, from)?.reversed())
    } else {
        None
    }
}

/// The part of a closed line from one place over its beginning to another one, or to the same.
fn over(whole: &Spline, from: f64, to: f64) -> Option<Spline> {
    let (first, last) = whole.domain();
    match (from < last, first < to) {
        (true, true) => joined(whole.piece(from, last), whole.piece(first, to)),
        (true, false) => Some(whole.piece(from, last)),
        (false, true) => Some(whole.piece(first, to)),
        (false, false) => None,
    }
}

/// One curve from two, of which the second begins where the first ends.
fn joined(a: Spline, b: Spline) -> Option<Spline> {
    let (degree, end, start) = (a.degree, a.domain().1, b.domain().0);
    let (mut knots, mut points, mut weights) = (a.knots, a.points, a.weights);
    knots.pop();
    knots.extend(b.knots[degree + 1..].iter().map(|knot| knot - start + end));
    points.extend(&b.points[1..]);
    if !weights.is_empty() {
        let factor = weights[weights.len() - 1] / b.weights.first()?;
        weights.extend(b.weights[1..].iter().map(|weight| weight * factor));
    }
    let whole = Spline { degree, knots, points, weights };
    whole.check().is_ok().then_some(whole)
}

#[cfg(test)]
mod tests {
    use super::*;
    use geom::Curve;
    use num::{Matrix, Vec3};
    use std::f64::consts::TAU;
    use std::sync::Arc;

    fn outline(at: f64) -> Vec3 {
        Vec3::new((20.0 + 3.0 * (3.0 * at).cos()) * at.cos(), 15.0 * at.sin(), 0.0)
    }

    fn rim(is_closed: bool) -> Spline {
        let at = |i: i32| outline(TAU * f64::from(i) / 12.0);
        if is_closed {
            Spline::through_closed(&(0..12).map(at).collect::<Vec<_>>()).unwrap()
        } else {
            Spline::through(&(0..=9).map(at).collect::<Vec<_>>(), None, None).unwrap()
        }
    }

    /// The part of a curve as `body::topology` gives it, a piece of a line between many places, and where it is.
    fn found(curve: &Spline, from: f64, to: f64) -> Segment {
        let (low, high) = curve.domain();
        let place = |i: usize| {
            let part = from + (to - from) * i as f64 / 600.0;
            curve.point(low + (high - low) * if part == 1.0 { 1.0 } else { part.rem_euclid(1.0) })
        };
        let points: Vec<Vec3> = (0..=600).map(place).collect();
        let spline = Spline::through(&points, None, None).unwrap();
        let (start, end) = spline.domain();
        Segment { curve: Curve::Spline(Arc::new(spline)), start, end }
    }

    #[test]
    fn the_rim_of_an_extruded_curve_is_that_curve() {
        let up = Vec3::Z * 4.0;
        for (is_closed, from, to) in [
            (false, 0.0, 1.0),
            (false, 0.9, 0.2),
            (true, 0.1, 0.6),
            (true, 0.8, 0.3),
            // Over the beginning of the curve, forwards and backwards, and from there on
            (true, 0.7, 1.4),
            (true, 0.3, -0.3),
            (true, 0.0, 0.4),
            (true, 0.0, -0.4),
            (true, 0.6, 1.0),
        ] {
            let curve = rim(is_closed);
            let surface = SplineSurface::extruded(&curve, up);
            // Both rims, and the same with u and v the other way around
            for (surface, z) in [(&surface, 0.0), (&surface, 4.0), (&surface.swapped(), 4.0)] {
                let raised = curve.moved(&Matrix { origin: Vec3::Z * z, ..Matrix::IDENTITY });
                let edge = found(&raised, from, to);
                let line = line(surface, &edge, false).unwrap();
                let (low, high) = line.domain();
                assert!(line.points.len() <= curve.points.len() + 4, "{} points", line.points.len());
                assert!((line.point(low) - edge.start_point()).length() < 1e-6, "{from} to {to}");
                assert!((line.point(high) - edge.end_point()).length() < 1e-6, "{from} to {to}");
                for i in 0..=100 {
                    let p = line.point(low + (high - low) * f64::from(i) / 100.0);
                    assert!((raised.point(raised.nearest(p)) - p).length() < 1e-12, "{from} to {to}: {i}");
                    assert!((edge.curve.point(edge.curve.nearest(p)) - p).length() < 1e-6, "{from} to {to}: {i}");
                }
            }
        }
    }

    #[test]
    fn a_ring_begins_with_its_surface_when_nothing_else_ends_there() {
        let curve = rim(true);
        let surface = SplineSurface::extruded(&curve, Vec3::Z);
        let (first, last) = curve.domain();
        for to in [1.3, -0.7] {
            let edge = found(&curve, 0.3, to);
            let begins = |alone: bool| {
                let line = line(&surface, &edge, alone).unwrap();
                let (low, high) = line.domain();
                assert!((line.length(low, high) - curve.length(first, last)).abs() < 1e-9);
                let (start, way) = (line.point(low), line.derivatives(low)[1]);
                assert!((start - line.point(high)).length() < 1e-12);
                (start, way.dot(curve.derivatives(curve.nearest(start))[1]) > 0.0)
            };
            assert_eq!(begins(true), (curve.point(first), to > 0.0));
            let (start, is_forward) = begins(false);
            assert!((start - edge.start_point()).length() < 1e-6 && is_forward == (to > 0.0));
        }
    }

    #[test]
    fn an_edge_across_a_surface_is_none_of_its_lines() {
        let surface = SplineSurface::extruded(&rim(false), Vec3::Z * 4.0);
        // It begins and ends in the same height and rises by a tenth of a millimetre between
        let (first, last) = surface.domain_u();
        let place = |i: i32| {
            let part = f64::from(i) / 100.0;
            surface.point(first + (last - first) * part, 0.5 + 0.1 * part * (1.0 - part))
        };
        let curve = Spline::through(&(0..=100).map(place).collect::<Vec<_>>(), None, None).unwrap();
        let (start, end) = curve.domain();
        let edge = Segment { curve: Curve::Spline(Arc::new(curve)), start, end };
        assert!(line(&surface, &edge, false).is_none());
    }
}
