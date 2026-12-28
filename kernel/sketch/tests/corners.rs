// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Rounded corners that are worked out by hand.

use num::{Fault, Vec3};
use sketch::{Curve, CurveKind, Drawing, areas, round_corner};
use std::f64::consts::{FRAC_PI_2, PI};

fn p(x: f64, y: f64) -> Vec3 {
    Vec3::new(x, y, 0.0)
}

/// Lines between points that belong to each line alone.
fn lines(ends: &[[Vec3; 2]]) -> Drawing {
    let mut drawing = Drawing::default();
    for [start, end] in ends {
        let (start, end) = (drawing.point(*start), drawing.point(*end));
        drawing.curves.push(Curve { kind: CurveKind::Line { start, end }, construction: false, reference: false });
    }
    drawing
}

/// Start, end and centre of an arc, and the ends of the two lines.
#[track_caller]
fn agree(drawing: &Drawing, arc: u32, expected: [Vec3; 3], sides: [[Vec3; 2]; 2]) {
    let CurveKind::Arc { centre, start, end } = drawing.curves[arc as usize].kind else { panic!("no arc") };
    let found = [start, end, centre].map(|point| drawing.points[point as usize]);
    let near = |a: Vec3, b: Vec3| (a - b).length() < 1e-9;
    assert!(found.iter().zip(expected).all(|(a, b)| near(*a, b)), "{found:?} instead of {expected:?}");
    for (line, expected) in sides.iter().enumerate() {
        let segment = drawing.segment(line as u32).unwrap();
        let found = [segment.start_point(), segment.end_point()];
        assert!(near(found[0], expected[0]) && near(found[1], expected[1]), "{found:?} instead of {expected:?}");
    }
    // The arc hangs on the lines by the numbers of the points.
    let ends = |line: usize| match drawing.curves[line].kind {
        CurveKind::Line { start, end } => [start, end],
        _ => panic!("no line"),
    };
    let touches = |point: u32| ends(0).contains(&point) != ends(1).contains(&point);
    assert!(touches(start) && touches(end));
}

#[test]
fn a_right_angle_is_exact() {
    // The upper right corner of a rectangle of 180 by 130 with a radius of 12.
    let corner = p(90.0, 65.0);
    let mut drawing = lines(&[[p(-90.0, 65.0), corner], [corner, p(90.0, -65.0)]]);
    let arc = round_corner(&mut drawing, (0, corner), (1, corner), 12.0).unwrap();
    assert_eq!(arc, 2);
    let sides = [[p(-90.0, 65.0), p(78.0, 65.0)], [p(90.0, 53.0), p(90.0, -65.0)]];
    agree(&drawing, arc, [p(90.0, 53.0), p(78.0, 65.0), p(78.0, 53.0)], sides);
    assert_eq!(drawing.segment(arc).unwrap().length(), 12.0 * FRAC_PI_2);
    // Each line had its own point there and moved it: only the centre is new.
    assert_eq!(drawing.points.len(), 5);
}

#[test]
fn the_order_and_the_directions_of_the_lines_do_not_matter() {
    // An angle of 60 degrees between the x axis and a line up to the right. With a radius of 3 the arc touches both
    // 3 * cot(30°) = 3 * sqrt(3) from the corner, and its centre is 3 above the x axis.
    let root = 3f64.sqrt();
    let (level, slope) = ([p(0.0, 0.0), p(20.0, 0.0)], [p(0.0, 0.0), p(10.0, 10.0 * root)]);
    let (low, high) = (p(3.0 * root, 0.0), p(1.5 * root, 4.5));
    let back = |ends: [Vec3; 2]| [ends[1], ends[0]];
    for case in 0..8 {
        let mut sides = [[low, level[1]], [high, slope[1]]];
        let mut drawn = [level, slope];
        for (bit, side) in [(1, 0), (2, 1)] {
            if case & bit > 0 {
                (drawn[side], sides[side]) = (back(drawn[side]), back(sides[side]));
            }
        }
        let mut drawing = lines(&drawn);
        let (first, second) = if case & 4 > 0 { (1, 0) } else { (0, 1) };
        let arc = round_corner(&mut drawing, (first, p(0.0, 0.0)), (second, p(0.0, 0.0)), 3.0).unwrap();
        agree(&drawing, arc, [high, low, p(3.0 * root, 3.0)], sides);
    }
}

#[test]
fn four_corners_of_a_rectangle_with_shared_points() {
    let mut drawing = Drawing::default();
    let far = 1e5;
    let corners = [p(far, 0.0), p(far + 40.0, 0.0), p(far + 40.0, 30.0), p(far, 30.0)].map(|p| drawing.point(p));
    for i in 0..4 {
        let kind = CurveKind::Line { start: corners[i], end: corners[(i + 1) % 4] };
        drawing.curves.push(Curve { kind, construction: false, reference: false });
    }
    for i in 0..4 {
        let corner = drawing.points[corners[(i + 1) % 4] as usize];
        round_corner(&mut drawing, (i as u32, corner), ((i as u32 + 1) % 4, corner), 5.0).unwrap();
    }
    // Four centres and four new ends: no point is left over.
    assert_eq!((drawing.points.len(), drawing.curves.len()), (12, 8));
    let areas = areas(&drawing).unwrap();
    let size = 40.0 * 30.0 - (4.0 - PI) * 25.0;
    assert!(areas.len() == 1 && (areas[0].size - size).abs() < 1e-8, "{areas:?} instead of {size}");
}

