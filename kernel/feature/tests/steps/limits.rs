// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Turns up to something, thin walls and outlines beside the axis: what the judges do not ask.

use crate::outlines::*;
use body::{Body, Shapes, join, topology};
use feature::{
    Axis, End, Extrude, Revolve, RevolveTo, TurnUntil, cone, extrude, projected_axis, revolve, revolve_thin, revolve_to,
};
use geom::{Curve, Frame, Segment, Spline, Surface};
use num::{Fault, Result, Vec3};
use sketch::Border;
use std::f64::consts::{FRAC_PI_2, PI, TAU};
use std::sync::Arc;

/// A square of 4 mm, 7 mm away from the axis of y. One radian of its turn holds 112 mm³.
fn square() -> Vec<Border> {
    vec![rectangle(v(5.0, -2.0), v(9.0, 2.0))]
}

fn step<'a>(place: &Frame, borders: &'a [Border], start: TurnUntil<'a>, end: TurnUntil<'a>) -> RevolveTo<'a> {
    let axis = Axis { origin: place.origin, direction: place.y };
    RevolveTo { place: *place, borders, axis, start, end, ahead: false, solid: true }
}

/// The volume of a closed body. After a cut its points lie on the facets, not all on the surfaces.
fn volume(shapes: &Shapes, body: &Body) -> f64 {
    body.mesh.check().unwrap();
    body::measure(shapes, body).unwrap().volume
}

/// The turned body and what it meets become one body without a wall or a gap between them, wherever they stand.
#[test]
fn joined_with_the_limit() {
    let mut random = Random(43);
    for _ in 0..4 {
        let (place, mut shapes, borders) = (random.frame(), Shapes::default(), square());
        let end = |y: f64| End { centre: place.point(Vec3::new(0.0, y, -7.0)), radius: 5.0 };
        let pin = cone(&mut shapes, end(-6.0), end(6.0)).unwrap();
        let parts = topology(&shapes, &pin).unwrap();
        let round = |s: u32| matches!(shapes.surfaces[s as usize], Surface::Cylinder { .. });
        let face = parts.faces.iter().position(|f| round(f.surface)).unwrap() as u32;
        let limits = [TurnUntil::Body(&pin), TurnUntil::Face { body: &pin, topology: &parts, face }];
        let mut sizes = Vec::new();
        for limit in limits {
            let body = revolve_to(&mut shapes, &step(&place, &borders, TurnUntil::Angle(0.0), limit)).unwrap();
            let whole = join(&shapes, &[&pin, &body]).unwrap();
            assert_eq!(body::pieces(&whole).unwrap().len(), 1);
            let (one, two) = (volume(&shapes, &pin), volume(&shapes, &body));
            near(volume(&shapes, &whole), one + two, 1e-6 * one);
            sizes.push(two);
        }
        near(sizes[0], sizes[1], 1e-6 * sizes[0]);
    }
}

