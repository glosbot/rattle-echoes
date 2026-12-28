// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

use crate::outlines::*;
use crate::sound::sound;
use body::{Body, Measure, Shapes};
use feature::{Axis, Revolve, revolve};
use geom::{Curve, Frame, Segment, Surface};
use num::{Fault, Result, Vec3};
use sketch::Border;
use std::f64::consts::{FRAC_PI_2, PI, TAU};
use std::sync::Arc;

const UP: Axis = Axis { origin: Vec3::ZERO, direction: Vec3::Y };

/// Turns outlines in the x-y plane around an axis in that plane; `place` puts everything somewhere in space.
fn turn(shapes: &mut Shapes, place: &Frame, borders: &[Border], axis: Axis, start: f64, end: f64) -> Result<Body> {
    let axis = Axis { origin: place.point(axis.origin), direction: place.vector(axis.direction) };
    revolve(shapes, &Revolve { place: *place, borders, axis, start, end, solid: true })
}

/// Integrals along borders to the right of the y axis: of x over the area, and of x along the border. Turned by an
/// angle, that is the volume and the surface divided by the angle (Pappus). The third is the area.
fn pappus(borders: &[Border]) -> [f64; 3] {
    let (mut volume, mut surface, mut area) = (0.0, 0.0, 0.0);
    for (_, piece) in borders.iter().flatten() {
        let (a, b) = (piece.start_point(), piece.end_point());
        match &piece.curve {
            Curve::Line { .. } => {
                volume += (b.y - a.y) * (a.x * a.x + a.x * b.x + b.x * b.x) / 6.0;
                surface += (b - a).length() * (a.x + b.x) / 2.0;
                area += (b.y - a.y) * (a.x + b.x) / 2.0;
            }
            Curve::Circle { frame, radius: r } => {
                assert!(frame.x == Vec3::X && frame.y == Vec3::Y);
                let c = frame.origin.x;
                let whole = |t: f64| {
                    let (sin, cos) = t.sin_cos();
                    let square = t / 2.0 + sin * cos / 2.0;
                    let volume =
                        (c * c * r * sin + 2.0 * c * r * r * square + r.powi(3) * (sin - sin.powi(3) / 3.0)) / 2.0;
                    [volume, r * (c * t + r * sin), c * r * sin + r * r * square]
                };
                let (from, to) = (whole(piece.start), whole(piece.end));
                volume += to[0] - from[0];
                surface += (to[1] - from[1]).abs();
                area += to[2] - from[2];
            }
            _ => panic!("only lines and circles"),
        }
    }
    [volume, surface, area]
}

/// Compares with the formulas: the exact numbers to a millionth, the facets to 0.05 % of the volume or 0.0015 mm times the surface.
fn check(shapes: &Shapes, body: &Body, borders: &[Border], angle: f64) -> Measure {
    let [volume, surface, area] = pappus(borders);
    let caps = if angle < TAU - 1e-9 { 2.0 * area } else { 0.0 };
    let measure = sound(shapes, body);
    near(measure.volume, angle * volume, 1e-6 * angle * volume);
    near(measure.area, angle * surface + caps, 1e-6 * measure.area);
    near(size(&body.mesh).volume, angle * volume, (0.0005 * angle * volume).max(0.0015 * measure.area));
    measure
}

fn faces(shapes: &Shapes, body: &Body) -> usize {
    body::topology(shapes, body).unwrap().faces.len()
}

/// Level, upright and slanted lines, arcs that bulge out and in, and a hole.
fn profile(random: &mut Random, inner: f64) -> Vec<Border> {
    let (low, high) = (random.between(-20.0, 0.0), random.between(8.0, 30.0));
    let (radius, wide) = (random.between(0.5, 3.0), inner + random.between(12.0, 40.0));
    let outer = border(vec![
        line(v(inner, low), v(wide - radius, low)),
        arc(v(wide - radius, low + radius), radius, -FRAC_PI_2, 0.0),
        line(v(wide, low + radius), v(wide - 4.0, high)),
        line(v(wide - 4.0, high), v(inner + 2.0, high)),
        arc(v(inner, high), 2.0, 0.0, -FRAC_PI_2),
        line(v(inner, high - 2.0), v(inner, low)),
    ]);
    let hole = reversed(&circle(v(inner + 5.0, (low + high) / 2.0), random.between(0.5, 3.5)));
    vec![outer, hole]
}

