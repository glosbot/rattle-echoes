// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

use crate::outlines::*;
use crate::sound::sound;
use body::{Body, Shapes};
use feature::{Axis, Row, circle as around, mirror, moved, rows, scale, turn};
use geom::Frame;
use num::{Matrix, Vec3};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

fn apart(a: Vec3, b: Vec3, limit: f64) {
    assert!((a - b).length() <= limit, "{a:?} is not {b:?}");
}

/// Rounded corners, a round hole and a square one: planes, cylinders and stored borders.
fn plate(shapes: &mut Shapes, place: Frame) -> Body {
    let outer = rounded(v(0.0, 0.0), v(40.0, 25.0), 6.0);
    let holes = [circle(v(12.0, 12.0), 4.0), rectangle(v(20.0, 5.0), v(33.0, 15.0))].map(|hole| reversed(&hole));
    push(shapes, place, &[vec![outer], holes.to_vec()].concat(), 0.0, 5.0).unwrap()
}

#[test]
fn quarter_turns_are_exact() {
    let axis = Axis { origin: v(10.0, 0.0), direction: Vec3::Z };
    for (k, x, y) in [(1, 10.0, -7.0), (2, 17.0, 0.0), (3, 10.0, 7.0), (4, 3.0, 0.0), (-1, 10.0, 7.0), (6, 17.0, 0.0)] {
        let matrix = turn(&axis, k as f64 * FRAC_PI_2).unwrap();
        assert_eq!(matrix.point(v(3.0, 0.0)), v(x, y), "{k} quarters");
    }
    assert_eq!(turn(&axis, 0.0).unwrap(), Matrix::IDENTITY);
    assert_eq!(turn(&axis, TAU).unwrap(), Matrix::IDENTITY);
}

#[test]
fn turns_are_right_handed_around_any_axis() {
    let mut random = Random(1);
    for _ in 0..1000 {
        let frame = random.frame();
        let (angle, out, height) = (random.between(-7.0, 7.0), random.between(0.0, 50.0), random.between(-9.0, 9.0));
        let matrix = turn(&Axis { origin: frame.origin, direction: frame.z }, angle).unwrap();
        let place = |angle: f64| frame.point(Vec3::new(out * angle.cos(), out * angle.sin(), height));
        apart(matrix.point(place(0.4)), place(0.4 + angle), 1e-12);
        assert_eq!(matrix.even_scale(), Some(1.0));
    }
    let long = Axis { origin: Vec3::ZERO, direction: Vec3::Z * 2.0 };
    assert!(turn(&long, 1.0).is_err() && turn(&Axis { direction: Vec3::Z, ..long }, f64::NAN).is_err());
}

#[test]
fn mirrors_and_scales() {
    let mut random = Random(2);
    for _ in 0..200 {
        let frame = random.frame();
        let matrix = mirror(&frame).unwrap();
        let p = Vec3::new(random.between(-9.0, 9.0), random.between(-9.0, 9.0), random.between(-9.0, 9.0));
        apart(matrix.point(frame.point(p)), frame.point(Vec3::new(p.x, p.y, -p.z)), 1e-12);
        assert_eq!(matrix.even_scale(), Some(-1.0));
        let factor = random.between(0.1, 9.0);
        let matrix = scale(frame.origin, factor).unwrap();
        apart(matrix.point(frame.point(p)), frame.point(p * factor), 1e-11);
    }
    assert_eq!(mirror(&Frame::WORLD).unwrap().point(Vec3::new(1.0, 2.0, 3.0)), Vec3::new(1.0, 2.0, -3.0));
    for factor in [0.0, -1.0, f64::INFINITY, f64::NAN] {
        assert!(scale(Vec3::ZERO, factor).is_err());
    }
}

