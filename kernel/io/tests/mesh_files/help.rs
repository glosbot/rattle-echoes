// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What all the tests here need.

use body::{Body, Shapes};
use geom::Frame;
use io::exact::Color;
use io::{Error, Item, Look, Model, Part, Scene, Triangles};
use num::{Matrix, Vec3};

/// The corner at the origin of a cube with edges of 1 mm: volume 1/6, area 1.5 + √3/2.
pub fn corner() -> Triangles {
    Triangles {
        name: "corner".into(),
        points: vec![Vec3::ZERO, Vec3::X, Vec3::Y, Vec3::Z],
        triangles: vec![[0, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3]],
        ..Triangles::default()
    }
}

pub fn look(name: &str, rgb: [f64; 3], opacity: f64) -> Look {
    Look { color: Color { name: name.into(), rgb, opacity }, metalness: 0.25, roughness: 0.5 }
}

/// Is this the corner, whatever numbers its points have? `at` is where it stands.
pub fn is_corner(part: &Triangles, at: &Matrix) {
    let near = |a: f64, b: f64| assert!((a - b).abs() < 1e-6, "{a} instead of {b}");
    let size = at.determinant().abs();
    near(part.volume(), size / 6.0);
    assert_eq!((part.points.len(), part.triangles.len()), (4, 4));
    for wanted in [Vec3::ZERO, Vec3::X, Vec3::Y, Vec3::Z].map(|p| at.point(p)) {
        assert!(part.points.iter().any(|p| (*p - wanted).length() < 1e-6), "{wanted:?} is not in {:?}", part.points);
    }
    assert!(part.body().solid);
}

pub fn says<T: std::fmt::Debug>(result: Result<T, Error>, what: &str) {
    let error = result.unwrap_err().to_string();
    assert!(error.contains(what), "{error:?} does not say {what:?}");
}

/// A block of 30 x 20 x 10 mm with a round hole of 8 mm right through it, and its volume.
pub fn drilled(shapes: &mut Shapes) -> (Body, f64) {
    let block = feature::cuboid(shapes, &Frame::WORLD, Vec3::new(30.0, 20.0, 10.0)).unwrap();
    let end = |z| feature::End { centre: Vec3::Z * z, radius: 4.0 };
    let drill = feature::cone(shapes, end(-20.0), end(20.0)).unwrap();
    let body = body::cut(shapes, &block, &[&drill]).unwrap();
    (body, 6000.0 - 160.0 * std::f64::consts::PI)
}

/// One body, as it is, and at a second place when there is one.
pub fn scene<'a>(shapes: &'a Shapes, body: &'a Body, second: Option<Matrix>) -> Scene<'a> {
    let mut items = vec![Item { name: "first", part: 0, place: None }];
    items.extend(second.map(|place| Item { name: "second", part: 0, place: Some(place) }));
    Scene {
        name: "a plate",
        program: "test 1",
        shapes,
        looks: vec![look("red <matte>", [1.0, 0.0, 0.0], 1.0), look("glass", [0.0, 0.2, 1.0], 0.4)],
        parts: vec![Part { name: "plate", body, look: Some(0), faces: vec![(0, 1)] }],
        items,
    }
}

/// The same triangles at the same places, whatever numbers the points have.
pub fn same(a: &Model, b: &Model, within: f64) {
    let (a, b) = (a.joined().unwrap(), b.joined().unwrap());
    assert_eq!(a.triangles.len(), b.triangles.len());
    for (one, other) in a.corners().zip(b.corners()) {
        for (p, q) in one.iter().zip(&other) {
            assert!((*p - *q).length() <= within, "{p:?} and {q:?}");
        }
    }
}

/// A quarter turn around z, and a step.
pub fn turned() -> Matrix {
    Matrix { x: Vec3::Y, y: -Vec3::X, z: Vec3::Z, origin: Vec3::new(40.0, 2.5, -1.25) }
}

/// A mirror of x, and a step.
pub fn mirrored() -> Matrix {
    Matrix { x: -Vec3::X, origin: Vec3::X * 50.0, ..Matrix::IDENTITY }
}
