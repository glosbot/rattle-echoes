// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Where the centres of all circles lie that touch two things.
//!
//! A point is a circle with the radius 0. A circle with the radius s touches one with the radius r when their centres
//! are s + r or the difference of both apart. For two circles s falls out when the two distances are added or taken from
//! each other: the sum or the difference is constant, which is an ellipse or a hyperbola around both centres. Beside a
//! line it is a parabola in the same way.

use super::{Demand, Thing, things};
use crate::plane::{REACH, TOUCH};
use crate::shapes::left;
use geom::{Curve, Frame, Segment, Spline};
use num::{Error, Result, Vec3};
use std::f64::consts::TAU;
use std::sync::Arc;

/// All curves on which the centres of the circles lie that touch two lines or circles or go through one or two points:
/// lines, circles, ellipses, parabolas and branches of hyperbolas. Each can be the curve of a `Demand::CentreOn`.
///
/// Open curves have no end by themselves. They reach `reach` millimetres to both sides of their axis; lines so far from
/// where two lines cross, from the middle between two centres, from the centre beside a line, or from the middle of the
/// first of two parallels. Parabolas and hyperbolas are exact splines of degree 2.
///
/// Refused: twice the same thing, and other demands than [`Demand::Touches`] and [`Demand::Passes`]. Missing: ellipses
/// and splines, beside which these curves have no formula.
pub fn centres(one: &Demand, two: &Demand, reach: f64) -> Result<Vec<Segment>> {
    if !(reach > TOUCH && reach <= REACH) {
        return Err(Error::refused(format!("a curve cannot reach {reach} mm")));
    }
    let (things, z) = things(&[*one, *two])?;
    let mut found = match (&things[0].1, &things[1].1) {
        (Thing::Line(p, normal), Thing::Line(q, other)) => {
            let middle =
                if let Demand::Touches(piece) = one { piece.curve.point((piece.start + piece.end) / 2.0) } else { *p };
            between_lines((Vec3 { z: 0.0, ..middle }, *normal), (*q, *other), reach)?
        }
        (Thing::Line(p, normal), round) | (round, Thing::Line(p, normal)) => {
            let (centre, radius) = circle(round)?;
            beside_line((*p, *normal), centre, radius, reach)
        }
        (one, two) => around_both(circle(one)?, circle(two)?, reach)?,
    };
    for piece in &mut found {
        match &mut piece.curve {
            Curve::Line { origin, .. } => origin.z = z,
            Curve::Circle { frame, .. } | Curve::Ellipse { frame, .. } => frame.origin.z = z,
            Curve::Spline(spline) => Arc::make_mut(spline).points.iter_mut().for_each(|p| p.z = z),
        }
    }
    Ok(found)
}

fn circle(thing: &Thing) -> Result<(Vec3, f64)> {
    match thing {
        Thing::Point(p) => Ok((*p, 0.0)),
        Thing::Circle(p, radius) => Ok((*p, *radius)),
        Thing::Curve(_) => Err(Error::missing("the centres of circles that touch an ellipse or a spline", "sketch")),
        _ => Err(Error::refused("centres lie between two curves or places that circles touch")),
    }
}

fn line(middle: Vec3, way: Vec3, reach: f64) -> Segment {
    Segment { curve: Curve::Line { origin: middle, direction: way }, start: -reach, end: reach }
}

fn between_lines((p, normal): (Vec3, Vec3), (q, other): (Vec3, Vec3), reach: f64) -> Result<Vec<Segment>> {
    let across = normal.cross(other).z;
    if across.abs() <= 1e-9 {
        let apart = (q - p).dot(normal);
        if apart.abs() <= TOUCH {
            return Err(Error::refused("both lines are the same"));
        }
        return Ok(vec![line(p + normal * (apart / 2.0), left(normal), reach)]);
    }
    // From p along the first line to the other one.
    let way = left(normal);
    let crossing = p + way * ((q - p).dot(other) / way.dot(other));
    let halves = [normal + other, normal - other];
    Ok(halves.into_iter().filter_map(Vec3::unit).map(|way| line(crossing, way, reach)).collect())
}

/// Parabolas with their focus in the centre. The line that belongs to each lies beside the given one by the radius.
fn beside_line((p, normal): (Vec3, Vec3), centre: Vec3, radius: f64, reach: f64) -> Vec<Segment> {
    let high = (centre - p).dot(normal);
    let shifts = if radius == 0.0 { vec![0.0] } else { vec![radius, -radius] };
    let parabola = |shift: f64| {
        let far = high - shift;
        if far.abs() <= TOUCH {
            return line(centre, normal, reach);
        }
        // y = x * x / (2 * far) above the vertex. The tangents of both ends meet as far below it.
        let vertex = centre - normal * (far / 2.0);
        let end = normal * (reach * reach / (2.0 * far));
        let side = left(normal) * reach;
        arch(vertex + end - side, vertex - end, vertex + end + side, 1.0)
    };
    shifts.into_iter().map(parabola).collect()
}

fn around_both((p, a): (Vec3, f64), (q, b): (Vec3, f64), reach: f64) -> Result<Vec<Segment>> {
    let far = (q - p).length();
    if far <= TOUCH && (a - b).abs() <= TOUCH {
        return Err(Error::refused("both circles or places are the same"));
    }
    let middle = (p + q) / 2.0;
    let along = (q - p).unit().unwrap_or(Vec3::X);
    let frame = Frame { origin: middle, x: along, y: left(along), z: Vec3::Z };
    let mut sums = vec![(a - b).abs(), a + b];
    // Beside a point both are the same.
    if a.min(b) == 0.0 {
        sums.pop();
    }
    let mut found = Vec::new();
    for sum in sums {
        let whole = |curve: Curve| Segment { curve, start: 0.0, end: TAU };
        let half = sum / 2.0;
        if far <= TOUCH {
            found.push(whole(Curve::Circle { frame, radius: half }));
        } else if (sum - far).abs() <= TOUCH {
            // Both circles touch: every place on the line through their centres is one.
            found.push(line(middle, along, reach));
        } else if sum > far {
            let minor = (sum - far) * (sum + far);
            found.push(whole(Curve::Ellipse { frame, major: half, minor: minor.sqrt() / 2.0 }));
        } else if sum <= TOUCH {
            found.push(line(middle, frame.y, reach));
        } else {
            // x = half * cosh(t), y = minor * sinh(t), and the tangent of an end meets the axis at half / cosh(t).
            let minor = ((far - sum) * (far + sum)).sqrt() / 2.0;
            let cosh = (reach / minor).hypot(1.0);
            for side in [1.0, -1.0] {
                let end = middle + along * (side * half * cosh);
                let up = frame.y * reach;
                found.push(arch(end - up, middle + along * (side * half / cosh), end + up, cosh));
            }
        }
    }
    Ok(found)
}

/// A conic by its ends, the place where their tangents meet, and the weight of that place.
fn arch(start: Vec3, apex: Vec3, end: Vec3, weight: f64) -> Segment {
    let knots = vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0];
    let spline = Spline { degree: 2, knots, points: vec![start, apex, end], weights: vec![1.0, weight, 1.0] };
    Segment { curve: Curve::Spline(Arc::new(spline)), start: 0.0, end: 1.0 }
}
