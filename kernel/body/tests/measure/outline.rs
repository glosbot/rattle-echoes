// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Outlines from one side, against areas worked out by hand.

use crate::models::{Model, box_model, cone, drilled_block, places, ring, round_bar, rounded_bar, zones};
use crate::shapes::v;
use area2d::Area;
use body::outline;
use geom::{Curve, Frame};
use num::{Fault, Vec2, Vec3};
use std::f64::consts::PI;

/// Seen against a direction.
fn from(direction: Vec3) -> Frame {
    Frame::around(Vec3::ZERO, direction).unwrap()
}

/// Seen from a direction that leans by an angle from the z axis towards x, with y upwards.
fn leaning(angle: f64) -> Frame {
    Frame::new(Vec3::ZERO, v(angle.sin(), 0.0, angle.cos()), v(angle.cos(), 0.0, -angle.sin())).unwrap()
}

fn seen(model: &Model, place: &Frame) -> Vec<Area> {
    outline(&model.shapes, &model.body, &model.topology(), place).unwrap()
}

/// The size of the only area, with the number of its lines and of its other curves.
fn only(areas: &[Area]) -> (f64, [usize; 2]) {
    assert_eq!(areas.len(), 1);
    let pieces: Vec<&Curve> = areas[0].borders.iter().flatten().map(|(_, piece)| &piece.curve).collect();
    let lines = pieces.iter().filter(|curve| matches!(curve, Curve::Line { .. })).count();
    (areas[0].size, [lines, pieces.len() - lines])
}

fn near(value: f64, wanted: f64) {
    assert!((value - wanted).abs() <= 1e-8 * wanted, "{value} instead of {wanted}");
}

#[test]
fn a_box() {
    let model = box_model(v(1.0, 2.0, 3.0), v(5.0, 5.0, 10.0));
    let (size, kinds) = only(&seen(&model, &Frame::WORLD));
    near(size, 12.0);
    assert_eq!(kinds, [4, 0]);
    // Along a diagonal, each side of 4 x 3, 3 x 7 and 4 x 7 counts with its part of the direction.
    let (size, kinds) = only(&seen(&model, &from(v(1.0, 1.0, 1.0))));
    near(size, (12.0 + 21.0 + 28.0) / 3f64.sqrt());
    assert_eq!(kinds, [6, 0]);
}

#[test]
fn a_round_bar_upright_on_its_side_and_at_a_slope() {
    let model = round_bar(3.0, 0.0, 10.0);
    let (size, kinds) = only(&seen(&model, &Frame::WORLD));
    near(size, 9.0 * PI);
    assert_eq!(kinds, [0, 1]);
    let (size, kinds) = only(&seen(&model, &from(Vec3::X)));
    near(size, 60.0);
    assert_eq!(kinds, [4, 0]);
    // Two half ellipses with a rectangle between them
    for angle in [0.3f64, 0.8, 1.4] {
        let (size, kinds) = only(&seen(&model, &leaning(angle)));
        near(size, 60.0 * angle.sin() + 9.0 * PI * angle.cos());
        assert_eq!(kinds, [2, 2]);
    }
}

#[test]
fn a_cone() {
    // 3 mm wide at the bottom and 10 mm high
    let model = cone(3.0, 0.0, 10.0);
    near(only(&seen(&model, &from(Vec3::Y))).0, 30.0);
    near(only(&seen(&model, &from(-Vec3::Z))).0, 9.0 * PI);
    // The tip lies within the circle at the bottom, and it hides behind it.
    near(only(&seen(&model, &leaning(0.2))).0, 9.0 * PI * 0.2f64.cos());
    // Beside it: two lines from the tip touch the ellipse. Stretched to a circle, the tip is 10 tan(angle) away.
    let angle = 0.8f64;
    let away = 10.0 * angle.tan();
    let circle = 9.0 * (PI - (3.0 / away).acos()) + 3.0 * (away * away - 9.0).sqrt();
    let (size, kinds) = only(&seen(&model, &leaning(angle)));
    near(size, circle * angle.cos());
    assert_eq!(kinds, [2, 1]);
}