/// Every matrix that keeps shapes: the body is the same one in another place.
#[test]
fn a_moved_body_keeps_its_shape() {
    let mut random = Random(3);
    for round in 0..40 {
        let mut shapes = Shapes::default();
        let body = plate(&mut shapes, random.frame());
        let (before, borders) = (sound(&shapes, &body), shapes.borders.len());
        assert_eq!(borders, 8);
        let frame = random.frame();
        let factor = if round % 2 == 0 { 1.0 } else { random.between(0.05, 1.2) };
        let mut matrix = turn(&Axis { origin: frame.origin, direction: frame.x }, random.between(-3.0, 3.0)).unwrap();
        matrix = matrix.then(&Matrix { origin: frame.y * 30.0, ..Matrix::IDENTITY });
        matrix = matrix.then(&scale(frame.origin, factor).unwrap());
        if round % 4 > 1 {
            matrix = matrix.then(&mirror(&frame).unwrap());
        }
        let other = moved(&mut shapes, &body, &matrix).unwrap();
        let after = sound(&shapes, &other);
        near(after.volume, before.volume * factor.powi(3), 1e-10 * before.volume);
        near(after.area, before.area * factor * factor, 1e-10 * before.area);
        apart(after.centre, matrix.point(before.centre), 1e-9);
        assert_eq!(shapes.borders.len(), 2 * borders, "the borders of its fillets go along");
        let faces = |body: &Body| body::topology(&shapes, body).unwrap().faces.len();
        assert_eq!((faces(&body), faces(&other)), (15, 15));
        // Doing it twice adds nothing to the tables.
        let (surfaces, borders) = (shapes.surfaces.len(), shapes.borders.len());
        assert_eq!(moved(&mut shapes, &body, &matrix).unwrap(), other);
        assert_eq!((shapes.surfaces.len(), shapes.borders.len()), (surfaces, borders));
    }
}

#[test]
fn what_cannot_be_moved_is_refused() {
    let mut shapes = Shapes::default();
    let body = plate(&mut shapes, Frame::WORLD);
    assert_eq!(moved(&mut shapes, &body, &Matrix::IDENTITY).unwrap(), body);
    let known = shapes.surfaces.len();
    let uneven = Matrix { x: Vec3::X * 2.0, ..Matrix::IDENTITY };
    let sheared = Matrix { x: Vec3::new(1.0, 0.1, 0.0), ..Matrix::IDENTITY };
    let nowhere = Matrix { origin: v(f64::NAN, 0.0), ..Matrix::IDENTITY };
    for matrix in [uneven, sheared, nowhere] {
        assert!(moved(&mut shapes, &body, &matrix).is_err(), "{matrix:?}");
    }
    assert_eq!(shapes.surfaces.len(), known);
    // Round faces get finer facets, refused until these could be made. Flat ones need none
    let large = scale(Vec3::ZERO, 1000.0).unwrap();
    let old = sound(&shapes, &body).volume;
    let grown = moved(&mut shapes, &body, &large).unwrap();
    near(sound(&shapes, &grown).volume, 1e9 * old, 1e3 * old);
    let flat = push(&mut shapes, Frame::WORLD, &[rectangle(v(0.0, 0.0), v(1.0, 2.0))], 0.0, 3.0).unwrap();
    let flat = moved(&mut shapes, &flat, &large).unwrap();
    near(sound(&shapes, &flat).volume, 6e9, 1e-3);
}

#[test]
fn rows_go_where_they_should() {
    let row = Row { direction: Vec3::X * 7.0, count: 3, spacing: 10.0, symmetric: false };
    let places = |first: &Row, second: Option<&Row>| -> Vec<Vec3> {
        let all = rows(first, second).unwrap();
        assert_eq!(all[0], Matrix::IDENTITY);
        assert!(all.iter().all(|matrix| Matrix { origin: Vec3::ZERO, ..*matrix } == Matrix::IDENTITY));
        all.iter().map(|matrix| matrix.origin).collect()
    };
    assert_eq!(places(&row, None), [v(0.0, 0.0), v(10.0, 0.0), v(20.0, 0.0)]);
    assert_eq!(places(&Row { symmetric: true, ..row }, None), [v(0.0, 0.0), v(-10.0, 0.0), v(10.0, 0.0)]);
    let even = [v(0.0, 0.0), v(-10.0, 0.0), v(10.0, 0.0), v(20.0, 0.0)];
    assert_eq!(places(&Row { count: 4, symmetric: true, ..row }, None), even);
    let up = Row { direction: Vec3::Y, count: 2, spacing: -4.0, symmetric: false };
    let both = [v(0.0, 0.0), v(0.0, -4.0), v(10.0, 0.0), v(10.0, -4.0), v(20.0, 0.0), v(20.0, -4.0)];
    assert_eq!(places(&row, Some(&up)), both);
    assert_eq!(places(&Row { count: 1, spacing: 0.0, ..row }, None), [Vec3::ZERO]);
    let wrong = [
        Row { count: 0, ..row },
        Row { spacing: 0.0, ..row },
        Row { direction: Vec3::ZERO, ..row },
        Row { spacing: f64::NAN, ..row },
    ];
    for row in wrong {
        assert!(rows(&row, None).is_err(), "{row:?}");
    }
}