#[test]
fn rings_and_parts_of_rings() {
    let mut random = Random(31);
    for round in 0..24 {
        let (place, mut shapes) = (random.frame(), Shapes::default());
        let borders = profile(&mut random, if round % 3 == 0 { 0.0 } else { 6.0 });
        let on_axis = usize::from(round % 3 == 0);
        let start = random.between(-3.0, 3.0);
        let angle = [TAU, random.between(0.01, 3.0), PI, random.between(3.2, 6.2)][round % 4];
        let body = turn(&mut shapes, &place, &borders, UP, start, start + angle).unwrap();
        let measure = check(&shapes, &body, &borders, angle);
        if !(angle == PI && on_axis == 1) {
            assert_eq!(faces(&shapes, &body), 7 - on_axis + if angle == TAU { 0 } else { 2 }, "round {round}");
        }
        // Only the arc at the bottom goes on smoothly, and only from the level line.
        assert_eq!(shapes.borders.len(), 1, "round {round}");
        // The centre lies in the middle of the turn, right-handed from the plane of the outline.
        if round % 4 != 0 {
            let middle = start + angle / 2.0;
            let away = place.x * middle.cos() - place.z * middle.sin();
            let centre = measure.centre - place.origin;
            let out = centre - place.y * centre.dot(place.y);
            assert!((out.unit().unwrap() - away).length() < 1e-5, "round {round}: {out:?} {away:?}");
        }
        // The other direction, and the ends the other way round.
        let back = turn(&mut shapes, &place, &borders, UP, start + angle, start).unwrap();
        assert_eq!(back, body);
    }
}

/// Half a turn puts both ends in one plane; they are one face when they touch on the axis.
#[test]
fn half_a_turn_has_one_flat_face() {
    let mut random = Random(35);
    let half = border(vec![arc(v(0.0, 0.0), 7.0, -FRAC_PI_2, FRAC_PI_2), line(v(0.0, 7.0), v(0.0, -7.0))]);
    for (borders, count) in [(vec![half], 2), (profile(&mut random, 0.0), 7)] {
        let mut shapes = Shapes::default();
        let body = turn(&mut shapes, &random.frame(), &borders, UP, 0.5, 0.5 + PI).unwrap();
        assert_eq!(faces(&shapes, &body), count);
    }
}

/// The area lies on the other side of the axis, the axis points down, the sketch looks from behind.
#[test]
fn every_side_of_the_axis() {
    let mut random = Random(32);
    let borders = profile(&mut random, 3.0);
    let [volume, ..] = pappus(&borders);
    let mirrored = |piece: &Segment| match &piece.curve {
        Curve::Line { .. } => {
            let flip = |p: Vec3| v(-p.x, p.y);
            line(flip(piece.end_point()), flip(piece.start_point()))
        }
        Curve::Circle { frame, radius } => {
            arc(v(-frame.origin.x, frame.origin.y), *radius, PI - piece.end, PI - piece.start)
        }
        _ => panic!("only lines and circles"),
    };
    let left: Vec<Border> =
        borders.iter().map(|b| border(b.iter().rev().map(|(_, piece)| mirrored(piece)).collect())).collect();
    for (borders, side) in [(&borders, 1.0), (&left, -1.0)] {
        for direction in [Vec3::Y, -Vec3::Y] {
            for angle in [1.0, TAU] {
                let (place, mut shapes) = (random.frame(), Shapes::default());
                let axis = Axis { origin: v(0.0, 77.0), direction };
                let body = turn(&mut shapes, &place, borders, axis, 0.0, angle).unwrap();
                let measure = sound(&shapes, &body);
                near(measure.volume, angle * volume, 1e-6 * angle * volume);
                if angle == 1.0 {
                    // Right-handed around y, x moves towards -z.
                    let towards = place.local(measure.centre).z;
                    assert!(towards * side * direction.y < -0.1, "{towards} {side} {direction:?}");
                }
            }
        }
    }
}

