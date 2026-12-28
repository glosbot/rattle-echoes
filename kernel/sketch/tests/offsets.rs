// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Curves at a distance from others, worked out by hand.

use geom::{Frame, Segment};
use num::{Fault, Vec3};
use sketch::{Corners, Curve, CurveKind, Drawing, Ends, areas, offset, offset_both, outline_around, round_corner};
use std::f64::consts::PI;

fn p(x: f64, y: f64) -> Vec3 {
    Vec3::new(x, y, 0.0)
}

fn add(drawing: &mut Drawing, kind: CurveKind) -> u32 {
    drawing.curves.push(Curve { kind, construction: false, reference: false });
    drawing.curves.len() as u32 - 1
}

/// Lines from place to place, each with points of its own.
fn outline(places: &[Vec3], closed: bool) -> (Drawing, Vec<u32>) {
    let mut drawing = Drawing::default();
    let count = if closed { places.len() } else { places.len() - 1 };
    let lines = (0..count).map(|i| {
        let (start, end) = (drawing.point(places[i]), drawing.point(places[(i + 1) % places.len()]));
        add(&mut drawing, CurveKind::Line { start, end })
    });
    let lines = lines.collect();
    (drawing, lines)
}

/// The new lines go from place to place like the old ones.
#[track_caller]
fn agree(drawing: &Drawing, lines: &[u32], places: &[Vec3]) {
    for (i, line) in lines.iter().enumerate() {
        let segment = drawing.segment(*line).unwrap();
        let ends = [segment.start_point(), segment.end_point()];
        let expected = [places[i], places[(i + 1) % places.len()]];
        let near = (0..2).all(|i| (ends[i] - expected[i]).length() < 1e-9);
        assert!(near, "line {i} goes {ends:?} instead of {expected:?}");
    }
}

/// Curves above or below the plane get their offset at the same height, where it borders an area.
#[test]
fn curves_at_another_height() {
    for z in [5.0, -12.7] {
        let at = |x: f64, y: f64| Vec3::new(x, y, z);
        let places = [at(0.0, 0.0), at(40.0, 0.0), at(40.0, 30.0), at(0.0, 30.0)];
        for towards in [at(3.0, 9.0), p(3.0, 9.0)] {
            let (mut drawing, lines) = outline(&places, true);
            let new = offset(&mut drawing, &lines, towards, 5.0).unwrap();
            agree(&drawing, &new, &[at(5.0, 5.0), at(35.0, 5.0), at(35.0, 25.0), at(5.0, 25.0)]);
            agree(&drawing, &lines, &places);
            let sizes: Vec<f64> = areas(&drawing).unwrap().iter().map(|area| area.size).collect();
            assert!(sizes.len() == 2 && sizes.iter().all(|size| (size - 600.0).abs() < 1e-9), "{sizes:?}");
        }
        // Right above a line there is no side.
        let error = offset(&mut outline(&places, true).0, &[0, 1, 2, 3], p(20.0, 0.0), 5.0).unwrap_err();
        assert_eq!(error.fault, Fault::Refused);

        let mut drawing = Drawing::default();
        let [centre, start, end] = [at(0.0, 0.0), at(10.0, 0.0), at(0.0, 10.0)].map(|place| drawing.point(place));
        let arc = add(&mut drawing, CurveKind::Arc { centre, start, end });
        let new = offset(&mut drawing, &[arc], p(9.0, 9.0), 4.0).unwrap();
        let segment = drawing.segment(new[0]).unwrap();
        assert!((segment.start_point() - at(14.0, 0.0)).length() < 1e-9);
        assert!((segment.end_point() - at(0.0, 14.0)).length() < 1e-9);
    }
    // A single line with one end higher than the other lies in many planes. An arc that stands upright between level ends
    // has one, and its offset lies there.
    let mut drawing = Drawing::default();
    let [start, end, high] = [p(10.0, 0.0), p(-10.0, 0.0), Vec3::new(0.0, 9.0, 1.0)].map(|place| drawing.point(place));
    let slope = add(&mut drawing, CurveKind::Line { start, end: high });
    let curve = geom::Curve::Circle { frame: Frame::new(Vec3::ZERO, Vec3::Y, Vec3::X).unwrap(), radius: 10.0 };
    let upright = add(&mut drawing, CurveKind::Exact { curve: Segment { curve, start: 0.0, end: PI }, start, end });
    assert_eq!(offset(&mut drawing.clone(), &[slope], p(3.0, 20.0), 1.0).unwrap_err().fault, Fault::Refused);
    for (towards, radius) in [(Vec3::new(0.0, 7.0, -20.0), 12.0), (Vec3::new(0.0, 7.0, -3.0), 8.0)] {
        let new = offset(&mut drawing, &[upright], towards, 2.0).unwrap();
        let segment = drawing.segment(new[0]).unwrap();
        for (t, [x, z]) in [(segment.start, [radius, 0.0]), (segment.end, [-radius, 0.0]), (PI / 2.0, [0.0, -radius])] {
            assert!((segment.curve.point(t) - Vec3::new(x, 0.0, z)).length() < 1e-9, "{:?}", segment.curve.point(t));
        }
    }
}

