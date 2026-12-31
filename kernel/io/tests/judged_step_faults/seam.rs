// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Borders that run through the place where a surface or a curve begins.

use crate::judged::Case;
use crate::make::{back, block, ellipse, pushed, rod, v, without};
use body::{Body, Shapes, join};
use feature::{Axis, End};
use geom::{Curve, Segment, Spline};
use num::{Result, Vec3};
use std::sync::Arc;

const FAR: f64 = 200.0;

/// Without what has x (axis 0) or y (axis 1) of the other sign.
fn half(shapes: &mut Shapes, body: &Body, axis: usize, sign: f64) -> Body {
    let (mut low, mut high) = (v(-FAR, -FAR, -FAR), v(FAR, FAR, FAR));
    let side = if sign > 0.0 { &mut high } else { &mut low };
    if axis == 0 {
        side.x = 0.0
    } else {
        side.y = 0.0
    }
    without(shapes, body, low, high)
}

/// The closed uniform cubic spline over these poles, written as one spline of Bezier pieces.
pub fn closed(poles: &[Vec<f64>]) -> Spline {
    let p: Vec<Vec3> = poles.iter().map(|p| v(p[0], p[1], p[2])).collect();
    let n = p.len();
    let at = |i: usize| p[i % n];
    let mut points = Vec::new();
    for i in 0..n {
        let [a, b, c, d] = [at(i + n - 1), at(i), at(i + 1), at(i + 2)];
        if i == 0 {
            points.push((a + b * 4.0 + c) / 6.0);
        }
        points.extend([(b * 2.0 + c) / 3.0, (b + c * 2.0) / 3.0, (b + c * 4.0 + d) / 6.0]);
    }
    spline(points, n)
}

/// The open spline over these poles, clamped, with uniform inner knots.
pub fn open(poles: &[Vec<f64>]) -> Spline {
    let points: Vec<Vec3> = poles.iter().map(|p| v(p[0], p[1], p[2])).collect();
    let inner = points.len() - 4;
    let mut knots = vec![0.0; 4];
    knots.extend((1..=inner).map(|i| i as f64));
    knots.extend([(inner + 1) as f64; 4]);
    Spline { degree: 3, knots, points, weights: Vec::new() }
}

fn spline(points: Vec<Vec3>, pieces: usize) -> Spline {
    let mut knots = vec![0.0; 4];
    for i in 1..pieces {
        knots.extend([i as f64; 3]);
    }
    knots.extend([pieces as f64; 4]);
    Spline { degree: 3, knots, points, weights: Vec::new() }
}

pub fn segment(spline: Spline) -> Segment {
    let (start, end) = spline.domain();
    Segment { curve: Curve::Spline(Arc::new(spline)), start, end }
}

pub fn make(shapes: &mut Shapes, case: &Case) -> Result<Body> {
    let n = |name: &str| case.number(name);
    Ok(match case.name.as_str() {
        "ellipse_right_half" | "ellipse_left_half" => {
            let whole = pushed(shapes, &[ellipse(n("a"), n("b"))], 0.0, n("h"));
            half(shapes, &whole, 0, n("sign"))
        }
        "ellipse_wall_cut" => {
            let whole = pushed(shapes, &[ellipse(n("a"), n("b"))], 0.0, n("h"));
            without(shapes, &whole, v(-FAR, -FAR, -5.0), v(FAR, n("y"), 30.0))
        }
        "ellipse_ring_half" => {
            let hole = back(&ellipse(n("c"), n("d")));
            let whole = pushed(shapes, &[ellipse(n("a"), n("b")), hole], 0.0, n("h"));
            half(shapes, &whole, 1, 1.0)
        }
        "spline_prism_half" | "spline_prism_whole" => {
            let border = vec![(0, segment(closed(&case.rows("poles"))))];
            let whole = pushed(shapes, &[border], 0.0, n("h"));
            if case.name == "spline_prism_half" { half(shapes, &whole, 1, 1.0) } else { whole }
        }
        "ball_half_seam" => {
            let whole = feature::sphere(shapes, Vec3::ZERO, n("r"))?;
            half(shapes, &whole, 1, 1.0)
        }
        "cylinder_half_seam" => {
            let whole = rod(shapes, Vec3::ZERO, v(0.0, 0.0, n("h")), n("r"));
            half(shapes, &whole, 1, 1.0)
        }
        "cone_half_seam" => {
            let low = End { centre: Vec3::ZERO, radius: n("r") };
            let high = End { centre: v(0.0, 0.0, n("h")), radius: n("s") };
            let whole = feature::cone(shapes, low, high)?;
            half(shapes, &whole, 1, 1.0)
        }
        "torus_half_seam" => {
            let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
            let whole = feature::torus(shapes, &axis, n("ring"), n("tube"))?;
            half(shapes, &whole, 1, 1.0)
        }
        "ring_with_arms" => {
            let (z, reach, wide) = (n("z"), n("reach"), n("half"));
            let axis = Axis { origin: v(0.0, 0.0, z), direction: Vec3::Z };
            let ring = feature::torus(shapes, &axis, n("ring"), n("tube"))?;
            let one = block(shapes, v(-reach, -wide, z - wide), v(reach, wide, z + wide));
            let two = block(shapes, v(-wide, -reach, z - wide), v(wide, reach, z + wide));
            join(shapes, &[&ring, &one, &two])?
        }
        name => panic!("no body for the case {name}"),
    })
}
