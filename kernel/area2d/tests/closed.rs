// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Borders with small gaps, and what `closed` makes of them.

mod common;

use area2d::{Border, closed, enclosed};
use common::{Random, length_of};
use geom::{Curve, Frame, Segment, Spline};
use num::{Fault, Vec3};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

fn at(x: f64, y: f64) -> Vec3 {
    Vec3::new(x, y, 0.0)
}

fn line(a: Vec3, b: Vec3) -> Segment {
    let way = b - a;
    Segment { curve: Curve::Line { origin: a, direction: way.unit().unwrap() }, start: 0.0, end: way.length() }
}

fn arc(centre: Vec3, radius: f64, start: f64, end: f64) -> Segment {
    Segment { curve: Curve::Circle { frame: Frame { origin: centre, ..Frame::WORLD }, radius }, start, end }
}

fn spline(points: &[Vec3]) -> Segment {
    let degree = points.len() - 1;
    let knots = [vec![0.0; degree + 1], vec![1.0; degree + 1]].concat();
    let spline = Spline { degree, knots, points: points.to_vec(), weights: Vec::new() };
    Segment { curve: Curve::Spline(spline.into()), start: 0.0, end: 1.0 }
}

fn border(pieces: Vec<Segment>) -> Border {
    (3..).zip(pieces).collect()
}

/// The largest distance between the end of a piece and the start of the next one.
fn gap(border: &Border) -> f64 {
    let next = border.iter().cycle().skip(1);
    let gaps = border.iter().zip(next).map(|((_, one), (_, next))| (one.end_point() - next.start_point()).length());
    gaps.fold(0.0, f64::max)
}

/// Closes a border and checks that only what must change does, and by how much.
#[track_caller]
fn close(given: &Border) -> Border {
    let made = closed(given).unwrap();
    assert!(gap(&made) <= 1e-9, "{}", gap(&made));
    assert_eq!(made.len(), given.len());
    for ((number, piece), (old_number, old)) in made.iter().zip(given) {
        assert_eq!(number, old_number);
        // Along its curve an end moves by up to 0.003 mm, beside it by up to 0.00005 mm.
        let moved =
            [piece.start_point() - old.start_point(), piece.end_point() - old.end_point()].map(|way| way.length());
        assert!(moved.iter().all(|&step| step <= 3.0501e-3), "{moved:?}");
        let beside = (0..=16).map(|i| {
            let p = piece.curve.point(piece.start + (piece.end - piece.start) * i as f64 / 16.0);
            (old.curve.point(old.curve.nearest(p)) - p).length()
        });
        let beside = beside.fold(0.0, f64::max);
        assert!(beside <= 1.0001e-4, "{beside}: {piece:?} from {old:?}");
        // No turn more or less.
        assert!((length_of(piece) - length_of(old)).abs() <= 6.2e-3, "{piece:?} from {old:?}");
    }
    made
}

#[test]
fn what_is_closed_does_not_change() {
    let given = border(vec![line(at(1.0, 0.0), at(-1.0, 0.0)), arc(at(0.0, 0.0), 1.0, PI, TAU)]);
    assert_eq!(close(&given), given);
    let whole = border(vec![arc(at(5.0, 5.0), 3.0, 1.0, 1.0 + TAU)]);
    assert_eq!(close(&whole), whole);
}

#[test]
fn ends_go_to_where_the_curves_cross() {
    // One line ends too early, the other one too late.
    let given = border(vec![
        line(at(0.0, 0.0), at(2.99997, 0.0)),
        line(at(3.0, -3e-5), at(3.0, 4.0)),
        line(at(3.0, 4.0), at(0.0, 0.0)),
    ]);
    let made = close(&given);
    assert!((made[0].1.end - 3.0).abs() < 1e-15 && (made[1].1.start - 3e-5).abs() < 1e-15);
    assert!(made.iter().zip(&given).all(|((_, piece), (_, old))| piece.curve == old.curve));
    // An arc goes on as well.
    let given = border(vec![arc(at(0.0, 0.0), 2.0, 1e-5, PI), line(at(-2.0, 0.0), at(2.0, 0.0))]);
    let made = close(&given);
    assert!(made[0].1.start.abs() < 1e-15 && made[0].1.curve == given[0].1.curve);
}