/// A U whose slot is 6 wide and 10 deep: 2 outwards leave 2 of it. 4 outwards its walls have met, and nothing is left of
/// it but the rectangle around the whole, at any height.
#[test]
fn a_slot_narrower_than_twice_the_distance() {
    for z in [0.0, 8.0] {
        let u = [
            (0.0, 0.0),
            (26.0, 0.0),
            (26.0, 20.0),
            (16.0, 20.0),
            (16.0, 10.0),
            (10.0, 10.0),
            (10.0, 20.0),
            (0.0, 20.0),
        ];
        let places = u.map(|(x, y)| Vec3::new(x, y, z));
        let (mut drawing, lines) = outline(&places, true);
        let new = offset(&mut drawing.clone(), &lines, p(-5.0, -5.0), 2.0).unwrap();
        assert_eq!(new.len(), 8);
        let new = offset(&mut drawing, &lines, p(-5.0, -5.0), 4.0).unwrap();
        // The top comes from two lines, and each of them gives its half.
        assert_eq!(new.len(), 5);
        drawing.curves.drain(..8);
        let found = areas(&drawing).unwrap();
        assert!(found.len() == 1 && (found[0].size - 34.0 * 28.0).abs() < 1e-9, "{found:?}");
    }
}

#[test]
fn a_rectangle_inwards_and_outwards() {
    let places = [p(0.0, 0.0), p(40.0, 0.0), p(40.0, 30.0), p(0.0, 30.0)];
    let inner = [p(5.0, 5.0), p(35.0, 5.0), p(35.0, 25.0), p(5.0, 25.0)];
    let outer = [p(-5.0, -5.0), p(45.0, -5.0), p(45.0, 35.0), p(-5.0, 35.0)];
    let (inside, outside) = (p(3.0, 9.0), p(-7.0, -8.0));
    for (towards, distance, expected) in
        [(inside, 5.0, inner), (outside, 5.0, outer), (inside, -5.0, outer), (outside, -5.0, inner)]
    {
        let (mut drawing, lines) = outline(&places, true);
        let new = offset(&mut drawing, &lines, towards, distance).unwrap();
        assert_eq!(new, [4, 5, 6, 7]);
        agree(&drawing, &new, &expected);
        // The old lines stay, and the new ones share their four points.
        agree(&drawing, &lines, &places);
        assert_eq!(drawing.points.len(), 12);
        assert_eq!(areas(&drawing).unwrap().len(), 2);
    }
}

