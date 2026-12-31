// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A smooth loft through ellipses has the same size when it comes back from a file.

use body::{Shapes, measure, topology};
use feature::{Loft, Section};
use geom::{Curve, Frame, Segment, Surface};
use io::step::{self, Header};
use io::{Item, Part, Scene};
use num::Vec3;
use std::f64::consts::TAU;

/// The area of a whole spline surface, by five places in each direction in many even steps.
fn whole_area(surface: &Surface) -> f64 {
    let Surface::Spline(spline) = surface else { return 0.0 };
    const GAUSS: [(f64, f64); 5] = [
        (0.046_910_077_030_668, 0.118_463_442_528_094_5),
        (0.230_765_344_947_158_5, 0.239_314_335_249_683_2),
        (0.5, 0.284_444_444_444_444_4),
        (0.769_234_655_052_841_5, 0.239_314_335_249_683_2),
        (0.953_089_922_969_332, 0.118_463_442_528_094_5),
    ];
    let steps = |knots: &[f64]| {
        let mut knots = knots.to_vec();
        knots.dedup();
        let parts = 1 + 200 / knots.len();
        let even = |pair: &[f64]| {
            let (from, by) = (pair[0], (pair[1] - pair[0]) / parts as f64);
            (0..parts).map(move |i| (from + by * i as f64, by)).collect::<Vec<_>>()
        };
        knots.windows(2).flat_map(even).collect::<Vec<_>>()
    };
    let (along_u, along_v) = (steps(&spline.knots_u), steps(&spline.knots_v));
    let mut sum = 0.0;
    for &(u, du) in &along_u {
        for &(v, dv) in &along_v {
            for (a, one) in GAUSS {
                for (b, two) in GAUSS {
                    let d = spline.derivatives(u + du * a, v + dv * b);
                    sum += d.u.cross(d.v).length() * du * dv * one * two;
                }
            }
        }
    }
    sum
}

/// The area was 4e-6 off after reading: half axes 17/12, 14/10 and 12/9 mm, each turned by 30 degrees more.
#[test]
fn a_loft_through_ellipses_keeps_its_area() {
    for height in [18.0, 30.0] {
        let border = |major: f64, minor: f64, turn: f64| {
            let (sin, cos) = turn.sin_cos();
            let frame =
                Frame { origin: Vec3::ZERO, x: Vec3::new(cos, sin, 0.0), y: Vec3::new(-sin, cos, 0.0), z: Vec3::Z };
            vec![(0, Segment { curve: Curve::Ellipse { frame, major, minor }, start: 0.0, end: TAU })]
        };
        let borders = [[border(17.0, 12.0, 0.0)], [border(14.0, 10.0, TAU / 12.0)], [border(12.0, 9.0, TAU / 6.0)]];
        let place = |i: usize| Frame { origin: Vec3::Z * (height * i as f64), ..Frame::WORLD };
        let sections: Vec<Section> =
            borders.iter().enumerate().map(|(i, borders)| Section { place: place(i), borders }).collect();
        let step = Loft { sections: &sections, rails: &[], centre_line: None, closed: false, solid: true };
        let mut shapes = Shapes::default();
        let body = feature::loft(&mut shapes, &step).expect("a loft");
        let was = measure(&shapes, &body).expect("sizes");
        let faces = topology(&shapes, &body).expect("faces").faces;
        let walls: f64 = faces.iter().map(|face| whole_area(&shapes.surfaces[face.surface as usize])).sum();
        let right = walls + TAU / 2.0 * (17.0 * 12.0 + 12.0 * 9.0);

        let part = Part { name: "loft", body: &body, look: None, faces: Vec::new() };
        let items = vec![Item { name: "loft", part: 0, place: None }];
        let scene =
            Scene { name: "loft", program: "test", shapes: &shapes, looks: Vec::new(), parts: vec![part], items };
        let model = step::model(&scene).expect("a model").model;
        let header = Header { name: "loft".into(), system: "test".into(), ..Header::default() };
        let back = step::read(&step::write(&model, &header).expect("a file")).expect("a model");
        let mut again = Shapes::default();
        let read = body::faces::body(&mut again, &back.model.products[0].bodies[0]).expect("a body");
        let is = measure(&again, &read).expect("sizes");
        println!(
            "{height}: area {} read {} right {right}, volume {} read {}",
            was.area, is.area, was.volume, is.volume
        );
        assert!((was.area - right).abs() < 1e-7 * right, "{} instead of {right}", was.area);
        assert!((is.area - right).abs() < 1e-7 * right, "read: {} instead of {right}", is.area);
        assert!((is.volume - was.volume).abs() < 1e-7 * was.volume, "read: {} for {}", is.volume, was.volume);
    }
}