/// A line that cuts a circle with the radius 1 so flatly that it ends 0.00001 mm beside it, 0.002 mm before the place
/// where they cross, and a border around the two.
fn flat_corner() -> (Border, f64) {
    let depth = 1.2e-5f64;
    let crossing = (depth * (2.0 - depth)).sqrt();
    let x = -crossing - 1.8e-3;
    let from = at(-(1f64.sin()), 1.0 - 1f64.cos());
    let start = -FRAC_PI_2 - x.abs().asin();
    let given = border(vec![
        arc(at(0.0, 1.0), 1.0, -FRAC_PI_2 - 1.0, start),
        line(at(x, depth), at(3.0, depth)),
        line(at(3.0, depth), at(3.0, -1.0)),
        line(at(3.0, -1.0), from),
    ]);
    (given, crossing)
}

#[test]
fn ends_go_farther_where_nothing_is_in_the_way() {
    let (given, crossing) = flat_corner();
    assert!(gap(&given) > 9e-6);
    let made = close(&given);
    assert!(made.iter().zip(&given).all(|((_, piece), (_, old))| piece.curve == old.curve));
    let corner = made[0].1.end_point();
    assert!((corner - at(-crossing, 1.2e-5)).length() < 1e-9, "{corner:?}");

    // An arc and the line that it touches, which end 0.0025 mm before the point where they do.
    let from = at(-(1f64.sin()), 1.0 - 1f64.cos());
    let touching = border(vec![
        arc(at(0.0, 1.0), 1.0, -FRAC_PI_2 - 1.0, -FRAC_PI_2 - 2.5e-3),
        line(at(-2.5e-3, 0.0), at(3.0, 0.0)),
        line(at(3.0, 0.0), at(3.0, -1.0)),
        line(at(3.0, -1.0), from),
    ]);
    assert!(gap(&touching) > 3e-6);
    let made = close(&touching);
    assert!(made.iter().zip(&touching).all(|((_, piece), (_, old))| piece.curve == old.curve));
    assert!(made[0].1.end_point().length() < 1e-4, "{:?}", made[0].1.end_point());

    // The first corner with another piece of the border on the way: the line is turned, as beside an arc that it touches.
    let (mut given, _) = flat_corner();
    let x = -crossing - 0.9e-3;
    let tip = at(x, -2e-6);
    given[2].1 = line(at(3.0, 1.2e-5), tip);
    given[3].1 = line(tip, given[0].1.start_point());
    let made = close(&given);
    assert_eq!((&made[0], &made[2], &made[3]), (&given[0], &given[2], &given[3]));
    assert!((made[1].1.start_point() - given[0].1.end_point()).length() < 1e-12);
}

#[test]
fn a_line_beside_the_arc_that_it_touches() {
    // Two half circles and two lines, one of them 0.00001 mm too far out. Neither curve crosses the other one.
    let off = 1e-5;
    let given = border(vec![
        line(at(0.0, -1.0 - off), at(4.0, -1.0 - off)),
        arc(at(4.0, 0.0), 1.0, -FRAC_PI_2, FRAC_PI_2),
        line(at(4.0, 1.0), at(0.0, 1.0)),
        arc(at(0.0, 0.0), 1.0, FRAC_PI_2, 3.0 * FRAC_PI_2),
    ]);
    let made = close(&given);
    assert_eq!(made[1..], given[1..]);
    assert!((made[0].1.start_point() - at(0.0, -1.0)).length() < 1e-12);
    assert!((made[0].1.end_point() - at(4.0, -1.0)).length() < 1e-12);
    // A short line that hardly turns away from the arc would have to go farther than it is long.
    let (sin, cos) = 1e-3f64.sin_cos();
    let start = at(sin, 1.0 - cos);
    let given = border(vec![
        arc(at(0.0, 1.0), 1.0, -FRAC_PI_2 - 1.0, -FRAC_PI_2 + 1e-3),
        line(start - at(0.0, 1.17e-5), start + at(2.17e-3, 1e-5)),
        line(start + at(2.17e-3, 1e-5), at(-(1f64.sin()), 1.0 - 1f64.cos())),
    ]);
    let made = close(&given);
    assert_eq!((&made[0], &made[2]), (&given[0], &given[2]));
    assert!((made[1].1.end_point() - given[1].1.end_point()).length() < 1e-15);
}

#[test]
fn arcs_and_splines_beside_each_other() {
    // The upper arc is the longer one.
    let given = border(vec![
        arc(at(0.0, 0.0), 1.0, PI, TAU),
        arc(at(-0.5, 0.0), 1.5 + 2e-5, 0.0, PI),
        arc(at(-1.5, 0.0), 0.5, PI, TAU),
    ]);
    let made = close(&given);
    assert_eq!(made[0], given[0]);
    assert!(matches!(made[1].1.curve, Curve::Circle { radius, .. } if (radius - 1.5).abs() < 2e-5));
    // A spline cannot go on beyond its end, so the end itself moves; its other points stay.
    let points = [at(0.0, 0.0), at(1.0, 2.0), at(2.0, 1.0), at(3.0, 1.0 + 3e-5)];
    let given = border(vec![spline(&points), arc(at(3.0, 0.0), 1.0, FRAC_PI_2, 0.0), line(at(4.0, 0.0), points[0])]);
    let made = close(&given);
    assert_eq!(made[1..], given[1..]);
    let Curve::Spline(spline_made) = &made[0].1.curve else { panic!("no spline any more") };
    assert_eq!(spline_made.points[..3], points[..3]);
}