#[test]
fn a_hole_is_open_where_one_looks_through() {
    // 20 x 20 x 4 mm with a hole of 6 mm
    let model = drilled_block(10.0, 3.0, 0.0, 4.0);
    let areas = seen(&model, &Frame::WORLD);
    near(only(&areas).0, 400.0 - 9.0 * PI);
    assert_eq!(areas[0].borders.len(), 2);
    // At a slope both ends of the hole cover each other in part: two circles, 4 tan(angle) apart and pressed flat
    let angle = 0.6f64;
    let away = 4.0 * angle.tan();
    let lens = 18.0 * (away / 6.0).acos() - away / 2.0 * (36.0 - away * away).sqrt();
    let areas = seen(&model, &leaning(angle));
    near(only(&areas).0, 400.0 * angle.cos() + 80.0 * angle.sin() - lens * angle.cos());
    assert_eq!(areas[0].borders.len(), 2);
    // Too steep to see through
    assert_eq!(seen(&model, &leaning(1.2))[0].borders.len(), 1);
}

#[test]
fn a_ball_and_a_ring() {
    let ball = zones(5.0, &[-2.0, 1.0]);
    for by in places() {
        let model = ball.at_place(&by);
        near(only(&seen(&model, &Frame::around(by.origin, v(0.3, 0.4, 0.8)).unwrap())).0, 25.0 * PI);
    }
    let model = ring(10.0, 3.0);
    let areas = seen(&model, &Frame::WORLD);
    let (size, kinds) = only(&areas);
    near(size, (169.0 - 49.0) * PI);
    assert_eq!((kinds, areas[0].borders.len()), ([0, 2], 2));
    // On its side: two half circles and what lies between them
    let (size, _) = only(&seen(&model, &from(Vec3::X)));
    near(size, 9.0 * PI + 120.0);
}

/// Whether a triangle covers a point.
fn covers([a, b, c]: [Vec2; 3], p: Vec2) -> bool {
    let sides = [(b - a).cross(p - a), (c - b).cross(p - b), (a - c).cross(p - c)];
    sides.iter().all(|&side| side > 0.0) || sides.iter().all(|&side| side < 0.0)
}

#[test]
fn every_outline_covers_what_the_triangles_cover() {
    let models = [
        round_bar(3.0, 0.0, 10.0),
        cone(3.0, 1.0, 4.0),
        drilled_block(10.0, 3.0, 0.0, 4.0),
        ring(10.0, 3.0),
        rounded_bar(4.0, 6.0, 1.0, 0.0),
    ];
    for (i, model) in models.iter().enumerate() {
        for k in 0..12 {
            // Directions all over a ball
            let (height, turn) = (1.0 - (2 * k + 1) as f64 / 12.0, 2.4 * k as f64);
            let flat = (1.0 - height * height).sqrt();
            let place = from(v(flat * turn.cos(), flat * turn.sin(), height));
            let areas = seen(model, &place);
            let mesh = &model.body.mesh;
            let flat = mesh.points.iter().map(|&p| place.local(p));
            let points: Vec<Vec2> = flat.map(|p| Vec2::new(p.x, p.y)).collect();
            let triangles: Vec<[Vec2; 3]> =
                mesh.triangles.iter().map(|t| t.map(|point| points[point as usize])).collect();
            for (x, y) in (0..961).map(|i| ((i % 31) as f64 - 15.013, (i / 31) as f64 - 14.993)) {
                let p = Vec2::new(x, y);
                let is_near = |piece: &geom::Segment| {
                    let foot = piece.curve.point(piece.nearest(v(x, y, 0.0)));
                    (foot - v(x, y, 0.0)).length() < 0.01
                };
                if areas.iter().flat_map(|area| area.borders.iter().flatten()).any(|(_, piece)| is_near(piece)) {
                    continue;
                }
                let is_covered = triangles.iter().any(|&t| covers(t, p));
                assert_eq!(around(&areas, p), is_covered, "model {i}, direction {k}, at {x} {y}");
            }
        }
    }
}

/// Whether a point lies in one of the areas: how often their borders go around it.
fn around(areas: &[Area], p: Vec2) -> bool {
    let mut turns = 0.0;
    for (_, piece) in areas.iter().flat_map(|area| area.borders.iter().flatten()) {
        let at = |k: u32| {
            let q = piece.curve.point(piece.start + (piece.end - piece.start) * k as f64 / 256.0);
            Vec2::new(q.x, q.y) - p
        };
        turns += (0..256).map(|k| at(k).cross(at(k + 1)).atan2(at(k).dot(at(k + 1)))).sum::<f64>();
    }
    turns > PI
}

#[test]
fn what_has_no_outline() {
    let open = box_model(v(0.0, 0.0, 0.0), v(1.0, 1.0, 1.0)).open();
    let error = outline(&open.shapes, &open.body, &body::Topology::default(), &Frame::WORLD).unwrap_err();
    assert_eq!(error.fault, Fault::Refused);
}
