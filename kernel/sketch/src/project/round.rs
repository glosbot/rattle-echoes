// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Splines that are circles: the way of a coil seen along its axis, and circles as some files write them.

use geom::{Curve, Segment, angle_near};
use num::Vec3;
use std::f64::consts::TAU;

/// A spline this close to a circle is that circle, in millimetres: two curves that are each 1e-6 mm beside the true one.
const ROUND: f64 = 2e-6;
/// Over fewer radians than this a spline that is something else can look like a circle.
const LEAST: f64 = 0.5;
/// An arc whose ends are this close is the whole circle, in millimetres. As far apart as ends may be in a sketch.
const CLOSED: f64 = crate::plane::TOUCH;

/// The circle or the arc that a spline is, walked in the same direction; the whole circle once when it goes around more
/// often. `None` for everything else, and for a spline that turns back on its way.
pub(super) fn as_circle(piece: &Segment) -> Option<Segment> {
    let Curve::Spline(spline) = &piece.curve else { return None };
    if spline.degree < 2 {
        return None;
    }
    let places: Vec<Vec3> = stops(piece, &spline.knots, spline.degree).into_iter().map(|t| spline.point(t)).collect();
    // Three places far from each other settle it, and most splines fail at the fourth
    let first = places[0];
    let farthest = |far: &dyn Fn(Vec3) -> f64| places.iter().copied().max_by(|a, b| far(*a).total_cmp(&far(*b)));
    let second = farthest(&|p| (p - first).length())?;
    let way = (second - first).unit()?;
    let third = farthest(&|p| (p - first).cross(way).length())?;
    let circle = Curve::circle_through([first, second, third]).ok()?;
    let Curve::Circle { frame, radius } = circle else { return None };
    let mut angle: f64 = 0.0;
    let mut steps = Vec::with_capacity(places.len());
    for &p in &places {
        let local = frame.local(p);
        if (local.x.hypot(local.y) - radius).hypot(local.z) > ROUND {
            return None;
        }
        let next = angle_near(local.y.atan2(local.x), angle);
        steps.push(next - angle);
        angle = next;
    }
    let turns_back = steps.iter().any(|step| step * angle < 0.0 && step.abs() * radius > ROUND);
    if angle.abs() < LEAST || turns_back {
        return None;
    }
    let is_whole = angle.abs() >= TAU - CLOSED / radius;
    let end = if is_whole { TAU.copysign(angle) } else { angle };
    Some(Segment { curve: Curve::Circle { frame, radius }, start: 0.0, end })
}

/// Parameters along the piece: more in each stretch between two knots than a curve of this degree can hide between.
pub(super) fn stops(piece: &Segment, knots: &[f64], degree: usize) -> Vec<f64> {
    let (low, high) = (piece.start.min(piece.end), piece.start.max(piece.end));
    let mut ends = vec![low];
    ends.extend(knots.iter().copied().filter(|&knot| knot > low && knot < high));
    ends.push(high);
    ends.dedup();
    let each = 2 * degree + 2;
    let between = |two: &[f64]| {
        let (from, way) = (two[0], two[1] - two[0]);
        (0..each).map(move |i| from + way * i as f64 / each as f64)
    };
    let mut stops: Vec<f64> = ends.windows(2).flat_map(between).collect();
    stops.push(high);
    if piece.end < piece.start {
        stops.reverse();
    }
    stops
}

#[cfg(test)]
mod tests {
    use super::*;
    use geom::Frame;
    use std::sync::Arc;

    fn arc(radius: f64, start: f64, end: f64) -> Segment {
        let frame = Frame::new(Vec3::new(3.0, -2.0, 1.0), Vec3::new(1.0, 2.0, 3.0), Vec3::X).unwrap();
        Segment { curve: Curve::Circle { frame, radius }, start, end }
    }

    fn spline(piece: &Segment) -> Segment {
        let spline = piece.to_spline();
        let (start, end) = spline.domain();
        Segment { curve: Curve::Spline(Arc::new(spline)), start, end }
    }

    #[test]
    fn exact_arcs_come_back() {
        for (start, end) in [(0.3, 2.0), (2.0, 0.3), (0.0, TAU), (1.0, 6.0), (-7.0, 5.0)] {
            let given = arc(12.5, start, end);
            let found = as_circle(&spline(&given)).expect("a circle");
            let turn = (end - start).clamp(-TAU, TAU);
            assert!((found.start_point() - given.start_point()).length() < 1e-9);
            let (Curve::Circle { frame, radius }, Curve::Circle { frame: own, .. }) = (&found.curve, &given.curve)
            else {
                panic!("no circle")
            };
            // The axis may point the other way: then the arc runs backwards around it, which is the same way in space
            let side = frame.z.dot(own.z);
            assert!((side.abs() - 1.0).abs() < 1e-12);
            assert!(((found.end - found.start) * side - turn).abs() < 1e-7, "{start} to {end}: {found:?}");
            assert!((radius - 12.5).abs() < 1e-8);
        }
    }

    #[test]
    fn others_stay() {
        // An ellipse with nearly equal axes, a parabola, and an arc of three degrees
        let frame = Frame::WORLD;
        let oval = Segment { curve: Curve::Ellipse { frame, major: 10.0, minor: 9.99998 }, start: 0.0, end: TAU };
        assert_eq!(as_circle(&spline(&oval)), None);
        let points = vec![Vec3::ZERO, Vec3::new(5.0, 10.0, 0.0), Vec3::X * 10.0];
        let knots = vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0];
        let bow = geom::Spline { degree: 2, knots, points, weights: Vec::new() };
        assert_eq!(as_circle(&Segment { curve: Curve::Spline(Arc::new(bow)), start: 0.0, end: 1.0 }), None);
        assert_eq!(as_circle(&spline(&arc(10.0, 0.0, 0.05))), None);
    }
}