#[test]
fn corners_that_point_inwards_stay_sharp() {
    // The letter L, far from the origin, with its lines given in another order.
    let at = |places: [[f64; 2]; 6]| places.map(|[x, y]| p(1e5 + x, y - 1e5));
    let places = at([[0.0, 0.0], [40.0, 0.0], [40.0, 20.0], [20.0, 20.0], [20.0, 40.0], [0.0, 40.0]]);
    let expected = at([[5.0, 5.0], [35.0, 5.0], [35.0, 15.0], [15.0, 15.0], [15.0, 35.0], [5.0, 35.0]]);
    let (mut drawing, _) = outline(&places, true);
    let new = offset(&mut drawing, &[3, 0, 5, 2, 1, 4], p(1e5 + 10.0, 10.0 - 1e5), 5.0).unwrap();
    // The new curves come in the order in which the old ones were given.
    let place = |old: u32| new[[3, 0, 5, 2, 1, 4].iter().position(|given| *given == old).unwrap()];
    agree(&drawing, &[0, 1, 2, 3, 4, 5].map(place), &expected);
}

#[test]
fn slanted_lines_keep_their_distance() {
    // The sides 30, 40 and 50 have a circle of radius 10 around (10, 10) inside. At half that distance the triangle is
    // half as large around the same centre.
    let (mut drawing, lines) = outline(&[p(0.0, 0.0), p(30.0, 0.0), p(0.0, 40.0)], true);
    let new = offset(&mut drawing, &lines, p(10.0, 10.0), 5.0).unwrap();
    agree(&drawing, &new, &[p(5.0, 5.0), p(20.0, 5.0), p(5.0, 25.0)]);
    // Drawn against the first and the last line, the second keeps its own direction.
    let mut drawing = Drawing::default();
    for [from, to] in [[p(0.0, 0.0), p(30.0, 0.0)], [p(0.0, 40.0), p(30.0, 0.0)], [p(0.0, 40.0), p(0.0, 0.0)]] {
        let (start, end) = (drawing.point(from), drawing.point(to));
        add(&mut drawing, CurveKind::Line { start, end });
    }
    let new = offset(&mut drawing, &[0, 1, 2], p(10.0, 10.0), 5.0).unwrap();
    let second = drawing.segment(new[1]).unwrap();
    assert!(
        (second.start_point() - p(5.0, 25.0)).length() < 1e-9 && (second.end_point() - p(20.0, 5.0)).length() < 1e-9
    );
}

#[test]
fn round_corners_keep_their_centres() {
    let places = [p(0.0, 0.0), p(40.0, 0.0), p(40.0, 30.0), p(0.0, 30.0)];
    let (mut start, lines) = outline(&places, true);
    let mut curves: Vec<u32> = (0..4)
        .map(|i| {
            let corner = places[(i + 1) % 4];
            round_corner(&mut start, (lines[i], corner), (lines[(i + 1) % 4], corner), 5.0).unwrap()
        })
        .collect();
    curves.extend(&lines);
    let size = |width: f64, height: f64, radius: f64| width * height - (4.0 - PI) * radius * radius;
    for (distance, expected) in [(10.0, size(60.0, 50.0, 15.0)), (-3.0, size(34.0, 24.0, 2.0))] {
        let mut drawing = start.clone();
        let new = offset(&mut drawing, &curves, p(50.0, 50.0), distance).unwrap();
        for (old, new) in curves.iter().zip(&new).take(4) {
            let centre = |curve: u32| match drawing.curves[curve as usize].kind {
                CurveKind::Arc { centre, .. } => centre,
                _ => panic!("no arc"),
            };
            assert_eq!(centre(*old), centre(*new));
        }
        drawing.curves.drain(..8);
        let found = areas(&drawing).unwrap();
        assert!(found.len() == 1 && (found[0].size - expected).abs() < 1e-9, "{} not {expected}", found[0].size);
    }
    // At 5 mm the arcs have shrunk to points, and beyond that they are gone: the lines meet in sharp corners.
    for distance in [5.0, 6.0] {
        let mut drawing = start.clone();
        let new = offset(&mut drawing, &curves, p(50.0, 50.0), -distance).unwrap();
        let inner = [
            p(distance, distance),
            p(40.0 - distance, distance),
            p(40.0 - distance, 30.0 - distance),
            p(distance, 30.0 - distance),
        ];
        assert_eq!(new.len(), 4);
        agree(&drawing, &new, &inner);
    }
}

