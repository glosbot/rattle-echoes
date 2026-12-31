// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Numbers that are no curve and no surface are an error, never an answer.

use geom::crossing::{Area, Borders, curve_and_curve, curve_and_surface, surfaces};
use geom::{Curve, Frame, Segment, Spline, Surface};
use num::Vec3;
use std::f64::consts::PI;

const NONE: [f64; 3] = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY];

fn ball(radius: f64) -> Surface {
    Surface::Sphere { frame: Frame::WORLD, radius }
}

/// A frame whose x axis is as long as asked.
fn stretched(length: f64) -> Frame {
    Frame { x: Vec3::X * length, ..Frame::WORLD }
}

#[test]
fn a_frame_has_three_axes_of_length_one() {
    let turned = Frame::around(Vec3::new(1e6, -3.0, 0.2), Vec3::new(1.0, 2.0, -3.0)).unwrap();
    for frame in [Frame::WORLD, turned, stretched(1.0 + 5e-7)] {
        assert_eq!(frame.check(), Ok(()));
    }
    for length in [2.0, 0.0, -1.0, 1.0 + 2e-6, NONE[0], NONE[1]] {
        assert!(stretched(length).check().is_err(), "{length}");
    }
    assert!(Frame { y: Vec3::new(0.6, 0.8, 0.0), ..Frame::WORLD }.check().is_err());
    for number in NONE {
        assert!(Frame { origin: Vec3::new(0.0, number, 0.0), ..Frame::WORLD }.check().is_err());
    }
}

#[test]
fn surfaces_that_are_none_do_not_cross() {
    let good = Area::whole(ball(5.0));
    let far = |number: f64| Frame { origin: Vec3::X * number, ..Frame::WORLD };
    let mut bad: Vec<Surface> = [0.0, -5.0].into_iter().chain(NONE).map(ball).collect();
    bad.extend(NONE.map(|number| Surface::Plane { frame: far(number) }));
    bad.extend(NONE.map(|half_angle| Surface::Cone { frame: Frame::WORLD, radius: 1.0, half_angle }));
    bad.push(Surface::Cylinder { frame: stretched(2.0), radius: 1.0 });
    bad.push(Surface::Torus { frame: Frame::WORLD, major: 5.0, minor: 0.0 });
    for surface in bad {
        let one = Area::whole(surface.clone());
        assert!(surfaces(&one, &good, 1e-6).is_err(), "{surface:?}");
        assert!(surfaces(&good, &one, 1e-6).is_err(), "{surface:?}");
    }
    let window = Area { surface: ball(5.0), borders: Borders::Window([-PI, PI, f64::NAN, 1.0]) };
    assert!(surfaces(&window, &good, 1e-6).is_err());
}

#[test]
fn curves_that_are_none_meet_nothing() {
    let line = |origin: Vec3, end: f64| Segment { curve: Curve::Line { origin, direction: Vec3::X }, start: 0.0, end };
    let circle = |radius: f64| Segment { curve: Curve::Circle { frame: Frame::WORLD, radius }, start: 0.0, end: 1.0 };
    let good = line(Vec3::ZERO, 9.0);
    assert_eq!(curve_and_surface(&good, &Area::whole(ball(5.0))).unwrap().places.len(), 1);
    for bad in [line(Vec3::Y * f64::NAN, 1.0), line(Vec3::ZERO, f64::INFINITY), circle(0.0), circle(f64::NAN)] {
        assert!(curve_and_surface(&bad, &Area::whole(ball(5.0))).is_err(), "{bad:?}");
        assert!(curve_and_curve(&bad, &good).is_err() && curve_and_curve(&good, &bad).is_err(), "{bad:?}");
    }
}

#[test]
fn an_empty_piece_of_a_spline_is_refused() {
    let spline = Spline::through(&[Vec3::ZERO, Vec3::X, Vec3::Y], None, None).unwrap();
    let end = spline.domain().0;
    let empty = Segment { curve: Curve::Spline(spline.into()), start: end, end };
    let good = Segment { curve: Curve::Line { origin: Vec3::ZERO, direction: Vec3::X }, start: 0.0, end: 9.0 };
    assert!(curve_and_curve(&empty, &good).is_err() && curve_and_curve(&good, &empty).is_err());
    assert!(curve_and_surface(&empty, &Area::whole(ball(5.0))).is_err());
    // As a spline it is its one point
    let point = empty.to_spline();
    assert_eq!((point.points.len(), point.point(end)), (2, Vec3::ZERO));
}