#[test]
fn areas_that_touch_the_axis() {
    let mut random = Random(33);
    // Half a disc, a cone, a spindle, a disc with a dent, a ring whose inside is a cone with its tip on the axis, two
    // triangles whose corners meet on the axis.
    let half = |r: f64| border(vec![arc(v(0.0, 0.0), r, -FRAC_PI_2, FRAC_PI_2), line(v(0.0, r), v(0.0, -r))]);
    let lens = border(vec![arc(v(0.0, 0.0), 5.0, 0.0, FRAC_PI_2), line(v(0.0, 5.0), v(5.0, 0.0))]);
    let cases: Vec<(Vec<Border>, usize)> = vec![
        (vec![half(7.0)], 1),
        (vec![polygon(&[v(0.0, 0.0), v(3.0, 0.0), v(0.0, 9.0)])], 2),
        (vec![polygon(&[v(0.0, 0.0), v(3.0, 4.0), v(0.0, 9.0)])], 2),
        (vec![lens], 2),
        (vec![polygon(&[v(0.0, 0.0), v(6.0, 0.0), v(6.0, 6.0)])], 3),
        (vec![polygon(&[v(0.0, 0.0), v(6.0, 1.0), v(6.0, 6.0)])], 3),
        (
            vec![
                polygon(&[v(0.0, 0.0), v(6.0, 1.0), v(6.0, 6.0)]),
                polygon(&[v(0.0, 0.0), v(4.0, -5.0), v(5.0, -4.0)]),
            ],
            6,
        ),
    ];
    for (i, (borders, count)) in cases.iter().enumerate() {
        for angle in [TAU, 0.7, PI, 5.0] {
            let (place, mut shapes) = (random.frame(), Shapes::default());
            let body = turn(&mut shapes, &place, borders, UP, 0.3, 0.3 + angle).unwrap();
            check(&shapes, &body, borders, angle);
            if angle != PI {
                let caps = if angle == TAU { 0 } else { 2 * borders.len() };
                assert_eq!(faces(&shapes, &body), count + caps, "case {i} {angle}");
            }
            assert_eq!(body::pieces(&body).unwrap().len(), borders.len(), "case {i} {angle}");
        }
    }
}

/// Circles away from the axis: a ring, a ring with a hole, and a hole that touches the rim from inside.
#[test]
fn round_tubes() {
    let mut random = Random(34);
    let touching = |angle: f64| {
        let centre = v(20.0 + 3.0 * angle.cos(), 3.0 * angle.sin());
        let rim = border(vec![arc(v(20.0, 0.0), 8.0, angle, angle + TAU)]);
        vec![rim, border(vec![arc(centre, 5.0, angle + TAU, angle)])]
    };
    let tube = vec![circle(v(20.0, 0.0), 8.0), reversed(&circle(v(20.0, 0.0), 7.5))];
    for (borders, count) in [(vec![circle(v(9.0, 2.0), 8.0)], 1), (tube, 2), (touching(0.0), 2), (touching(2.5), 2)] {
        for angle in [TAU, 1.3] {
            let (place, mut shapes) = (random.frame(), Shapes::default());
            let body = turn(&mut shapes, &place, &borders, UP, 0.0, angle).unwrap();
            check(&shapes, &body, &borders, angle);
            assert_eq!(faces(&shapes, &body), count + if angle == TAU { 0 } else { 2 }, "{borders:?}");
        }
    }
}