/// The table is 20 wide and 15 high. A groove with sides of 45° goes 5 down into its top, to a floor 2 wide.
fn grooved() -> Vec<Vec3> {
    let places =
        [(0.0, 0.0), (20.0, 0.0), (20.0, 15.0), (16.0, 15.0), (11.0, 10.0), (9.0, 10.0), (4.0, 15.0), (0.0, 15.0)];
    places.map(|(x, y)| p(x, y)).to_vec()
}

/// Outside of the table the floor of the groove gets shorter by twice the tangent of 22.5° for every millimetre, so it is
/// gone at 1 + √2 mm. From there on the sides of the groove meet.
#[test]
fn a_side_that_vanishes_lets_its_neighbours_meet() {
    let root = 2f64.sqrt();
    let outer = |d: f64| {
        [
            p(-d, -d),
            p(20.0 + d, -d),
            p(20.0 + d, 15.0 + d),
            p(16.0 + d - d * root, 15.0 + d),
            p(10.0, 9.0 + d * root),
            p(4.0 - d + d * root, 15.0 + d),
            p(-d, 15.0 + d),
        ]
    };
    let places = grooved();
    // Just before, all eight sides are there.
    let (mut drawing, lines) = outline(&places, true);
    let new = offset(&mut drawing, &lines, p(-1.0, -1.0), 2.414).unwrap();
    let floor = drawing.segment(new[4]).unwrap();
    assert!(new.len() == 8 && (floor.end_point() - floor.start_point()).length() < 2e-4);
    for distance in [2.4143, 3.0, 4.5] {
        // Whatever side comes first, and drawn the other way round too.
        for first in 0..8 {
            let mut places = places.clone();
            places.rotate_left(first);
            let (mut drawing, lines) = outline(&places, true);
            let new = offset(&mut drawing, &lines, p(-1.0, -1.0), distance).unwrap();
            assert_eq!(new, [8, 9, 10, 11, 12, 13, 14]);
            // The floor was side 4 of the table.
            let mut expected = outer(distance).to_vec();
            expected.rotate_left(if first > 4 { first - 1 } else { first });
            agree(&drawing, &new, &expected);
            assert_eq!(areas(&drawing).unwrap().len(), 2);
        }
        let mut back = places.clone();
        back.reverse();
        let (mut drawing, lines) = outline(&back, true);
        let new = offset(&mut drawing, &lines, p(-1.0, -1.0), distance).unwrap();
        let mut expected = outer(distance).to_vec();
        expected.reverse();
        agree(&drawing, &new, &expected);
    }
}

/// A quarter of a round hollow made of eight short lines, all equally long: beyond its radius they are gone together,
/// and the two long sides meet.
#[test]
fn many_sides_vanish_at_once() {
    let (sides, radius) = (8, 4.0);
    // The middle of each short line lies on the circle, and so do the ends of the long sides.
    let step = PI / 2.0 / f64::from(sides);
    let beyond = radius / (step / 2.0).cos();
    let mut places = vec![p(-20.0, -20.0), p(20.0, -20.0), p(20.0, -radius), p(0.0, -radius)];
    places.extend((0..sides).map(|i| {
        let angle = -PI / 2.0 - step * (f64::from(i) + 0.5);
        p(beyond * angle.cos(), beyond * angle.sin())
    }));
    places.extend([p(-radius, 0.0), p(-radius, 20.0), p(-20.0, 20.0)]);
    let (drawing, lines) = outline(&places, true);
    for distance in [3.9, 4.1, 7.0] {
        let mut drawing = drawing.clone();
        let new = offset(&mut drawing, &lines, p(5.0, 5.0), distance).unwrap();
        assert_eq!(new.len(), if distance < radius { lines.len() } else { 6 });
        if distance > radius {
            let d = distance;
            let expected = [
                p(-20.0 - d, -20.0 - d),
                p(20.0 + d, -20.0 - d),
                p(20.0 + d, d - radius),
                p(d - radius, d - radius),
                p(d - radius, 20.0 + d),
                p(-20.0 - d, 20.0 + d),
            ];
            agree(&drawing, &new, &expected);
        }
    }
}

