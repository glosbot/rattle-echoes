// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Small inputs of the faults that the random bodies showed.

use crate::make::{block, line, outline, pushed, rod, v};
use body::{Body, Shapes, cut, join};
use feature::Axis;
use geom::{Curve, Frame, Segment};
use num::{Matrix, Vec3};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

/// How the random body of the first two cases was turned.
fn turn(shapes: &mut Shapes, body: &Body) -> Body {
    let z = v(-0.65990, 0.69691, 0.28079).unit().unwrap();
    let y = z.cross(v(-0.15443, -0.49155, 0.85705)).unit().unwrap();
    let place = Matrix { x: y.cross(z), y, z, origin: Vec3::ZERO };
    feature::moved(shapes, body, &place).unwrap()
}

/// The upper part of a ball, from which a ring takes a piece. The border of its round face goes up and down around the ball.
fn cap_and_ring(shapes: &mut Shapes, turned: bool) -> Body {
    let cap = feature::sphere_part(shapes, &Frame::WORLD, 10.0, [3.7, 10.0], TAU).unwrap();
    let axis = Axis { origin: v(-1.8, 5.9, 8.5), direction: Vec3::Z };
    let ring = feature::torus(shapes, &axis, 9.3, 2.1).unwrap();
    let body = cut(shapes, &cap, &[&ring]).unwrap();
    if turned { turn(shapes, &body) } else { body }
}

/// A ball in the skin of which a thin plate leaves a narrow window.
fn ball_and_plate(shapes: &mut Shapes, turned: bool) -> Body {
    let ball = feature::sphere(shapes, Vec3::ZERO, 10.0).unwrap();
    let (at, half) = (v(1.0, -8.0, 5.0), v(15.0, 0.5, 5.5));
    let plate = block(shapes, at - half, at + half);
    let body = join(shapes, &[&ball, &plate]).unwrap();
    if turned { turn(shapes, &body) } else { body }
}

/// Half an ellipse turned around its long axis, by a half or a whole turn.
fn long_egg(shapes: &mut Shapes, angle: f64) -> Body {
    let frame = Frame { origin: Vec3::ZERO, x: Vec3::Y, y: -Vec3::X, z: Vec3::Z };
    let half = Segment { curve: Curve::Ellipse { frame, major: 4.0, minor: 2.0 }, start: PI, end: TAU };
    let back = line(half.end_point(), half.start_point());
    let step = feature::Revolve {
        place: Frame::WORLD,
        borders: &[outline(vec![half, back])],
        axis: Axis { origin: Vec3::ZERO, direction: Vec3::Y },
        start: 0.0,
        end: angle,
        solid: true,
    };
    feature::revolve(shapes, &step).unwrap()
}

/// Five straight pieces with a ball at each bend, joined one after the other.
fn bent_wire(shapes: &mut Shapes, bend: f64) -> Body {
    let mut at = Vec3::ZERO;
    let mut wire: Option<Body> = None;
    for i in 0..5 {
        let (sine, cosine) = (bend * f64::from(i)).sin_cos();
        let next = at + v(cosine, sine, 0.1).unit().unwrap() * 8.0;
        let piece = rod(shapes, at, next, 2.0);
        wire = Some(wire.map_or_else(|| piece.clone(), |wire| join(shapes, &[&wire, &piece]).unwrap()));
        if i < 4 {
            let ball = feature::sphere(shapes, next, 2.0).unwrap();
            wire = wire.map(|wire| join(shapes, &[&wire, &ball]).unwrap());
        }
        at = next;
    }
    wire.unwrap()
}

/// The area in a closed spline through 14 points, about 200 by 120 mm, raised by 2 mm: the side of an instrument.
fn spline_plate(shapes: &mut Shapes) -> Body {
    let mut drawing = sketch::Drawing::default();
    for i in 0..14 {
        let (sine, cosine) = (TAU * f64::from(i) / 14.0).sin_cos();
        // A waist in the middle
        let width = 60.0 - 18.0 * (1.0 - cosine * cosine).powi(3);
        drawing.point(v(100.0 * cosine, width * sine, 0.0));
    }
    let kind = sketch::CurveKind::Fitted { points: (0..14).collect(), closed: true, directions: [None, None] };
    drawing.curves.push(sketch::Curve { kind, construction: false, reference: false });
    let areas = sketch::areas(&drawing).unwrap();
    pushed(shapes, &areas[0].borders, 0.0, 2.0)
}

type Make = fn(&mut Shapes) -> Body;

pub fn all() -> Vec<(&'static str, Make)> {
    vec![
        ("cap and ring", |shapes| cap_and_ring(shapes, false)),
        ("cap and ring turned", |shapes| cap_and_ring(shapes, true)),
        ("ball and plate", |shapes| ball_and_plate(shapes, false)),
        ("ball and plate turned", |shapes| ball_and_plate(shapes, true)),
        ("bent wire 0.3", |shapes| bent_wire(shapes, 0.3)),
        ("bent wire 1.2", |shapes| bent_wire(shapes, 1.2)),
        ("spline plate", spline_plate),
        ("half egg", |shapes| long_egg(shapes, PI)),
        ("quarter egg", |shapes| long_egg(shapes, FRAC_PI_2)),
    ]
}