/// A thin cone in a cone, 0.004 mm apart: the facets must not cross.
#[test]
fn thin_walls() {
    let thin = 0.004;
    let borders = [polygon(&[v(10.0, 0.0), v(14.0, 20.0), v(14.0 - thin, 20.0), v(10.0 - thin, 0.0)])];
    let mut shapes = Shapes::default();
    let body = turn(&mut shapes, &Frame::WORLD, &borders, UP, 0.0, TAU).unwrap();
    let measure = sound(&shapes, &body);
    let [volume, ..] = pappus(&borders);
    near(measure.volume, TAU * volume, 1e-5 * TAU * volume);
    near(size(&body.mesh).volume, TAU * volume, 0.0015 * measure.area);
    for (t, surface) in body.mesh.triangles.iter().zip(&body.mesh.surfaces) {
        let corners = t.map(|i| body.mesh.points[i as usize]);
        let middle = (corners[0] + corners[1] + corners[2]) / 3.0;
        near(shapes.surfaces[*surface as usize].nearest(middle).distance, 0.0, thin / 10.0);
    }
}

/// Fillets of a turned part store their borders, and it goes together with extrusions and other turned parts.
#[test]
fn turned_parts_combine() {
    let mut shapes = Shapes::default();
    // A knob with a round top, a shaft in it, and a pin of the same radius as its bore.
    let knob = [border(vec![
        line(v(3.0, 0.0), v(12.0, 0.0)),
        line(v(12.0, 0.0), v(12.0, 8.0)),
        arc(v(9.0, 8.0), 3.0, 0.0, FRAC_PI_2),
        line(v(9.0, 11.0), v(3.0, 11.0)),
        line(v(3.0, 11.0), v(3.0, 0.0)),
    ])];
    let body = turn(&mut shapes, &Frame::WORLD, &knob, UP, 0.0, TAU).unwrap();
    assert_eq!(shapes.borders.len(), 2);
    let heights: Vec<f64> = shapes.borders.iter().map(|border| border.curve.start_point().y).collect();
    near(heights[0].min(heights[1]), 8.0, 1e-12);
    near(heights[0].max(heights[1]), 11.0, 1e-12);
    let from_above = Frame { origin: Vec3::ZERO, x: Vec3::X, y: -Vec3::Z, z: Vec3::Y };
    let pin = push(&mut shapes, from_above, &[circle(v(0.0, 0.0), 3.0)], 0.0, 11.0).unwrap();
    let filled = body::join(&shapes, &[&body, &pin]).unwrap();
    let [volume, ..] = pappus(&knob);
    let exact = TAU * volume + 99.0 * PI;
    near(body::measure(&shapes, &filled).unwrap().volume, exact, 1e-6 * exact);
    assert_eq!(faces(&shapes, &filled), 4, "no slivers are left in the bore");
    // Three wedges give the whole ring.
    let wedges: Vec<Body> = (0..3)
        .map(|i| turn(&mut shapes, &Frame::WORLD, &knob, UP, i as f64 * TAU / 3.0, (i + 1) as f64 * TAU / 3.0).unwrap())
        .collect();
    let whole = body::join(&shapes, &wedges.iter().collect::<Vec<_>>()).unwrap();
    near(volume_of(&shapes, &whole), TAU * volume, 1e-6 * TAU * volume);
    assert_eq!(body::pieces(&whole).unwrap().len(), 1);
}

fn volume_of(shapes: &Shapes, body: &Body) -> f64 {
    body::measure(shapes, body).unwrap().volume
}

#[test]
fn what_cannot_be_turned_is_refused() {
    let ring = [rectangle(v(2.0, 0.0), v(5.0, 5.0))];
    let mut shapes = Shapes::default();
    let mut try_with = |borders: &[Border], axis: Axis, angle: f64| {
        turn(&mut shapes, &Frame::WORLD, borders, axis, 0.0, angle).map(|_| ()).unwrap_err().to_string()
    };
    let crossing = try_with(&[rectangle(v(-1.0, 0.0), v(5.0, 5.0))], UP, TAU);
    assert!(crossing.contains("crosses the axis by 1 mm"), "{crossing}");
    try_with(&[circle(v(1.0, 0.0), 3.0)], UP, TAU);
    try_with(&[circle(v(0.0, 0.0), 3.0)], UP, TAU);
    try_with(&[polygon(&[v(0.0, 0.0), v(3.0, 0.0)])], UP, TAU);
    try_with(&ring, UP, 0.0);
    try_with(&ring, UP, 7.0);
    try_with(&ring, UP, f64::NAN);
    let beside = try_with(&ring, Axis { origin: Vec3::new(0.0, 0.0, 0.5), ..UP }, TAU);
    assert!(beside.contains("0.5 mm beside"), "{beside}");
    try_with(&ring, Axis { direction: Vec3::Z, ..UP }, TAU);
    try_with(&ring, Axis { direction: Vec3::new(0.0, 1.0, 1.0), ..UP }, TAU);
}

