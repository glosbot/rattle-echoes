// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Every case of `cases/judged/validate-rest-sketch.txt`, drawn in a sketch and measured.

use crate::offset_rows::{add, corners, raised};
use crate::told::{told, vec};
use crate::{judged, offsets};
use geom::{Curve, Frame, Segment, Spline};
use num::{Result, Vec3};
use sketch::{CurveKind, Drawing, areas, offset_with, paths, shapes};
use std::sync::Arc;

/// The tilted plane of a case: its points have z = 0 there.
pub fn plane(case: &judged::Case) -> Frame {
    let [origin, z, x] = ["origin", "z", "x"].map(|name| vec(case.three(name)));
    Frame::new(origin, z, x).expect("a plane of a case")
}

/// Draws an exact curve from a point at its start to a point at its end.
pub fn exact(drawing: &mut Drawing, curve: Segment) -> u32 {
    let (start, end) = (drawing.point(curve.start_point()), drawing.point(curve.end_point()));
    add(drawing, CurveKind::Exact { curve, start, end })
}

fn spline_of(degree: usize, points: Vec<Vec3>, knots: Vec<f64>, weights: Vec<f64>) -> Segment {
    let spline = Spline { degree, knots, points, weights };
    let (start, end) = spline.domain();
    Segment { curve: Curve::Spline(Arc::new(spline)), start, end }
}

/// The piece that a sketch gives for a curve that was drawn in it, through `paths`.
fn walked(drawing: &Drawing, curve: u32) -> Result<Segment> {
    Ok(paths(drawing, &[curve])?.remove(0).remove(0).1)
}

fn rows_of(case: &judged::Case, name: &str) -> Vec<Vec3> {
    case.rows(name).iter().map(|row| vec([row[0], row[1], row[2]])).collect()
}

/// The control or NURBS curve of a case, drawn in a sketch, with its points as they are or mapped into a plane.
fn drawn_spline(drawing: &mut Drawing, case: &judged::Case, map: impl Fn(Vec3) -> Vec3) -> u32 {
    let degree = case.number("degree") as usize;
    let places: Vec<Vec3> = rows_of(case, "points").into_iter().map(map).collect();
    if case.word("what") == "nurbs" || case.word("what") == "area" && case.number("exact") == 1.0 {
        let curve = spline_of(degree, places, case.list("knots"), case.list("weights"));
        return exact(drawing, curve);
    }
    let points = places.iter().map(|&p| drawing.point(p)).collect();
    add(drawing, CurveKind::Control { points, degree, closed: false })
}

#[test]
fn curves() {
    judged::compare("validate-rest-sketch", |case| {
        let mut drawing = Drawing::default();
        match case.word("what") {
            "line" => {
                let number = shapes::line(&mut drawing, vec(case.three("a")), vec(case.three("b")))?;
                told(&walked(&drawing, number)?, 5)
            }
            "arc" => {
                let frame = plane(case);
                let radius = case.number("radius");
                let [low, high] = ["low", "high"].map(|name| case.number(name).to_radians());
                let number = if case.three("z") == [0.0, 0.0, 1.0] {
                    // Level, above the sketch: an ordinary arc of the drawing.
                    let at = |angle: f64| frame.origin + Vec3::new(angle.cos(), angle.sin(), 0.0) * radius;
                    shapes::arc_by_centre(&mut drawing, frame.origin, at(low), at(high))?
                } else {
                    exact(&mut drawing, Segment { curve: Curve::Circle { frame, radius }, start: low, end: high })
                };
                told(&walked(&drawing, number)?, 5)
            }
            "control" | "nurbs" => {
                let number = drawn_spline(&mut drawing, case, |p| p);
                told(&walked(&drawing, number)?, 5)
            }
            "area" => {
                let frame = plane(case);
                let number = drawn_spline(&mut drawing, case, |p| frame.point(p));
                let curve = drawing.segment(number)?;
                let (start, end) = (curve.start_point(), curve.end_point());
                shapes::line(&mut drawing, end, start)?;
                raised(&areas(&drawing)?)
            }
            "offset" => {
                let frame = plane(case);
                let rows = case.rows("outline");
                let old = offsets::run(&mut drawing, &rows, &frame);
                let side = case.number("side");
                let towards = offsets::towards(&rows, &frame, side);
                let new = offset_with(&mut drawing, &old, towards, case.number("d"), corners(case))?;
                offsets::closed(&mut drawing, &old, &new)?;
                raised(&areas(&drawing)?)
            }
            other => panic!("{other}"),
        }
    });
}
