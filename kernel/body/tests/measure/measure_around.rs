// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The box around a face, against values that can be worked out by hand, wherever the body stands.

use crate::measure_spline::{round_side, spline, swept};
use crate::models::*;
use crate::shapes::*;
use body::measure::{Bounds, Patch};
use geom::{Curve, Frame, Segment};
use num::{Fault, Matrix, Vec3};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

/// The box around the face on a surface, where a matrix puts it.
fn around_face(model: &Model, surface: u32, place: &Matrix) -> Bounds {
    let topology = model.topology();
    let face = face_on(&topology, surface) as usize;
    Patch::new(&model.shapes, &model.body.mesh, &topology, face).unwrap().bounds(place).unwrap()
}

/// How far something reaches along each axis from the place of a point.
fn reaches(found: Bounds, centre: Vec3, half: Vec3, tolerance: f64) {
    assert!(close(found.min, centre - half, tolerance), "{found:?} instead of {half:?} around {centre:?}");
    assert!(close(found.max, centre + half, tolerance), "{found:?} instead of {half:?} around {centre:?}");
}

/// Asks for each axis how a direction leads along it.
fn each(ask: impl Fn(Vec3) -> f64) -> Vec3 {
    v(ask(Vec3::X), ask(Vec3::Y), ask(Vec3::Z))
}

/// How far a circle reaches along an axis.
fn round(radius: f64, normal: Vec3, axis: Vec3) -> f64 {
    radius * (1.0 - normal.dot(axis).powi(2)).max(0.0).sqrt()
}

#[test]
fn flat_and_straight_faces_reach_to_their_edges() {
    let model = drilled_block(5.0, 2.0, 0.0, 4.0);
    for by in places() {
        let up = by.vector(Vec3::Z);
        let square = |half: f64| each(|a| half * (by.vector(Vec3::X).dot(a).abs() + by.vector(Vec3::Y).dot(a).abs()));
        reaches(around_face(&model, 6, &by), by.point(Vec3::Z * 4.0), square(5.0), 1e-9);
        // The hole: a circle at each end.
        let hole = each(|a| round(2.0, up, a) + 2.0 * up.dot(a).abs());
        reaches(around_face(&model, 4, &by), by.point(Vec3::Z * 2.0), hole, 1e-9);
        // The same when the body itself stands there.
        reaches(around_face(&model.at_place(&by), 4, &Matrix::IDENTITY), by.point(Vec3::Z * 2.0), hole, 1e-8);
    }
}

#[test]
fn a_cone_reaches_to_its_tip() {
    let found = around_face(&cone(3.0, 0.0, 4.0), 0, &Matrix::IDENTITY);
    reaches(found, Vec3::Z * 2.0, v(3.0, 3.0, 2.0), 1e-9);
}

#[test]
fn balls_and_rings_reach_beyond_their_edges() {
    let caps = zones(5.0, &[-1.0, 3.0]);
    reaches(around_face(&caps, 0, &Matrix::IDENTITY), Vec3::Z * -3.0, v(24f64.sqrt(), 24f64.sqrt(), 2.0), 1e-9);
    reaches(around_face(&caps, 1, &Matrix::IDENTITY), Vec3::Z, v(5.0, 5.0, 2.0), 1e-9);
    reaches(around_face(&caps, 2, &Matrix::IDENTITY), Vec3::Z * 4.0, v(4.0, 4.0, 1.0), 1e-9);
    // The inner half of a ring has its edges at the top and at the bottom, and reaches less far.
    let bar = rounded_bar(5.0, 8.0, 1.0, 0.0);
    reaches(around_face(&bar, 3, &Matrix::IDENTITY), Vec3::Z * 7.5, v(5.0, 5.0, 0.5), 1e-9);
    for by in places() {
        reaches(around_face(&zones(5.0, &[]), 0, &by), by.origin, v(5.0, 5.0, 5.0), 1e-9);
        let ring_half = each(|a| round(8.0, by.vector(Vec3::Z), a) + 3.0);
        reaches(around_face(&ring(8.0, 3.0), 0, &by), by.origin, ring_half, 1e-9);
    }
}

#[test]
fn round_spline_surfaces_have_the_same_boxes() {
    let mut ball = zones(5.0, &[]);
    ball.shapes.surfaces[0] = spline(swept(0.0, 5.0, -FRAC_PI_2, FRAC_PI_2));
    let mut donut = ring(8.0, 3.0);
    donut.shapes.surfaces[0] = spline(swept(8.0, 3.0, 0.0, TAU));
    let mut bar = round_bar(5.0, 0.0, 8.0);
    bar.shapes.surfaces[0] = spline(round_side(5.0, 0.0, 8.0, 0.123));
    let mirror = Matrix { x: -Vec3::X, ..Matrix::IDENTITY };
    for by in places().into_iter().chain([mirror]) {
        let up = by.vector(Vec3::Z);
        reaches(around_face(&ball, 0, &by), by.origin, v(5.0, 5.0, 5.0), 2e-6);
        reaches(around_face(&donut, 0, &by), by.origin, each(|a| round(8.0, up, a) + 3.0), 2e-6);
        let half = each(|a| round(5.0, up, a) + 4.0 * up.dot(a).abs());
        reaches(around_face(&bar, 0, &by), by.point(Vec3::Z * 4.0), half, 2e-6);
    }
}

#[test]
fn a_matrix_that_bends_shapes_is_refused() {
    let (model, wide) = (round_bar(5.0, 0.0, 8.0), Matrix { x: Vec3::X * 2.0, ..Matrix::IDENTITY });
    let topology = model.topology();
    let patch = Patch::new(&model.shapes, &model.body.mesh, &topology, 0).unwrap();
    assert_eq!(patch.bounds(&wide).unwrap_err().fault, Fault::Refused);
}

#[test]
fn curves_together_have_one_box() {
    let arc = Segment { curve: Curve::Circle { frame: Frame::WORLD, radius: 2.0 }, start: 0.0, end: PI };
    let line = Segment { curve: Curve::Line { origin: v(0.0, -3.0, 1.0), direction: Vec3::X }, start: 0.0, end: 5.0 };
    let found = Bounds::of_curves([&arc, &line]).unwrap();
    assert!(close(found.min, v(-2.0, -3.0, 0.0), 1e-12) && close(found.max, v(5.0, 2.0, 1.0), 1e-12), "{found:?}");
    assert_eq!(Bounds::of_curves([]), None);
}
