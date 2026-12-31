// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Stretched and resized bodies: refusals, what keeps its kind, and what a stretched body can go on to do.

use body::{Body, Shapes, cut, measure, topology};
use feature::deform::transformed;
use feature::{End, cone, cuboid, resized, sphere, thicken};
use geom::{Frame, Surface};
use num::{Fault, Matrix, Result, Vec3};
use std::f64::consts::PI;

fn diagonal(x: f64, y: f64, z: f64) -> Matrix {
    Matrix { x: Vec3::X * x, y: Vec3::Y * y, z: Vec3::Z * z, origin: Vec3::ZERO }
}

fn put(shapes: &mut Shapes, body: &Body, matrix: &Matrix) -> Result<Body> {
    transformed(shapes, body, matrix)
}

fn pin(shapes: &mut Shapes) -> Body {
    let end = |z| End { centre: Vec3::Z * z, radius: 5.0 };
    cone(shapes, end(0.0), end(12.0)).unwrap()
}

#[test]
fn what_flattens_or_is_no_number_is_refused() {
    let mut shapes = Shapes::default();
    let body = pin(&mut shapes);
    let shear_flat = Matrix { x: Vec3::X, y: Vec3::X, z: Vec3::Z, origin: Vec3::ZERO };
    for matrix in [diagonal(1.0, 1.0, 0.0), diagonal(1e-5, 1.0, 1.0), shear_flat, diagonal(f64::NAN, 1.0, 1.0)] {
        let error = put(&mut shapes, &body, &matrix).unwrap_err();
        assert!(matches!(error.fault, Fault::Refused | Fault::Argument), "{error}");
    }
    let parts = topology(&shapes, &body).unwrap();
    for size in [[-1.0, 0.0, 0.0], [f64::INFINITY, 0.0, 0.0], [1e-9, 0.0, 0.0]] {
        let error = resized(&mut shapes, &body, &parts, size, [false; 3]).unwrap_err();
        assert_eq!(error.fault, Fault::Refused, "{error}");
    }
    let same = resized(&mut shapes, &body, &parts, [0.0; 3], [true; 3]).unwrap();
    assert_eq!(same, body);
}

#[test]
fn walls_keep_their_kind_where_they_can() {
    let mut shapes = Shapes::default();
    let body = pin(&mut shapes);
    let kinds = |shapes: &Shapes, body: &Body| {
        let parts = topology(shapes, body).unwrap();
        parts.faces.iter().filter(|f| matches!(shapes.surfaces[f.surface as usize], Surface::Cylinder { .. })).count()
    };
    let long = put(&mut shapes, &body, &diagonal(1.0, 1.0, 3.0)).unwrap();
    assert_eq!(kinds(&shapes, &long), 1);
    let thick = put(&mut shapes, &body, &diagonal(2.0, 2.0, -1.0)).unwrap();
    assert_eq!(kinds(&shapes, &thick), 1);
    let oval = put(&mut shapes, &body, &diagonal(2.0, 1.0, 1.0)).unwrap();
    assert_eq!(kinds(&shapes, &oval), 0);
    let volume = measure(&shapes, &oval).unwrap().volume;
    assert!((volume - 2.0 * PI * 25.0 * 12.0).abs() < 1e-6 * volume);
}

/// The volume grows with the determinant, also twice over, with a hollow, and far from the origin.
#[test]
fn volumes_grow_with_the_determinant() {
    let mut shapes = Shapes::default();
    let far = Frame { origin: Vec3::new(5000.0, -3000.0, 100.0), ..Frame::WORLD };
    let outer = cuboid(&mut shapes, &far, Vec3::new(20.0, 20.0, 20.0)).unwrap();
    let inner = sphere(&mut shapes, far.origin, 6.0).unwrap();
    let hollow = cut(&shapes, &outer, &[&inner]).unwrap();
    let whole = measure(&shapes, &hollow).unwrap().volume;
    let shear = Matrix { x: Vec3::X * -1.5, y: Vec3::new(0.3, 1.0, 0.0), z: Vec3::Z * 0.5, origin: Vec3::Y };
    let once = put(&mut shapes, &hollow, &shear).unwrap();
    let twice = put(&mut shapes, &once, &shear).unwrap();
    for (body, factor) in [(&once, 0.75), (&twice, 0.5625)] {
        let volume = measure(&shapes, body).unwrap().volume;
        assert!((volume - factor * whole).abs() < 1e-6 * whole, "{volume} {factor} {whole}");
    }
    // A stretched body goes on into the other operations
    let centre = once_centre(&shapes, &once);
    let drill = sphere(&mut shapes, centre, 3.0).unwrap();
    let cut_again = cut(&shapes, &once, &[&drill]).unwrap();
    assert!(measure(&shapes, &cut_again).unwrap().volume > 0.0);
}

fn once_centre(shapes: &Shapes, body: &Body) -> Vec3 {
    let size = measure(shapes, body).unwrap();
    (size.low + size.high) / 2.0
}

/// A surface body stays one.
#[test]
fn a_sheet_stays_a_sheet() {
    let mut shapes = Shapes::default();
    let square = |x: f64, y: f64| Vec3::new(x, y, 0.0);
    let sheet = feature::sew(
        &mut shapes,
        &[vec![vec![square(0.0, 0.0), square(4.0, 0.0), square(4.0, 3.0), square(0.0, 3.0)]]],
    )
    .unwrap();
    assert!(!sheet.solid);
    let wide = put(&mut shapes, &sheet, &diagonal(3.0, 2.0, 1.0)).unwrap();
    assert!(!wide.solid);
    assert!((measure(&shapes, &wide).unwrap().area - 72.0).abs() < 1e-9);
    let plate = thicken(&mut shapes, &wide, 1.0, false).unwrap();
    assert!((measure(&shapes, &plate).unwrap().volume - 72.0).abs() < 1e-9);
}

/// The size that was asked for is that of the exact faces, which reach a little farther than their triangles.
#[test]
fn a_leaning_rod_gets_its_exact_size() {
    let mut shapes = Shapes::default();
    let (axis, r) = (Vec3::new(3.0, 4.0, 12.0) / 13.0, 2.0);
    let rod = cone(&mut shapes, End { centre: Vec3::ZERO, radius: r }, End { centre: axis * 26.0, radius: r }).unwrap();
    let parts = topology(&shapes, &rod).unwrap();
    let thick = resized(&mut shapes, &rod, &parts, [0.0, 0.0, 50.0], [false; 3]).unwrap();
    // A disc across the axis reaches r * sin(angle) up and down
    let factor = 50.0 / (24.0 + 2.0 * r * (1.0 - axis.z * axis.z).sqrt());
    let volume = measure(&shapes, &thick).unwrap().volume;
    let expected = PI * r * r * 26.0 * factor;
    assert!((volume - expected).abs() < 1e-7 * expected, "{volume} {expected}");
}
