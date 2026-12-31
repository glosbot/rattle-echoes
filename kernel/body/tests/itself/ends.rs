// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Sharp edges inside one face, and walls that only lean on each other.

use super::{shapes::heap, sound};
use body::{Body, Shapes, crosses_itself};
use feature::{Extrude, extrude, moved};
use geom::{Curve, Frame, Segment, Spline};
use num::{Matrix, Vec3};
use sketch::Border;
use std::f64::consts::{FRAC_PI_2, PI};

fn raised(shapes: &mut Shapes, borders: &[Border], height: f64) -> Body {
    let step = Extrude { place: Frame::WORLD, borders, start: 0.0, end: height, taper: [0.0; 2], solid: true };
    extrude(shapes, &step).unwrap()
}

/// A drop under one closed spline: its wall is one face that ends sharp where the curve begins and ends.
fn drop_of(shapes: &mut Shapes, high: f64) -> Body {
    let place = |k: i32| {
        let angle = PI * f64::from(k) / 20.0;
        // Straight ends, so that the two sides meet with an opening of about 4 * high / 100
        let (x, y) = (50.0 * (1.0 + angle.cos()), high * angle.sin() * ((1.0 - angle.cos()) / 2.0).sqrt());
        Vec3::new(x, y, 0.0)
    };
    let points: Vec<Vec3> = (0..=40).map(place).collect();
    let curve = Spline::through(&points, None, None).unwrap();
    let (start, end) = curve.domain();
    raised(shapes, &[vec![(0, Segment { curve: Curve::Spline(curve.into()), start, end })]], 4.0)
}

#[test]
fn a_sharp_edge_inside_a_face_is_no_fold() {
    for high in [2.0, 6.0, 12.0, 30.0] {
        let mut shapes = Shapes::default();
        let body = drop_of(&mut shapes, high);
        sound(&shapes, &body, &format!("a drop {high} mm high"));
    }
}

/// A tile 10 mm thick and 66 mm high with round upright edges.
fn tile(shapes: &mut Shapes) -> Body {
    let line = |a: [f64; 2], b: [f64; 2]| {
        let (from, to) = (Vec3::new(a[0], a[1], 0.0), Vec3::new(b[0], b[1], 0.0));
        let direction = (to - from).unit().unwrap();
        Segment { curve: Curve::Line { origin: from, direction }, start: 0.0, end: (to - from).length() }
    };
    let arc = |x: f64, y: f64, quarter: f64| {
        let frame = Frame { origin: Vec3::new(x, y, 0.0), ..Frame::WORLD };
        let start = quarter * FRAC_PI_2;
        Segment { curve: Curve::Circle { frame, radius: 2.0 }, start, end: start + FRAC_PI_2 }
    };
    let border = [
        line([2.0, -17.0], [8.0, -17.0]),
        arc(8.0, -15.0, 3.0),
        line([10.0, -15.0], [10.0, 15.0]),
        arc(8.0, 15.0, 0.0),
        line([8.0, 17.0], [2.0, 17.0]),
        arc(2.0, 15.0, 1.0),
        line([0.0, 15.0], [0.0, -15.0]),
        arc(2.0, -15.0, 2.0),
    ];
    raised(shapes, &[(0..).zip(border).collect()], 66.0)
}

/// Turned about its lower front edge at x = 10, a tile touches one that stands `space` farther with its upper edge when
/// the sine of the angle is (space - 10) / 66. The ends of its round edges come very near there.
#[test]
fn a_tile_that_leans_on_another_one() {
    for space in [11.0, 14.0, 20.0, 35.0, 50.0] {
        let mut shapes = Shapes::default();
        let standing = tile(&mut shapes);
        let leaning = |shapes: &mut Shapes, deeper: f64| {
            let sine: f64 = (space - 10.0 + deeper) / 66.0;
            let cosine = (1.0 - sine * sine).sqrt();
            let (x, z) = (Vec3::new(cosine, 0.0, -sine), Vec3::new(sine, 0.0, cosine));
            let origin = Vec3::X * (10.0 - space) - x * 10.0;
            let turned = moved(shapes, &standing, &Matrix { x, y: Vec3::Y, z, origin }).unwrap();
            // Both turned on the table, so that no wall lies along an axis
            let row = Matrix {
                x: Vec3::new(0.8, -0.6, 0.0),
                y: Vec3::new(0.6, 0.8, 0.0),
                z: Vec3::Z,
                origin: Vec3::new(-7.0, 3.0, 0.0),
            };
            moved(shapes, &heap(&[&standing, &turned]), &row).unwrap()
        };
        let touching = leaning(&mut shapes, 0.0);
        sound(&shapes, &touching, &format!("tiles {space} mm apart"));
        for deeper in [0.01, 0.1] {
            let pressed = leaning(&mut shapes, deeper);
            let found = crosses_itself(&shapes, &pressed).unwrap();
            assert!(!found.is_empty(), "{space} mm apart, {deeper} mm deep");
        }
    }
}