#[test]
fn a_curve_that_meets_itself() {
    let given = border(vec![arc(at(1.0, 2.0), 4.0, 0.5, 0.5 + TAU - 1e-5)]);
    let made = close(&given);
    assert!((made[0].1.end - made[0].1.start - TAU).abs() < 1e-12);
    let drop = spline(&[at(0.0, 0.0), at(3.0, 4.0), at(-3.0, 4.0), at(2e-5, -3e-5)]);
    let made = close(&border(vec![drop]));
    assert_eq!(made[0].1.start_point(), made[0].1.end_point());
}

#[test]
fn larger_gaps_are_refused() {
    let open = |gap: f64| {
        border(vec![
            line(at(0.0, 0.0), at(3.0, 0.0)),
            line(at(3.0, gap), at(3.0, 4.0)),
            line(at(3.0, 4.0), at(0.0, 0.0)),
        ])
    };
    close(&open(4.9e-5));
    let error = closed(&open(5.1e-5)).unwrap_err();
    assert_eq!(error.fault, Fault::Refused);
    assert!(error.text.contains("open, by 0.000051"), "{}", error.text);
    assert_eq!(closed(&[]).unwrap_err().fault, Fault::Refused);
    let mut lost = open(0.0);
    lost[1].1.start = f64::NAN;
    assert_eq!(closed(&lost).unwrap_err().fault, Fault::Refused);
}

/// Closed outlines of all kinds of curves whose ends are moved a little, so that nothing meets any more.
#[test]
fn many_outlines() {
    let mut random = Random::new(17);
    for round in 0..2000 {
        let count = 2 + random.below(6);
        let corners: Vec<Vec3> = (0..count)
            .map(|i| {
                let (sin, cos) = (TAU * (i as f64 + 0.7 * random.unit()) / count as f64).sin_cos();
                at(8.0 * cos, 5.0 * sin)
            })
            .collect();
        let mut near = |p: Vec3| {
            let (sin, cos) = (random.unit() * TAU).sin_cos();
            p + at(cos, sin) * (2.4e-5 * random.unit())
        };
        let ends: Vec<[Vec3; 2]> = (0..count).map(|i| [near(corners[i]), near(corners[(i + 1) % count])]).collect();
        let pieces = ends.iter().map(|&[a, b]| {
            let across = at(b.y - a.y, a.x - b.x);
            match random.below(3) {
                0 => line(a, b),
                1 => spline(&[a, a + (b - a) * 0.3 + across * (random.unit() - 0.2), b]),
                _ => {
                    // Not more than half a circle.
                    let high = 0.1 + 3.0 * random.unit();
                    let centre = (a + b) * 0.5 - across * high;
                    let angle = |p: Vec3| (p - centre).y.atan2((p - centre).x);
                    let start = angle(a);
                    arc(centre, (a - centre).length(), start, start + (angle(b) - start).rem_euclid(TAU))
                }
            }
        });
        let given = border(pieces.collect());
        let made = close(&given);
        // And what is closed stays as it is.
        assert_eq!(close(&made), made, "round {round}");
    }
}

/// Arcs between lines that touch them, all a little off: some cross nearby, others far away or nowhere.
#[test]
fn many_lines_that_touch_arcs() {
    let mut random = Random::new(18);
    for _ in 0..5000 {
        let fault = 10f64.powi(-(5 + random.below(5) as i32));
        let mut near = |x: f64| x + fault * (2.0 * random.unit() - 1.0);
        let mut near = |x: f64, y: f64| at(near(x), near(y));
        let given = border(vec![
            line(near(0.0, -1.0), near(4.0, -1.0)),
            arc(near(4.0, 0.0), 1.0, -FRAC_PI_2, FRAC_PI_2),
            line(near(4.0, 1.0), near(0.0, 1.0)),
            arc(near(0.0, 0.0), 1.0, FRAC_PI_2, 3.0 * FRAC_PI_2),
        ]);
        close(&given);
    }
}

/// How deep the line goes into the circle in the next two tests, and the radius of the circle.
const FLAT: (f64, f64) = (1.5e-6, 0.2);