/// The kinds of surfaces: a wrong one would still pass as a mesh.
#[test]
fn surfaces_are_the_simplest_ones() {
    let mut shapes = Shapes::default();
    let ball = border(vec![arc(v(0.0, 0.0), 5.0, -FRAC_PI_2, FRAC_PI_2), line(v(0.0, 5.0), v(0.0, -5.0))]);
    turn(&mut shapes, &Frame::WORLD, &[ball], UP, 0.0, TAU).unwrap();
    turn(&mut shapes, &Frame::WORLD, &[rectangle(v(2.0, 0.0), v(5.0, 5.0))], UP, 0.0, TAU).unwrap();
    turn(&mut shapes, &Frame::WORLD, &[polygon(&[v(0.0, 0.0), v(4.0, 0.0), v(0.0, 4.0)])], UP, 0.0, TAU).unwrap();
    turn(&mut shapes, &Frame::WORLD, &[circle(v(9.0, 0.0), 2.0)], UP, 0.0, TAU).unwrap();
    let names = shapes.surfaces.iter().map(|surface| match surface {
        Surface::Plane { .. } => "plane",
        Surface::Cylinder { .. } => "cylinder",
        Surface::Cone { half_angle, .. } => {
            near(half_angle.abs(), PI / 4.0, 1e-15);
            "cone"
        }
        Surface::Sphere { .. } => "sphere",
        Surface::Torus { .. } => "torus",
        Surface::Spline(_) => "spline",
    });
    assert_eq!(names.collect::<Vec<_>>(), ["sphere", "plane", "cylinder", "plane", "cylinder", "cone", "torus"]);
}

/// An ellipse around (x, 0), 1 mm by 0.5 mm from its centre.
fn oval(x: f64, start: f64, end: f64) -> Segment {
    let frame = Frame { origin: v(x, 0.0), ..Frame::WORLD };
    Segment { curve: Curve::Ellipse { frame, major: 1.0, minor: 0.5 }, start, end }
}

/// Pappus: the area, or the length of its border, times the way of its centre.
#[test]
fn ellipses_turn() {
    // The series for the border of an ellipse in ((a - b) / (a + b))² = 1/9.
    let h: f64 = 1.0 / 9.0;
    let around = PI
        * 1.5
        * (1.0
            + h / 4.0
            + h.powi(2) / 64.0
            + h.powi(3) / 256.0
            + 25.0 * h.powi(4) / 16384.0
            + 49.0 * h.powi(5) / 65536.0);
    let mut random = Random(36);
    for (start, end) in [(0.0, TAU), (0.4, -0.5)] {
        let (place, angle) = (random.frame(), f64::abs(end - start));
        let mut shapes = Shapes::default();
        let body = turn(&mut shapes, &place, &[border(vec![oval(3.0, 0.0, TAU)])], UP, start, end).unwrap();
        let measure = sound(&shapes, &body);
        near(measure.volume, PI / 2.0 * 3.0 * angle, 1e-6 * measure.volume);
        let caps = if angle < TAU { PI } else { 0.0 };
        near(measure.area, around * 3.0 * angle + caps, 1e-6 * measure.area);
        assert_eq!(faces(&shapes, &body), if angle < TAU { 3 } else { 1 });

        // The outer half; its centre lies 4a/3π beside the middle.
        let half = border(vec![oval(3.0, -FRAC_PI_2, FRAC_PI_2), line(v(3.0, 0.5), v(3.0, -0.5))]);
        let body = turn(&mut shapes, &place, &[half], UP, start, end).unwrap();
        let measure = sound(&shapes, &body);
        near(measure.volume, PI / 4.0 * (3.0 + 4.0 / (3.0 * PI)) * angle, 1e-6 * measure.volume);
        assert_eq!(faces(&shapes, &body), if angle < TAU { 4 } else { 2 });
        assert!(shapes.surfaces.iter().any(|surface| matches!(surface, Surface::Cylinder { .. })));
    }
}

