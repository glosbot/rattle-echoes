// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! An area inside a closed spline, raised, in a STEP file: the edges along it are the spline itself, moved, and no dense
//! row of points beside it. Files of 5 MB and minutes of reading came from such rows.

use body::{Shapes, faces, measure, topology};
use feature::{Extrude, extrude};
use geom::{Curve, Frame, Segment, Spline};
use io::step;
use io::{Item, Part, Scene};
use num::Vec3;
use std::sync::Arc;

/// A closed spline through 14 places on a bent oval of about 200 by 120 mm.
fn outline(size: f64, closed: &[Option<Vec3>]) -> Spline {
    let place = |i: usize| {
        let angle = std::f64::consts::TAU * i as f64 / 14.0;
        let bend = 1.0 + 0.12 * (3.0 * angle).sin();
        Vec3::new(100.0 * bend * angle.cos(), 60.0 * bend * angle.sin(), 0.0) * size
    };
    let points: Vec<Vec3> = (0..14).map(place).collect();
    Spline::through_with(&points, true, closed).unwrap()
}

/// The area inside a closed curve in the plane z = 0, from the integral of x dy - y dx along it.
fn inside(spline: &Spline) -> f64 {
    const PARTS: usize = 40_000;
    let (start, end) = spline.domain();
    let curve = Curve::Spline(Arc::new(spline.clone()));
    let step = (end - start) / PARTS as f64;
    let part = |i: usize| {
        let [p, along, _] = curve.derivatives(start + step * (i as f64 + 0.5));
        (p.x * along.y - p.y * along.x) / 2.0 * step
    };
    (0..PARTS).map(part).sum()
}

#[test]
fn edges_of_a_raised_spline_are_the_spline() {
    let free = [None; 14];
    let (large, small) = (outline(1.0, &free), outline(0.8, &free));
    let whole = |spline: &Spline, forward: bool| {
        let spline = if forward { spline.clone() } else { spline.reversed() };
        let (start, end) = spline.domain();
        vec![(0, Segment { curve: Curve::Spline(Arc::new(spline)), start, end })]
    };
    let place = Frame { origin: Vec3::new(20.0, -30.0, 5.0), x: Vec3::Y, y: Vec3::Z, z: Vec3::X };
    let ring = vec![whole(&large, true), whole(&small, false)];
    for (name, borders, height) in [("plate", ring[..1].to_vec(), 2.0), ("ring", ring.clone(), 3.0)] {
        let mut shapes = Shapes::default();
        let step = Extrude { place, borders: &borders, start: 0.0, end: height, taper: [0.0; 2], solid: true };
        let body = extrude(&mut shapes, &step).unwrap();
        let items = vec![Item { name, part: 0, place: None }];
        let parts = vec![Part { name, body: &body, look: None, faces: Vec::new() }];
        let scene = Scene { name, program: "test", shapes: &shapes, looks: Vec::new(), parts, items };
        let made = step::model(&scene).unwrap();
        assert!(made.notes.is_empty(), "{name}: {:?}", made.notes);
        let written = &made.model.products[0].bodies[0];
        for edge in &written.edges {
            if let Curve::Spline(spline) = &edge.curve.curve {
                let count = spline.points.len();
                assert!(count <= large.points.len() + 2 * large.degree, "{name}: an edge has {count} points");
            }
        }
        let bytes = step::write(&made.model, &step::Header::default()).unwrap();
        assert!(bytes.len() < 60_000, "{name}: {} bytes", bytes.len());
        let back = step::read(&bytes).unwrap();
        let mut again = Shapes::default();
        let read = faces::body(&mut again, &back.model.products[0].bodies[0]).unwrap();
        let area = inside(&large) - if borders.len() > 1 { inside(&small) } else { 0.0 };
        let volume = measure(&again, &read).unwrap().volume;
        assert!((volume / (area * height) - 1.0).abs() < 1e-6, "{name}: {volume} instead of {}", area * height);
        assert_eq!(topology(&again, &read).unwrap().faces.len(), borders.len() + 2);
    }
}