/// A line goes 0.0000015 mm deep into a circle, so they cross twice, 0.0015 mm apart. Both end in the middle between.
/// There a border that turns back leaves the line in the first crossing that it comes to, not in the one behind it, where
/// it would have crossed itself. One that goes on has a free choice, and the area on its other side has the same corner.
#[test]
fn a_line_that_goes_a_little_into_an_arc() {
    let (depth, radius) = FLAT;
    let half = (depth * (2.0 * radius - depth)).sqrt();
    for turn in [0.0, 0.4, 1.3, 2.2, 3.1, 4.4, 5.9] {
        let (sin, cos) = f64::sin_cos(turn);
        let put = |x: f64, y: f64| at(7.0 + x * cos - y * sin, -3.0 + x * sin + y * cos);
        let bend = |end: f64| arc(put(0.0, radius), radius, turn - FRAC_PI_2, turn + end);
        // The side that the line comes from, and the one that the arc leads to.
        let border_from = |line_side: f64, arc_side: f64| {
            let (far, high) = (put(3.0 * line_side, depth), put(3.0 * line_side, 1.0));
            let arc = bend(if arc_side > 0.0 { 0.0 } else { -PI });
            let end = arc.end_point();
            let above = put(radius * arc_side, 1.0);
            border(vec![line(far, put(0.0, depth)), arc, line(end, above), line(above, high), line(high, far)])
        };
        let corner = |given: &Border| {
            assert!(gap(given) > 1e-6);
            close(given)[0].1.end_point()
        };
        for side in [1.0, -1.0] {
            let back = border_from(side, side);
            assert!((corner(&back) - put(side * half, depth)).length() < 1e-9);
            let on = border_from(side, -side);
            let found = corner(&on);
            let away = [half, -half].map(|x| (found - put(x, depth)).length());
            assert!(away[0].min(away[1]) < 1e-9, "{away:?}");
            // The same curves the other way round.
            let turned = |(number, piece): &(u32, Segment)| {
                (*number, Segment { curve: piece.curve.clone(), start: piece.end, end: piece.start })
            };
            for given in [back, on] {
                let other: Border = given.iter().rev().map(turned).collect();
                let place = other.len() - 1;
                assert!((close(&other)[place].1.start_point() - corner(&given)).length() < 1e-9);
            }
        }
    }
}

/// The same line and arc with a line across them on either side. Each of the two areas between them ends in the crossing
/// on its own side, so their sizes are exact.
#[test]
fn areas_beside_a_line_that_goes_a_little_into_an_arc() {
    let ((depth, radius), wide) = (FLAT, 0.15);
    let curves = [
        line(at(-1.0, depth), at(1.0, depth)),
        arc(at(0.0, radius), radius, -FRAC_PI_2 - 1.2, -FRAC_PI_2 + 1.2),
        line(at(-wide, -1.0), at(-wide, 1.0)),
        line(at(wide, 1.0), at(wide, -1.0)),
    ];
    let areas = enclosed(&(0..).zip(curves).collect::<Vec<_>>()).unwrap();
    // Under the circle from its middle up to x.
    let under = |x: f64| ((radius * radius - x * x).sqrt() * x + radius * radius * (x / radius).asin()) / 2.0;
    let half = (depth * (2.0 * radius - depth)).sqrt();
    let wanted = (radius - depth) * (wide - half) - (under(wide) - under(half));
    let sizes: Vec<f64> = areas.iter().map(|area| area.size).collect();
    assert_eq!(sizes.len(), 2, "{sizes:?}");
    assert!(sizes.iter().all(|size| (size - wanted).abs() < 1e-12), "{sizes:?} {wanted}");
}

/// The areas between curves come with borders without gaps too.
#[test]
fn areas_between_curves_that_touch() {
    let off = 9e-6;
    let curves = [
        line(at(0.0, -1.0 - off), at(4.0, -1.0 - off)),
        arc(at(4.0, 0.0), 1.0, -FRAC_PI_2, FRAC_PI_2),
        line(at(4.0, 1.0), at(0.0, 1.0)),
        arc(at(0.0, 0.0), 1.0, FRAC_PI_2, 3.0 * FRAC_PI_2),
    ];
    let areas = enclosed(&(0..).zip(curves).collect::<Vec<_>>()).unwrap();
    assert_eq!(areas.len(), 1);
    assert!(gap(&areas[0].borders[0]) <= 1e-9);
    // Size and centre belong to the border that comes out.
    assert!((areas[0].size - 8.0 - PI).abs() < 1e-12, "{}", areas[0].size);
    assert!((areas[0].centre.x - 2.0).abs() < 1e-12 && areas[0].centre.y.abs() < 1e-12);
}
