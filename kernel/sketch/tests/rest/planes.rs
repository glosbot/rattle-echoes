// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Lines and arcs off the plane of the sketch: what the judges cannot say, by formulas.

use geom::Frame;
use num::Vec3;
use sketch::{Drawing, areas, chain, offset_with, shapes};
use std::f64::consts::PI;

fn tilted() -> Frame {
    Frame::new(Vec3::new(5.0, -7.0, 30.0), Vec3::new(1.0, -2.0, 3.0), Vec3::new(2.0, 1.0, 0.0)).expect("a plane")
}

/// Lines in space that close a border lie in a plane of their own, and that area has the size of the shape.
#[test]
fn lines_in_space_close_an_area_in_their_plane() {
    let frame = tilted();
    let mut drawing = Drawing::default();
    let places = [[0.0, 0.0], [40.0, 0.0], [40.0, 25.0], [0.0, 25.0]];
    let places = places.map(|[x, y]| frame.point(Vec3::new(x, y, 0.0)));
    let numbers = shapes::outline(&mut drawing, &places, true).unwrap();
    assert_eq!(chain(&drawing, numbers[0], false).unwrap(), numbers);
    let found = areas(&drawing).unwrap();
    assert_eq!(found.len(), 1);
    assert!((found[0].size - 1000.0).abs() < 1e-9, "{}", found[0].size);
    let middle = found[0].place.point(found[0].centre);
    assert!((middle - frame.point(Vec3::new(20.0, 12.5, 0.0))).length() < 1e-9, "{middle:?}");
    // The normal of the plane, turned up.
    assert!(found[0].place.z.cross(frame.z).length() < 1e-12 && found[0].place.z.z > 0.0);
}

/// A chain of lines that leaves every plane is walked end to end, and borders nothing.
#[test]
fn a_chain_of_lines_in_space() {
    let mut drawing = Drawing::default();
    let places = [[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [10.0, 20.0, 0.0], [10.0, 20.0, 30.0], [0.0, 20.0, 30.0]];
    let places = places.map(|[x, y, z]| Vec3::new(x, y, z));
    let numbers = shapes::outline(&mut drawing, &places, false).unwrap();
    assert_eq!(chain(&drawing, numbers[2], false).unwrap(), numbers);
    assert!(areas(&drawing).unwrap().is_empty());
    let total: f64 = numbers
        .iter()
        .map(|&n| {
            let piece = drawing.segment(n).unwrap();
            (piece.end_point() - piece.start_point()).length()
        })
        .sum();
    assert!((total - 70.0).abs() < 1e-12, "{total}");
    let towards = Vec3::new(5.0, 5.0, 0.0);
    let error = offset_with(&mut drawing, &numbers, towards, 1.0, Default::default()).unwrap_err();
    assert!(error.to_string().contains("plane"), "{error}");
}

/// An arc and its chord on a tilted plane: the area of a segment of a circle, r^2 (a - sin a) / 2.
#[test]
fn an_arc_off_the_plane_and_its_chord() {
    let frame = tilted();
    let mut drawing = Drawing::default();
    let radius = 12.0;
    let turn = 2.0 * PI / 3.0;
    let curve = geom::Segment { curve: geom::Curve::Circle { frame, radius }, start: 0.4, end: 0.4 + turn };
    let (from, to) = (curve.start_point(), curve.end_point());
    crate::judged_curves::exact(&mut drawing, curve);
    shapes::line(&mut drawing, to, from).unwrap();
    let found = areas(&drawing).unwrap();
    assert_eq!(found.len(), 1);
    let size = radius * radius * (turn - turn.sin()) / 2.0;
    assert!((found[0].size - size).abs() < 1e-9, "{} {size}", found[0].size);
}

/// An arc drawn at a height stays at that height, in every way of drawing it that takes places off the plane.
#[test]
fn a_level_arc_above_the_sketch() {
    let mut drawing = Drawing::default();
    let at = |x, y| Vec3::new(x, y, 17.0);
    let numbers = [
        shapes::arc(&mut drawing, at(10.0, 0.0), at(0.0, 10.0), at(-10.0, 0.0)).unwrap(),
        shapes::arc_by_centre(&mut drawing, at(0.0, 0.0), at(-10.0, 0.0), at(10.0, 0.0)).unwrap(),
    ];
    for number in numbers {
        let piece = drawing.segment(number).unwrap();
        let length = (piece.end - piece.start).abs() * 10.0;
        assert!((length - 10.0 * PI).abs() < 1e-9, "{length}");
        for i in 0..=8 {
            let p = piece.curve.point(piece.start + (piece.end - piece.start) * f64::from(i) / 8.0);
            assert!((p.z - 17.0).abs() < 1e-12 && (p.x.hypot(p.y) - 10.0).abs() < 1e-9, "{p:?}");
        }
    }
    let found = areas(&drawing).unwrap();
    assert_eq!(found.len(), 1);
    assert!((found[0].size - 100.0 * PI).abs() < 1e-9);
    assert!((found[0].place.origin.z - 17.0).abs() < 1e-12);
}