/// The side of an extruded wave as a limit: the face alone and its whole body stop the outline in the same places.
#[test]
fn up_to_a_spline_surface() {
    let mut shapes = Shapes::default();
    let bow = |x: [f64; 2]| {
        let points = vec![v(x[0], -6.0), v(4.0, -5.0), v(8.0, -8.0), v(x[1], -6.0)];
        let spline = Spline { degree: 3, knots: [[0.0; 4], [1.0; 4]].concat(), points, weights: Vec::new() };
        Segment { curve: Curve::Spline(Arc::new(spline)), start: 0.0, end: 1.0 }
    };
    // Seen from above, with y of the plan along -z of space: the wave stands across the way of the square.
    let mut limited = |x: [f64; 2]| -> [Result<f64>; 2] {
        let plan = border(
            vec![
                line(v(x[1], -6.0), v(x[0], -6.0)),
                bow(x),
                line(v(x[1], -6.0), v(x[1], -14.0)),
                line(v(x[1], -14.0), v(x[0], -14.0)),
                line(v(x[0], -14.0), v(x[0], -6.0)),
            ][1..]
                .to_vec(),
        );
        // The outer border has to run counter-clockwise.
        let plan = reversed(&plan);
        let place = Frame { origin: Vec3::new(0.0, 5.0, 0.0), x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
        let raised = Extrude { place, borders: &[plan], start: 0.0, end: 10.0, taper: [0.0; 2], solid: true };
        let block = extrude(&mut shapes, &raised).unwrap();
        let parts = topology(&shapes, &block).unwrap();
        let wavy = |s: u32| matches!(shapes.surfaces[s as usize], Surface::Spline(_));
        let face = parts.faces.iter().position(|f| wavy(f.surface)).unwrap() as u32;
        let borders = vec![rectangle(v(8.0, -2.0), v(10.0, 2.0))];
        [TurnUntil::Body(&block), TurnUntil::Face { body: &block, topology: &parts, face }].map(|limit| {
            let body = revolve_to(&mut shapes, &step(&Frame::WORLD, &borders, TurnUntil::Angle(0.0), limit))?;
            Ok(volume(&shapes, &body))
        })
    };
    let [body, face] = limited([-1.0, 14.0]).map(|size| size.unwrap());
    near(body, face, 1e-6 * body);
    assert!(body > 20.0 && body < 72.0 * FRAC_PI_2, "{body}");
    // Too narrow for the outline: the face cannot go on, and nobody guesses.
    let [_, face] = limited([5.5, 14.0]);
    assert_eq!(face.unwrap_err().fault, Fault::Missing);
}

/// Planes through the axis, points and angles give what `revolve` gives.
#[test]
fn flat_ends() {
    let (mut random, borders) = (Random(44), square());
    let place = random.frame();
    let mut shapes = Shapes::default();
    let mut size = |start: TurnUntil, end: TurnUntil| {
        let body = revolve_to(&mut shapes, &step(&place, &borders, start, end)).unwrap();
        volume(&shapes, &body) / 112.0
    };
    let point = |x: f64, z: f64| TurnUntil::Point(place.point(Vec3::new(x, 3.0, z)));
    let own = Frame { origin: place.origin, x: place.x, y: place.y, z: place.z };
    let across = Frame { origin: place.origin, x: place.y, y: place.z, z: place.x };
    near(size(TurnUntil::Angle(0.0), TurnUntil::Angle(2.0)), 2.0, 1e-6);
    near(size(TurnUntil::Angle(0.0), point(-3.0, 0.0)), PI, 1e-6);
    near(size(TurnUntil::Angle(0.0), point(1.0, 1.0)), 1.75 * PI, 1e-6);
    near(size(point(1.0, 1.0), point(1.0, -1.0)), FRAC_PI_2, 1e-6);
    near(size(point(0.0, 1.0), TurnUntil::Angle(0.5)), FRAC_PI_2 + 0.5, 1e-6);
    // From its own plane the outline reaches this plane again after half a turn.
    near(size(TurnUntil::Angle(0.0), TurnUntil::Plane(&own)), PI, 1e-6);
    near(size(TurnUntil::Angle(0.0), TurnUntil::Plane(&across)), FRAC_PI_2, 1e-6);
    near(size(TurnUntil::Angle(2.0), TurnUntil::Plane(&across)), 1.5 * PI - 2.0, 1e-6);
    near(size(TurnUntil::Plane(&across), TurnUntil::Plane(&across)), PI, 1e-6);
}

#[test]
fn limits_that_cannot_be() {
    let (borders, mut shapes) = (square(), Shapes::default());
    let near_plane = Frame::around(Vec3::new(0.0, 0.0, -6.0), Vec3::new(0.3, 0.1, 1.0)).unwrap();
    let far_plane = Frame::around(Vec3::new(-2.0, 0.0, 0.0), Vec3::new(1.0, 0.1, 0.0)).unwrap();
    let mut why = |start: TurnUntil, end: TurnUntil, ahead: bool| {
        let step = RevolveTo { ahead, ..step(&Frame::WORLD, &borders, start, end) };
        let error = revolve_to(&mut shapes, &step).map(|_| ()).unwrap_err();
        assert_eq!(error.fault, Fault::Refused, "{error}");
    };
    why(TurnUntil::Angle(0.0), TurnUntil::Point(Vec3::Y), false);
    why(TurnUntil::Angle(0.0), TurnUntil::Point(Vec3::X), false);
    why(TurnUntil::Angle(0.0), TurnUntil::Angle(f64::NAN), false);
    why(TurnUntil::Angle(1.0), TurnUntil::Angle(0.5), false);
    // The first plane comes after the second one, and the inner corners never reach the first one.
    why(TurnUntil::Plane(&far_plane), TurnUntil::Angle(1.0), true);
    why(TurnUntil::Angle(0.0), TurnUntil::Plane(&near_plane), false);
}

/// Pappus gives the volume of a wall along an arc; what has no parallel curve of its own kind is missing.
#[test]
fn walls() {
    let mut shapes = Shapes::default();
    let mut wall = |outline: Border, angle: f64, sides: [f64; 2]| {
        let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Y };
        let step = Revolve { place: Frame::WORLD, borders: &[outline], axis, start: 0.0, end: angle, solid: true };
        revolve_thin(&mut shapes, &step, sides).map(|body| volume(&shapes, &body))
    };
    // Half a circle around (8, 0), open to the left: radii 4 and 2.5 over the angle π, by the integral of (8 + r cos t) r.
    let bow = border(vec![arc(v(8.0, 0.0), 3.0, -FRAC_PI_2, FRAC_PI_2)]);
    let size = |r: f64| 8.0 * PI * r * r / 2.0 + 2.0 * r * r * r / 3.0;
    let expected = 2.0 * (size(4.0) - size(2.5));
    near(wall(bow, 2.0, [0.5, 1.0]).unwrap(), expected, 1e-6 * expected);
    let frame = Frame { origin: v(9.0, 0.0), ..Frame::WORLD };
    let oval = Segment { curve: Curve::Ellipse { frame, major: 3.0, minor: 2.0 }, start: 0.0, end: TAU };
    assert_eq!(wall(border(vec![oval]), 1.0, [0.5, 0.0]).unwrap_err().fault, Fault::Missing);
    let line_on_the_axis = border(vec![line(v(0.0, 0.0), v(0.0, 5.0))]);
    assert_eq!(wall(line_on_the_axis, 1.0, [0.5, 0.0]).unwrap_err().fault, Fault::Refused);
}

/// An axis above the sketch, seen from above, turns the outline as one in the sketch does.
#[test]
fn an_axis_above_the_sketch() {
    let axis = Axis { origin: Vec3::new(1.0, 5.0, 8.0), direction: Vec3::new(0.0, 0.6, 0.8) };
    let found = projected_axis(&Frame::WORLD, &axis).unwrap();
    assert!((found.direction - Vec3::Y).length() < 1e-12 && (found.origin - v(1.0, 5.0)).length() < 1e-12);
    let mut shapes = Shapes::default();
    let step = Revolve { place: Frame::WORLD, borders: &square(), axis: found, start: 0.0, end: TAU, solid: true };
    let body = revolve(&mut shapes, &step).unwrap();
    near(volume(&shapes, &body), TAU * 16.0 * 6.0, 1e-3);
    let upright = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    assert_eq!(projected_axis(&Frame::WORLD, &upright).unwrap_err().fault, Fault::Refused);
}