/// A circle written as a spline goes the same way as the circle itself, from both sides of the axis.
#[test]
fn splines_turn_like_the_circles_that_they_are() {
    let mut random = Random(37);
    for (x, direction) in [(2.0, Vec3::Y), (2.0, -Vec3::Y), (-2.0, Vec3::Y), (-2.0, -Vec3::Y)] {
        for (start, end) in [(0.0, 1.0), (0.5, -0.7)] {
            let (place, axis) = (random.frame(), Axis { origin: v(0.0, 3.0), direction });
            let round = circle(v(x, 0.0), 0.5);
            let spline = round[0].1.to_spline();
            let (from, to) = spline.domain();
            let written = Segment { curve: Curve::Spline(Arc::new(spline)), start: from, end: to };
            let [one, two] = [round, border(vec![written])].map(|area| {
                let mut shapes = Shapes::default();
                let body = turn(&mut shapes, &place, &[area], axis, start, end).unwrap();
                sound(&shapes, &body)
            });
            near(one.volume, two.volume, 1e-6 * one.volume);
            near(one.area, two.area, 1e-6 * one.area);
            near((one.centre - two.centre).length(), 0.0, 1e-5);
        }
    }
}

/// Curves that miss each other by a few 0.00001 mm, with arcs and with an ellipse.
#[test]
fn small_gaps_are_closed() {
    let round = border(vec![
        line(v(3.0, 0.0), v(6.0, 0.0)),
        arc(v(6.0, 2.0), 2.0, -FRAC_PI_2, FRAC_PI_2),
        line(v(6.0, 4.0), v(3.0, 4.0)),
        line(v(3.0, 4.0), v(3.0, 0.0)),
    ]);
    let half = border(vec![oval(3.0, -FRAC_PI_2, FRAC_PI_2), line(v(3.0, 0.5), v(3.0, -0.5))]);
    for (whole, expected) in [(round, 6), (half, 4)] {
        let mut shapes = Shapes::default();
        let [body, gaps] = [0.0, 1e-5].map(|by| {
            let body = turn(&mut shapes, &Frame::WORLD, &[apart(&whole, by)], UP, 0.0, 1.0).unwrap();
            assert_eq!(faces(&shapes, &body), expected);
            sound(&shapes, &body)
        });
        near(gaps.volume, body.volume, 2e-5 * body.area);
        let open = turn(&mut shapes, &Frame::WORLD, &[apart(&whole, 5e-5)], UP, 0.0, 1.0).unwrap_err();
        assert_eq!(open.fault, Fault::Refused, "{open}");
    }
}

/// An outline that crosses the axis is refused with the place that lies farthest on the other side.
#[test]
fn crossing_the_axis_is_refused_with_the_place() {
    let mut shapes = Shapes::default();
    let place = Frame { origin: Vec3::new(5.0, 7.0, 1.0), ..Frame::WORLD };
    for angle in [1.0, TAU] {
        let area = border(vec![oval(0.75, 0.0, TAU)]);
        let error = turn(&mut shapes, &place, &[area], UP, 0.0, angle).unwrap_err();
        assert_eq!(error.fault, Fault::Refused);
        assert!(error.text.contains("crosses the axis by 0.25 mm, farthest at (4.75, 7, 1)"), "{error}");
    }
    assert!(shapes.surfaces.is_empty());
}