/// The sizes of the areas that the new curves enclose alone.
fn sizes(drawing: &Drawing, new: &[u32]) -> Vec<f64> {
    let curves = new.iter().map(|&curve| drawing.curves[curve as usize].clone()).collect();
    let mut found: Vec<f64> =
        areas(&Drawing { curves, ..drawing.clone() }).unwrap().iter().map(|area| area.size).collect();
    found.sort_by(f64::total_cmp);
    found
}

/// A slot that closes, a wall that is used up, a line that vanishes between arcs or at the end of an open run, a sharp
/// corner beside a notch that has closed.
#[test]
fn where_more_than_a_side_vanishes() {
    // 10 wide, and 5.5 from both sides.
    let (mut drawing, lines) = outline(&[p(0.0, 0.0), p(40.0, 0.0), p(40.0, 10.0), p(0.0, 10.0)], true);
    assert!(offset(&mut drawing, &lines, p(20.0, 5.0), 5.5).unwrap().is_empty());
    // The circle inside of this triangle has a radius of 10.
    let (mut drawing, lines) = outline(&[p(0.0, 0.0), p(30.0, 0.0), p(0.0, 40.0)], true);
    assert!(offset(&mut drawing, &lines, p(10.0, 10.0), 10.5).unwrap().is_empty());
    // The floor of the groove is gone at 1 + √2, and its sides meet above its middle.
    let (mut drawing, lines) = outline(&grooved()[3..7], false);
    let new = offset(&mut drawing, &lines, p(10.0, 20.0), 3.0).unwrap();
    let (root, tip) = (2f64.sqrt(), p(10.0, 9.0 + 3.0 * 2f64.sqrt()));
    assert_eq!(new.len(), 2);
    agree(&drawing, &new, &[p(16.0 - 1.5 * root, 15.0 + 1.5 * root), tip, p(4.0 + 1.5 * root, 15.0 + 1.5 * root)]);
    // A notch below a corner. Both its sides are gone at 3, but the corner above it keeps its own sharp offset. The size
    // is that of OpenSCAD 2021.01, offset(delta = 3), which writes places with six digits.
    let notch = [p(0.0, 0.0), p(7.0, 20.0), p(-10.0, 20.0), p(-8.5, 18.0), p(-9.5, 18.3), p(-9.0, 17.5)];
    let (mut drawing, lines) = outline(&notch, true);
    let new = offset(&mut drawing, &lines, p(50.0, 0.0), 3.0).unwrap();
    assert!((sizes(&drawing, &new).iter().sum::<f64>() - 407.1214).abs() < 2e-3, "{:?}", sizes(&drawing, &new));
    // The sides of a slot with round ends come together when the ends are gone.
    let mut drawing = Drawing::default();
    let [a, b, c, d] = [p(0.0, 0.0), p(20.0, 0.0), p(20.0, 6.0), p(0.0, 6.0)].map(|place| drawing.point(place));
    let [left, right] = [p(0.0, 3.0), p(20.0, 3.0)].map(|place| drawing.point(place));
    let slot = [
        CurveKind::Line { start: a, end: b },
        CurveKind::Arc { centre: right, start: b, end: c },
        CurveKind::Line { start: c, end: d },
        CurveKind::Arc { centre: left, start: d, end: a },
    ];
    let slot = slot.map(|kind| add(&mut drawing, kind));
    let new = offset(&mut drawing, &slot, p(10.0, 3.0), 2.9).unwrap();
    assert!((sizes(&drawing, &new)[0] - (20.0 * 0.2 + PI * 0.01)).abs() < 1e-9);
    assert!(offset(&mut drawing, &slot, p(10.0, 3.0), 3.1).unwrap().is_empty());
}

