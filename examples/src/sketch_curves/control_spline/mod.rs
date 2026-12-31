// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Spline pulled by its points.

mod cam;
mod light_rail;
mod mouse;
mod propeller;

use crate::Example;
use crate::Stage;
use crate::draw::{dots, line, rectangle, rod, wires};
use echoes_kernel::{
    Body, Error, Frame, Result, Shapes, Vec3,
    curve::{Curve, Segment},
    sketch::{self, CurveKind, Drawing},
    solid::{Sweep, sweep},
};

pub(super) const ABOUT: &str = "Draws a smooth curve that is pulled towards a row of points, without going through most \
                                of them. Moving one point changes only the part of the curve near it.";

pub(super) const EXAMPLES: &[Example] = &[mouse::EXAMPLE, propeller::EXAMPLE, cam::EXAMPLE, light_rail::EXAMPLE];

/// The integral of x dy along the spline that these control points pull: by Green's theorem the area between curves adds
/// up from such pieces. It is worked out here from scratch, as a second way beside the kernel: the knots are evenly
/// spaced, a point of the curve is mixed from its neighbours again and again (de Boor), and Gauss's rule with five places
/// is exact for every span up to degree 5.
fn x_dy(points: &[Vec3], degree: usize) -> f64 {
    let spans = points.len() - degree;
    let knot = |i: usize| i.saturating_sub(degree).min(spans) as f64;
    // The derivative of a spline is a spline of one degree less, pulled by the differences of the points.
    let steps: Vec<Vec3> = (0..points.len() - 1)
        .map(|i| (points[i + 1] - points[i]) * (degree as f64 / (knot(i + degree + 1) - knot(i + 1))))
        .collect();
    const GAUSS: [(f64, f64); 5] = [
        (-0.906_179_845_938_664, 0.236_926_885_056_189),
        (-0.538_469_310_105_683, 0.478_628_670_499_366),
        (0.0, 0.568_888_888_888_889),
        (0.538_469_310_105_683, 0.478_628_670_499_366),
        (0.906_179_845_938_664, 0.236_926_885_056_189),
    ];
    let mut sum = 0.0;
    for span in 0..spans {
        for (place, weight) in GAUSS {
            let t = span as f64 + (place + 1.0) / 2.0;
            let at = value(points, degree, &knot, span + degree, t);
            let way = value(&steps, degree - 1, &|i| knot(i + 1), span + degree - 1, t);
            sum += weight / 2.0 * at.x * way.y;
        }
    }
    sum
}

/// The point of a spline at `t`, which lies in the span that starts at knot number `span`.
fn value(points: &[Vec3], degree: usize, knot: &dyn Fn(usize) -> f64, span: usize, t: f64) -> Vec3 {
    let mut near: Vec<Vec3> = (0..=degree).map(|i| points[span - degree + i]).collect();
    for round in 1..=degree {
        for i in (round..=degree).rev() {
            let low = knot(span - degree + i);
            let share = (t - low) / (knot(span + 1 + i - round) - low);
            near[i] = near[i - 1] * (1.0 - share) + near[i] * share;
        }
    }
    near[degree]
}

/// A curve that lies in one plane as a thin wire of square section, so that one sees it.
fn thin(shapes: &mut Shapes, curve: &Segment, thickness: f64) -> Result<Body> {
    if let Curve::Line { .. } = curve.curve {
        return rod(shapes, curve.start_point(), curve.end_point(), thickness / 2.0);
    }
    let start = curve.start_point();
    let way = curve.curve.tangent(curve.start).ok_or_else(|| Error::broken("a curve without a direction"))?;
    // Any direction across the curve: one of the axes is far enough from it.
    let other = if way.z.abs() < 0.7 { Vec3::Z } else { Vec3::Y };
    let across = other.cross(way);
    let place = Frame::new(start, way, across).ok_or_else(|| Error::broken("a curve without a plane across it"))?;
    let half = Vec3::new(thickness / 2.0, thickness / 2.0, 0.0);
    let section = rectangle(-half, half)?;
    let step = Sweep {
        place,
        borders: std::slice::from_ref(&section),
        path: std::slice::from_ref(curve),
        keeps_direction: false,
        twist: 0.0,
        scale: 1.0,
        solid: true,
    };
    sweep(shapes, &step)
}

/// Adds a curve to a drawing as it is and gives its number.
fn draw_curve(drawing: &mut Drawing, kind: CurveKind) -> u32 {
    drawing.curves.push(sketch::Curve { kind, construction: false, reference: false });
    drawing.curves.len() as u32 - 1
}

/// A spline or a line at another place, to show it beside the part.
fn shifted(curve: &Segment, place: &dyn Fn(Vec3) -> Vec3) -> Result<Segment> {
    match &curve.curve {
        Curve::Spline(spline) => {
            let mut spline = (**spline).clone();
            for point in &mut spline.points {
                *point = place(*point);
            }
            Ok(Segment { curve: Curve::Spline(spline.into()), ..curve.clone() })
        }
        _ => line(place(curve.start_point()), place(curve.end_point())),
    }
}

/// The points that pull some curves as dots, with thin lines from each to the next of its row.
fn net(stage: &mut Stage, rows: &[Vec<Vec3>], thickness: f64, ball: f64) -> Result<()> {
    let mut lines = Vec::new();
    for row in rows {
        for pair in row.windows(2) {
            lines.push(line(pair[0], pair[1])?);
        }
    }
    let lines = wires(&mut stage.shapes, &lines, thickness)?;
    stage.mark("Lines between the points", lines)?;
    // Where two rows share a place, one dot is enough.
    let mut places: Vec<Vec3> = Vec::new();
    for point in rows.iter().flatten() {
        if places.iter().all(|other| (*other - *point).length() > ball) {
            places.push(*point);
        }
    }
    let balls = dots(&mut stage.shapes, &places, ball)?;
    stage.mark("Points that pull the curves", balls)
}
