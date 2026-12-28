// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Where things lie in a picture, and which of them is seen. The expected places are worked out by hand.

mod common;

use body::{Body, Mesh, Shapes};
use common::{PLAIN, dot, from_the_front, item, look, pictured};
use geom::Frame;
use num::{Matrix, Vec3};
use picture::{Camera, Item, Lens, Picture, Scene, draw};

const BLANK: [u8; 3] = [255; 3];

/// A box with these two opposite corners.
fn block(shapes: &mut Shapes, low: [f64; 3], high: [f64; 3]) -> Body {
    let [low, high] = [low, high].map(|[x, y, z]| Vec3::new(x, y, z));
    feature::cuboid(shapes, &Frame { origin: (low + high) / 2.0, ..Frame::WORLD }, high - low).unwrap()
}

/// The first and the last column of a row, and the first and the last row of a column, that are not blank.
fn reach(picture: &Picture, column: usize, row: usize) -> [Option<usize>; 4] {
    let columns = || (0..picture.width).filter(|&column| dot(picture, column, row) != BLANK);
    let rows = || (0..picture.height).filter(|&row| dot(picture, column, row) != BLANK);
    [columns().min(), columns().max(), rows().min(), rows().max()]
}

/// 10 dots for a millimetre: the box covers the columns from 80 to 130 and the rows from 30 to 60.
#[test]
fn a_flat_lens_keeps_sizes() {
    let mut shapes = Shapes::default();
    let body = block(&mut shapes, [-2.0, 0.0, -1.0], [3.0, 40.0, 2.0]);
    let camera = from_the_front(Lens::Flat { height: 10.0 });
    let picture = pictured(&shapes, &[(&body, "#000000")], &camera, 200, 100);
    assert_eq!(reach(&picture, 100, 45), [Some(80), Some(129), Some(30), Some(59)]);
    assert_eq!(picture.dots.iter().filter(|&&dot| dot == [0, 0, 0, 255]).count(), 50 * 30);
}

/// The right side of a black box covers a quarter of its column, so three quarters of the white behind it are left:
/// 191.25 of 255.
#[test]
fn an_edge_mixes_what_it_divides() {
    let mut shapes = Shapes::default();
    let body = block(&mut shapes, [-2.0, 0.0, -1.0], [3.025, 40.0, 2.0]);
    let camera = from_the_front(Lens::Flat { height: 10.0 });
    let picture = pictured(&shapes, &[(&body, "#000000")], &camera, 200, 100);
    assert_eq!([129, 130, 131].map(|column| dot(&picture, column, 45)[0]), [0, 191, 255]);
}

/// The front lies 50 mm before the eye. The picture shows 2 x 50 x tan(45°) = 100 mm there in 100 rows, so 20 mm are 20
/// dots. The back, twice as far away, hides behind it.
#[test]
fn a_lens_with_perspective_shrinks_what_is_far() {
    let mut shapes = Shapes::default();
    let near = block(&mut shapes, [-10.0, -50.0, -10.0], [10.0, 0.0, 10.0]);
    let far = block(&mut shapes, [20.0, 0.0, -10.0], [40.0, 10.0, 10.0]);
    let camera = from_the_front(Lens::Perspective { angle: std::f64::consts::FRAC_PI_2 });
    let picture = pictured(&shapes, &[(&near, "#000000")], &camera, 200, 100);
    assert_eq!(reach(&picture, 100, 50), [Some(90), Some(109), Some(40), Some(59)]);
    // Its front 100 mm away reaches from column 110 to 120, its left side to 100 + 20 / 110 x 50 = 109.1
    let picture = pictured(&shapes, &[(&far, "#000000")], &camera, 200, 100);
    assert_eq!(reach(&picture, 115, 50), [Some(109), Some(119), Some(45), Some(54)]);
}

/// A floor from far behind the eye to 1000 mm before it, 10 mm below: its end lies 50 dots x 10 / 1000 below the middle.
#[test]
fn what_lies_behind_the_eye_is_cut_away() {
    let mut shapes = Shapes::default();
    let floor = block(&mut shapes, [-5000.0, -2000.0, -20.0], [5000.0, 900.0, -10.0]);
    let camera = from_the_front(Lens::Perspective { angle: std::f64::consts::FRAC_PI_2 });
    let picture = pictured(&shapes, &[(&floor, "#000000")], &camera, 200, 100);
    assert_eq!(reach(&picture, 100, 80), [Some(0), Some(199), Some(50), Some(99)]);
    // Half of the row is covered
    assert_eq!([49, 50, 51].map(|row| dot(&picture, 3, row)[0]), [255, 128, 0]);
}