#[test]
fn an_open_run_ends_square_to_its_lines() {
    let places = [p(0.0, 0.0), p(10.0, 0.0), p(10.0, 10.0)];
    // The nearest place to the first point is the corner itself, seen from its outer side.
    for (towards, expected) in [
        (p(14.0, -3.0), [p(0.0, -2.0), p(12.0, -2.0), p(12.0, 10.0)]),
        (p(5.0, 1.0), [p(0.0, 2.0), p(8.0, 2.0), p(8.0, 10.0)]),
    ] {
        let (mut drawing, lines) = outline(&places, false);
        let new = offset(&mut drawing, &lines, towards, 2.0).unwrap();
        agree(&drawing, &new, &expected);
    }
}

#[test]
fn a_circle_and_an_arc() {
    let mut drawing = Drawing::default();
    let centre = drawing.point(p(1.0, 2.0));
    let circle = add(&mut drawing, CurveKind::Circle { centre, radius: 10.0 });
    for (towards, radius) in [(p(2.0, 2.0), 7.0), (p(20.0, 2.0), 13.0)] {
        let new = offset(&mut drawing, &[circle], towards, 3.0).unwrap();
        assert_eq!(drawing.curves[new[0] as usize].kind, CurveKind::Circle { centre, radius });
    }
    // A quarter of a circle of radius 10 around the origin, 4 further out.
    let mut drawing = Drawing::default();
    let [centre, start, end] = [p(0.0, 0.0), p(10.0, 0.0), p(0.0, 10.0)].map(|place| drawing.point(place));
    let arc = add(&mut drawing, CurveKind::Arc { centre, start, end });
    let new = offset(&mut drawing, &[arc], p(9.0, 9.0), 4.0).unwrap();
    let segment = drawing.segment(new[0]).unwrap();
    assert!((segment.start_point() - p(14.0, 0.0)).length() < 1e-9);
    assert!((segment.end_point() - p(0.0, 14.0)).length() < 1e-9);
}

#[test]
fn what_has_no_offset_leaves_the_drawing_as_it_was() {
    let square = [p(0.0, 0.0), p(10.0, 0.0), p(10.0, 10.0), p(0.0, 10.0)];
    let fault = |drawing: &Drawing, curves: &[u32], towards: Vec3, distance: f64| {
        let mut changed = drawing.clone();
        let error = offset(&mut changed, curves, towards, distance).unwrap_err();
        assert_eq!(&changed, drawing);
        error.fault
    };
    let (drawing, lines) = outline(&square, true);
    let middle = p(5.0, 4.0);
    // Nothing is left inside at half of the width, nor beyond: that is an answer and no error.
    for distance in [5.0, 6.0] {
        let mut changed = drawing.clone();
        assert!(offset(&mut changed, &lines, middle, distance).unwrap().is_empty() && changed == drawing);
    }
    for distance in [0.0, f64::NAN, f64::INFINITY] {
        assert_eq!(fault(&drawing, &lines, middle, distance), Fault::Refused);
    }
    // On a line, only two that do not touch, one twice, none, one that does not exist.
    assert_eq!(fault(&drawing, &lines, p(5.0, 0.0), 1.0), Fault::Refused);
    assert_eq!(fault(&drawing, &[0, 2], middle, 1.0), Fault::Refused);
    assert_eq!(fault(&drawing, &[0, 0], middle, 1.0), Fault::Refused);
    assert_eq!(fault(&drawing, &[], middle, 1.0), Fault::Refused);
    assert_eq!(fault(&drawing, &[7], middle, 1.0), Fault::Broken);
    // In the continuation of an open run there is no side.
    assert_eq!(fault(&drawing, &[0], p(15.0, 0.0), 1.0), Fault::Refused);

    // A line there and back.
    let mut drawing = Drawing::default();
    let [start, end] = [p(-5.0, 0.0), p(5.0, 0.0)].map(|place| drawing.point(place));
    let line = add(&mut drawing, CurveKind::Line { start, end });
    let back = add(&mut drawing, CurveKind::Line { start: end, end: start });
    assert_eq!(fault(&drawing, &[line, back], p(0.0, 2.0), 1.0), Fault::Refused);
}