#[test]
fn a_point_that_others_need_stays() {
    // Three lines from one point: only the first two are rounded.
    let mut drawing = Drawing::default();
    let points = [p(0.0, 0.0), p(10.0, 0.0), p(0.0, 10.0), p(-10.0, 0.0)].map(|p| drawing.point(p));
    for end in &points[1..] {
        let kind = CurveKind::Line { start: points[0], end: *end };
        drawing.curves.push(Curve { kind, construction: false, reference: false });
    }
    round_corner(&mut drawing, (0, p(0.0, 0.0)), (1, p(0.0, 0.0)), 2.0).unwrap();
    assert_eq!(drawing.points[0], p(0.0, 0.0));
    assert_eq!(drawing.segment(2).unwrap().start_point(), p(0.0, 0.0));
    assert_eq!(drawing.segment(0).unwrap().start_point(), p(2.0, 0.0));
    assert_eq!(drawing.segment(1).unwrap().start_point(), p(0.0, 2.0));
}

#[test]
fn lines_that_cross_or_do_not_reach() {
    let cross = [[p(-10.0, 0.0), p(10.0, 0.0)], [p(0.0, -10.0), p(0.0, 10.0)]];
    // What lies towards the points stays: the left and the upper half.
    let mut drawing = lines(&cross);
    let arc = round_corner(&mut drawing, (0, p(-1.0, 0.5)), (1, p(0.0, 4.0)), 2.0).unwrap();
    let sides = [[p(-10.0, 0.0), p(-2.0, 0.0)], [p(0.0, 2.0), p(0.0, 10.0)]];
    agree(&drawing, arc, [p(-2.0, 0.0), p(0.0, 2.0), p(-2.0, 2.0)], sides);
    // The point on the crossing says nothing.
    let mut drawing = lines(&cross);
    let error = round_corner(&mut drawing, (0, p(0.0, 0.0)), (1, p(0.0, 4.0)), 2.0).unwrap_err();
    assert_eq!((error.fault, drawing), (Fault::Refused, lines(&cross)));

    // Both end before their corner at 0 0; the arc begins after the end of one and before that of the other.
    let mut drawing = lines(&[[p(1.0, 0.0), p(10.0, 0.0)], [p(0.0, 3.0), p(0.0, 10.0)]]);
    let arc = round_corner(&mut drawing, (0, p(1.0, 0.0)), (1, p(0.0, 3.0)), 2.0).unwrap();
    let sides = [[p(2.0, 0.0), p(10.0, 0.0)], [p(0.0, 2.0), p(0.0, 10.0)]];
    agree(&drawing, arc, [p(0.0, 2.0), p(2.0, 0.0), p(2.0, 2.0)], sides);
}

#[test]
fn what_cannot_be_rounded_leaves_the_drawing_as_it_was() {
    let corner = p(0.0, 0.0);
    let mut start = lines(&[
        [corner, p(10.0, 0.0)],
        [corner, p(0.0, 5.0)],
        [p(0.0, 1.0), p(10.0, 1.0)],
        [corner, p(-10.0, 0.0)],
        [corner, p(0.0, -5.0)],
    ]);
    start.curves[4].reference = true;
    let circle = CurveKind::Circle { centre: 0, radius: 1.0 };
    start.curves.push(Curve { kind: circle, construction: false, reference: false });
    let round = |first, second, radius| {
        let mut drawing = start.clone();
        let error = round_corner(&mut drawing, (first, corner), (second, corner), radius).unwrap_err();
        assert_eq!(drawing, start);
        error.fault
    };
    // A right angle takes as much of each line as the radius: all of the shorter one, or more than it has.
    assert_eq!(round(0, 1, 5.0), Fault::Refused);
    assert_eq!(round(0, 1, 7.0), Fault::Refused);
    for radius in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert_eq!(round(0, 1, radius), Fault::Refused);
    }
    // Side by side, one after the other, with itself, a reference, no curve. The line begins in the middle of the circle:
    // nothing with the radius of the circle fits between them there. Until circles could be rounded this was `Missing`.
    assert_eq!(round(0, 2, 1.0), Fault::Refused);
    assert_eq!(round(0, 3, 1.0), Fault::Refused);
    assert_eq!(round(0, 0, 1.0), Fault::Refused);
    assert_eq!(round(0, 4, 1.0), Fault::Refused);
    assert_eq!(round(0, 5, 1.0), Fault::Refused);
    assert_eq!(round(0, 9, 1.0), Fault::Broken);
}