#[test]
fn copies_around_an_axis() {
    let axis = Axis { origin: v(5.0, 5.0), direction: Vec3::Z };
    let angles = |count: u32, total: f64, symmetric: bool| -> Vec<f64> {
        let all = around(&axis, count, total, symmetric).unwrap();
        assert_eq!(all[0], Matrix::IDENTITY);
        assert!(all.iter().all(|matrix| (matrix.point(axis.origin) - axis.origin).length() < 1e-14));
        all.iter().map(|matrix| matrix.x.y.atan2(matrix.x.x).to_degrees().round()).collect()
    };
    assert_eq!(angles(4, TAU, false), [0.0, 90.0, 180.0, -90.0]);
    assert_eq!(angles(4, TAU, true), [0.0, 90.0, 180.0, -90.0]);
    assert_eq!(angles(3, -TAU, false), [0.0, -120.0, 120.0]);
    assert_eq!(angles(4, FRAC_PI_2, false), [0.0, 30.0, 60.0, 90.0]);
    assert_eq!(angles(3, FRAC_PI_2, true), [0.0, -45.0, 45.0]);
    assert_eq!(angles(4, FRAC_PI_2, true), [0.0, -30.0, 30.0, 60.0]);
    assert_eq!(angles(1, FRAC_PI_2, false), [0.0]);
    for (count, total, symmetric) in [(0, TAU, false), (3, 0.0, false), (3, 7.0, false)] {
        assert!(around(&axis, count, total, symmetric).is_err());
    }
}

/// The holes of a flange, cut with copies of one pin; and a body that is joined to its mirror image.
#[test]
fn copies_cut_and_join() {
    let mut shapes = Shapes::default();
    let disc = push(&mut shapes, Frame::WORLD, &[circle(v(0.0, 0.0), 30.0)], 0.0, 4.0).unwrap();
    let pin = push(&mut shapes, Frame::WORLD, &[circle(v(20.0, 0.0), 3.0)], -1.0, 5.0).unwrap();
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    let places = around(&axis, 7, TAU, false).unwrap();
    let pins: Vec<Body> = places.iter().map(|matrix| moved(&mut shapes, &pin, matrix).unwrap()).collect();
    let flange = body::cut(&shapes, &disc, &pins.iter().collect::<Vec<_>>()).unwrap();
    let exact = 4.0 * PI * (900.0 - 7.0 * 9.0);
    near(body::measure(&shapes, &flange).unwrap().volume, exact, 1e-6 * exact);
    assert_eq!(body::topology(&shapes, &flange).unwrap().faces.len(), 10);

    let half = plate(&mut shapes, Frame::WORLD);
    let plane = Frame { origin: v(6.0, 0.0), x: Vec3::Y, y: Vec3::Z, z: Vec3::X };
    let image = moved(&mut shapes, &half, &mirror(&plane).unwrap()).unwrap();
    let whole = body::join(&shapes, &[&half, &image]).unwrap();
    let (one, both) = (sound(&shapes, &half).volume, body::measure(&shapes, &whole).unwrap());
    // They overlap in 12 mm, from one corner to the other.
    let common = body::measure(&shapes, &body::intersect(&shapes, &half, &image).unwrap()).unwrap().volume;
    near(both.volume, 2.0 * one - common, 1e-6 * one);
    near(both.centre.x, 6.0, 1e-6);
}