/// Two rooms of 20 x 20 with a passage 4 wide: at 3 mm its walls have passed each other, and two rooms of 14 x 14 are
/// left.
#[test]
fn an_outline_that_falls_apart() {
    let rooms = [
        [0.0, 0.0],
        [20.0, 0.0],
        [20.0, 8.0],
        [40.0, 8.0],
        [40.0, 0.0],
        [60.0, 0.0],
        [60.0, 20.0],
        [40.0, 20.0],
        [40.0, 12.0],
        [20.0, 12.0],
        [20.0, 20.0],
        [0.0, 20.0],
    ];
    let (drawing, lines) = outline(&rooms.map(|[x, y]| p(x, y)), true);
    let new = offset(&mut drawing.clone(), &lines, p(5.0, 5.0), 1.0).unwrap();
    assert_eq!(new.len(), 12);
    let mut drawing = drawing;
    let new = offset(&mut drawing, &lines, p(5.0, 5.0), 3.0).unwrap();
    let sizes = sizes(&drawing, &new);
    assert!(sizes.len() == 2 && sizes.iter().all(|size| (size - 196.0).abs() < 1e-9), "{sizes:?}");
}

/// Half a circle of radius 5 on a line. Inside, the line and the arc just meet. Outside each goes on until they meet, the
/// arc on its circle: at y = -1 on the circle of radius 6 around the middle.
#[test]
fn an_arc_at_sharp_corners() {
    let mut drawing = Drawing::default();
    let [start, end, centre] = [p(-5.0, 0.0), p(5.0, 0.0), p(0.0, 0.0)].map(|place| drawing.point(place));
    let line = add(&mut drawing, CurveKind::Line { start, end });
    let arc = add(&mut drawing, CurveKind::Arc { centre, start: end, end: start });
    for (towards, y, radius) in [(p(0.0, 2.0), 1.0, 4.0f64), (p(0.0, -2.0), -1.0, 6.0)] {
        let new = offset(&mut drawing, &[line, arc], towards, 1.0).unwrap();
        assert_eq!(new.len(), 2);
        let x = (radius * radius - 1.0).sqrt();
        agree(&drawing, &new[..1], &[p(-x, y), p(x, y)]);
        let arc = drawing.segment(new[1]).unwrap();
        assert!((arc.start_point() - p(x, y)).length() < 1e-9 && (arc.end_point() - p(-x, y)).length() < 1e-9);
        assert!(matches!(drawing.curves[new[1] as usize].kind, CurveKind::Arc { centre: own, .. } if own == centre));
    }
}

/// A band so thin that rounding decides on which side of its border a place in it lies.
#[test]
fn a_long_run_with_a_tiny_width() {
    let (mut drawing, run) = outline(&[p(0.0, 0.0), p(1000.0, 0.0), p(1000.0, 700.0)], false);
    let new = outline_around(&mut drawing, &run, p(-10.0, 90.0), [0.005; 2], Corners::Sharp, Ends::Flat).unwrap();
    let curves = new.iter().map(|&curve| drawing.curves[curve as usize].clone()).collect();
    let band = areas(&Drawing { curves, ..drawing.clone() }).unwrap();
    let size: f64 = band.iter().map(|area| area.size).sum();
    assert_eq!(new.len(), 6);
    assert!((size - 17.0).abs() < 1e-9, "{size}");
    let [one, other] = offset_both(&mut drawing, &run, p(-10.0, 90.0), [0.005; 2], Corners::Sharp).unwrap();
    assert_eq!((one.len(), other.len()), (2, 2));
}