#[test]
fn the_nearer_body_is_seen() {
    let mut shapes = Shapes::default();
    let near = block(&mut shapes, [0.0, -5.0, -4.0], [4.0, 0.0, 4.0]);
    let far = block(&mut shapes, [-4.0, 10.0, -4.0], [4.0, 20.0, 4.0]);
    let camera = from_the_front(Lens::Flat { height: 10.0 });
    for things in [[(&near, "#ff0000"), (&far, "#0000ff")], [(&far, "#0000ff"), (&near, "#ff0000")]] {
        let picture = pictured(&shapes, &things, &camera, 100, 100);
        let ([red, _, none], [nothing, _, blue]) = (dot(&picture, 70, 50), dot(&picture, 30, 50));
        assert!(red > 100 && none == 0 && nothing == 0 && blue > 100);
    }
}

/// Moved by 1 mm, twice as large, and mirrored from left to right: from -2 x 3 + 1 to 2 x 2 + 1.
#[test]
fn bodies_stand_at_their_places() {
    let mut shapes = Shapes::default();
    let body = block(&mut shapes, [-2.0, 0.0, -1.0], [3.0, 1.0, 2.0]);
    let place = Matrix {
        x: Vec3::new(-2.0, 0.0, 0.0),
        y: Vec3::new(0.0, 2.0, 0.0),
        z: Vec3::new(0.0, 0.0, 2.0),
        origin: Vec3::new(1.0, 0.0, 0.0),
    };
    let camera = from_the_front(Lens::Flat { height: 20.0 });
    let seen = |place| {
        let scene =
            Scene { shapes: &shapes, looks: vec![look("#808080")], items: vec![Item { place, ..item(&body, 0) }] };
        draw(&scene, &camera, 200, 100, &PLAIN)
    };
    let picture = seen(place).unwrap();
    assert_eq!(reach(&picture, 100, 45), [Some(75), Some(124), Some(30), Some(59)]);
    // The front of the box still faces the eye: it is as light as that of a box that nobody has mirrored
    assert_eq!(dot(&picture, 100, 45), dot(&seen(Matrix::IDENTITY).unwrap(), 100, 45));
    let distorted = seen(Matrix { x: Vec3::X, ..place }).unwrap_err().to_string();
    assert!(distorted.contains("a body that stands distorted in the scene cannot be drawn"), "{distorted}");
}

/// A single triangle that belongs to no solid is seen from both sides, and equally light.
#[test]
fn a_surface_body_has_two_sides() {
    let mut shapes = Shapes::default();
    block(&mut shapes, [0.0; 3], [1.0; 3]);
    let points = vec![Vec3::new(-4.0, 0.0, -4.0), Vec3::new(4.0, 0.0, -4.0), Vec3::new(0.0, 0.0, 4.0)];
    let seen = |triangle, solid| {
        let mesh = Mesh { points: points.clone(), triangles: vec![triangle], surfaces: vec![0] };
        let camera = from_the_front(Lens::Flat { height: 10.0 });
        dot(&pictured(&shapes, &[(&Body { mesh, solid }, "#808080")], &camera, 100, 100), 50, 60)
    };
    assert_eq!(seen([0, 1, 2], false), seen([0, 2, 1], false));
    assert_eq!(seen([0, 1, 2], true), seen([0, 1, 2], false));
    assert_eq!(seen([0, 2, 1], true), BLANK);
}

#[test]
fn refuses_a_camera_that_sees_nothing() {
    let shapes = Shapes::default();
    let scene = Scene { shapes: &shapes, looks: Vec::new(), items: Vec::new() };
    let good = from_the_front(Lens::Flat { height: 10.0 });
    let blank = draw(&scene, &good, 3, 2, &PLAIN).unwrap();
    assert_eq!(blank, Picture { width: 3, height: 2, dots: vec![[255; 4]; 6] });
    let refusal = |camera: Camera, width| draw(&scene, &camera, width, 2, &PLAIN).unwrap_err().to_string();
    for (camera, width, why) in [
        (good, 0, "a picture of 0 x 2 dots cannot be drawn"),
        (good, 16385, "a picture of 16385 x 2 dots cannot be drawn"),
        (Camera { target: good.eye, ..good }, 3, "a camera whose eye lies in its target"),
        (Camera { up: Vec3::Y, ..good }, 3, "a camera that looks along its up"),
        (Camera { up: Vec3::new(f64::NAN, 0.0, 0.0), ..good }, 3, "a camera that stands nowhere"),
        (Camera { lens: Lens::Flat { height: 0.0 }, ..good }, 3, "a camera that sees nothing from top to bottom"),
        (Camera { lens: Lens::Perspective { angle: 3.2 }, ..good }, 3, "a camera that sees half a turn or more"),
    ] {
        let said = refusal(camera, width);
        assert!(said.contains(why), "{said}");
    }
}
