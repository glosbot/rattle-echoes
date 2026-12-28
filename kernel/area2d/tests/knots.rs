// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Outlines that cross, touch and run along themselves or each other.

mod common;

use area2d::{Border, check_area, check_lines};
use common::Random;
use geom::{Curve, Frame, Segment, Spline};
use num::{Fault, Result, Vec3};
use std::f64::consts::{PI, TAU};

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

fn spline(points: &[Vec3], is_closed: bool) -> Segment {
    let spline = if is_closed { Spline::through_closed(points) } else { Spline::through(points, None, None) }.unwrap();
    let (start, end) = spline.domain();
    Segment { curve: Curve::Spline(spline.into()), start, end }
}

fn border(pieces: Vec<Segment>) -> Border {
    (3..).zip(pieces).collect()
}

fn way(corners: &[(f64, f64)]) -> Border {
    border(corners.windows(2).map(|pair| line(at(pair[0].0, pair[0].1), at(pair[1].0, pair[1].1))).collect())
}

fn polygon(corners: &[(f64, f64)]) -> Border {
    way(&[corners, &corners[..1]].concat())
}

fn reversed(border: &Border) -> Border {
    border.iter().rev().map(|(number, piece)| (*number, piece.reversed())).collect()
}

/// What is said about the outlines, also when all of them are walked backwards.
fn said(check: fn(&[Border]) -> Result<()>, outlines: &[Border]) -> String {
    let words = |outlines: &[Border]| match check(outlines) {
        Ok(()) => "sound".to_string(),
        Err(error) => {
            assert_eq!(error.fault, Fault::Refused, "{error}");
            error.to_string()
        }
    };
    let back: Vec<Border> = outlines.iter().map(reversed).collect();
    let (one, other) = (words(outlines), words(&back));
    assert_eq!(one.split(" near").next(), other.split(" near").next(), "{outlines:?}");
    one
}

const CROSSES: &str = "an outline crosses itself or another one near ";
const TOUCHES: &str = "an outline crosses or touches itself or another one near ";
const ALONG: &str = "an outline runs along itself or another one near ";
const WRONG: &str = "an outline lies on the wrong side of another one";
const SOUND: &str = "sound";

#[test]
fn areas_that_are_none() {
    let square = || polygon(&[(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)]);
    let hole = |corners: &[(f64, f64)]| reversed(&polygon(corners));
    let box_at = |x: f64, y: f64, size: f64| hole(&[(x, y), (x + size, y), (x + size, y + size), (x, y + size)]);
    let circle = |x: f64, radius: f64| border(vec![arc(at(x, 0.0), radius, 0.0, TAU)]);
    for (outlines, words) in [
        (vec![square()], SOUND),
        (vec![square(), box_at(2.0, 2.0, 3.0), box_at(6.0, 6.0, 2.0)], SOUND),
        (vec![circle(0.0, 5.0), reversed(&circle(1.0, 2.0))], SOUND),
        // A figure of eight, with the crossing in the middle of two sides, of one side, and in a corner of both ways.
        (vec![polygon(&[(0.0, 0.0), (10.0, 10.0), (10.0, 0.0), (0.0, 10.0)])], "crosses (5, 5)"),
        (vec![polygon(&[(0.0, 0.0), (5.0, 5.0), (10.0, 10.0), (10.0, 0.0), (0.0, 10.0)])], "crosses (5, 5)"),
        (
            vec![polygon(&[(0.0, 0.0), (5.0, 5.0), (10.0, 10.0), (10.0, 0.0), (5.0, 5.0), (0.0, 10.0)])],
            "crosses (5, 5)",
        ),
        (vec![border(vec![spline(&[at(0.0, 0.0), at(9.0, 9.0), at(9.0, 0.0), at(0.0, 9.0)], true)])], "crosses"),
        // It goes around its loop twice, but nowhere backwards.
        (
            vec![polygon(&[
                (0.0, 0.0),
                (9.0, 0.0),
                (9.0, 6.0),
                (3.0, 6.0),
                (3.0, 3.0),
                (6.0, 3.0),
                (6.0, 9.0),
                (0.0, 9.0),
            ])],
            "crosses (6, 6)",
        ),
        // It touches itself in a point: a corner on a corner, and a corner on a side from inside.
        (vec![polygon(&[(0.0, 0.0), (5.0, 5.0), (10.0, 0.0), (10.0, 10.0), (5.0, 5.0), (0.0, 10.0)])], SOUND),
        (vec![polygon(&[(0.0, 0.0), (20.0, 0.0), (20.0, 20.0), (10.0, 0.0), (0.0, 20.0)])], SOUND),
        (vec![polygon(&[(0.0, 0.0), (20.0, 0.0), (20.0, 20.0), (10.0, -0.001), (0.0, 20.0)])], "crosses"),
        (vec![square(), hole(&[(5.0, 0.0), (7.0, 2.0), (3.0, 2.0)])], SOUND),
        (vec![circle(0.0, 5.0), reversed(&circle(3.0, 2.0))], SOUND),
        // It runs back along itself, or the hole along the outer border.
        (
            vec![polygon(&[(0.0, 0.0), (10.0, 0.0), (15.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)])],
            "along (10, 0)",
        ),
        (vec![square(), hole(&[(3.0, 0.0), (6.0, 0.0), (6.0, 2.0), (3.0, 2.0)])], "along (3, 0)"),
        (vec![square(), square()], "along (0, 0)"),
        (vec![circle(0.0, 5.0), circle(0.0, 5.0)], "along (5, 0)"),
        (vec![circle(0.0, 5.0), reversed(&border(vec![arc(at(0.0, 0.0), 5.0, 1.0, 1.0 + TAU)]))], "along"),
        // Two borders.
        (vec![square(), box_at(5.0, 5.0, 8.0)], "crosses"),
        (vec![square(), box_at(1.0, 1.0, 4.0), box_at(4.0, 4.0, 4.0)], "crosses"),
        (vec![square(), box_at(15.0, 5.0, 3.0)], WRONG),
        (vec![square(), reversed(&box_at(5.0, 5.0, 3.0))], WRONG),
        (vec![square(), box_at(2.0, 2.0, 6.0), box_at(4.0, 4.0, 2.0)], WRONG),
        (vec![circle(0.0, 5.0), reversed(&circle(4.0, 3.0))], "crosses"),
    ] {
        check(&said(check_area, &outlines), words, CROSSES, &outlines);
    }
}

#[test]
fn lines_that_meet() {
    let turn = 5f64;
    let end = at(5.0 * turn.cos(), 5.0 * turn.sin());
    let round = |x: f64| border(vec![arc(at(x, 0.0), 5.0, 0.0, TAU)]);
    for (outlines, words) in [
        (vec![way(&[(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (5.0, 5.0)])], SOUND),
        (vec![polygon(&[(0.0, 0.0), (10.0, 0.0), (10.0, 10.0)])], SOUND),
        (vec![round(0.0)], SOUND),
        (vec![border(vec![spline(&[at(0.0, 0.0), at(9.0, 3.0), at(4.0, 7.0), at(0.0, 3.0)], true)])], SOUND),
        (vec![border(vec![line(at(-5.0, 5.0), at(0.0, 5.0)), arc(at(0.0, 0.0), 5.0, PI / 2.0, -PI / 2.0)])], SOUND),
        // A line that runs back into the arc that it touches: a sharp corner.
        (vec![border(vec![line(at(7.0, 5.0), at(0.0, 5.0)), arc(at(0.0, 0.0), 5.0, PI / 2.0, -PI / 2.0)])], SOUND),
        (vec![way(&[(0.0, 0.0), (10.0, 10.0), (10.0, 0.0), (0.0, 10.0)])], "crosses (5, 5)"),
        (vec![polygon(&[(0.0, 0.0), (10.0, 10.0), (10.0, 0.0), (0.0, 10.0)])], "crosses (5, 5)"),
        // The end on a side, on a corner and on the start of another outline; a corner on a side.
        (vec![way(&[(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (5.0, 0.0)])], "crosses (5, 0)"),
        (vec![way(&[(0.0, 0.0), (5.0, 0.0), (10.0, 0.0), (10.0, 10.0), (5.0, 0.0)])], "crosses (5, 0)"),
        (vec![way(&[(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (5.0, 0.0), (0.0, 9.0)])], "crosses (5, 0)"),
        (vec![polygon(&[(0.0, 0.0), (5.0, 5.0), (9.0, 0.0), (9.0, 9.0), (5.0, 5.0), (0.0, 9.0)])], "crosses (5, 5)"),
        (vec![way(&[(0.0, 0.0), (10.0, 0.0)]), way(&[(10.0, 0.0), (5.0, 10.0)])], SOUND),
        (vec![way(&[(0.0, 0.0), (10.0, 0.0)]), way(&[(5.0, 0.0), (5.0, 10.0)])], "crosses (5, 0)"),
        (vec![way(&[(0.0, 0.0), (10.0, 10.0)]), way(&[(10.0, 0.0), (0.0, 10.0)])], "crosses (5, 5)"),
        (vec![round(0.0), round(10.0)], "crosses (5, 0)"),
        // Back along itself: a part of the way, all of it, and once more forward.
        (vec![way(&[(0.0, 0.0), (10.0, 0.0), (5.0, 0.0)])], "along (5, 0)"),
        (vec![way(&[(0.0, 0.0), (10.0, 0.0), (0.0, 0.0)])], "along (0, 0)"),
        (vec![way(&[(0.0, 0.0), (10.0, 0.0), (0.0, 0.0), (10.0, 0.0)])], "along (0, 0)"),
        (vec![round(0.0), round(0.0)], "along (5, 0)"),
        // Curves.
        (vec![border(vec![arc(at(0.0, 0.0), 5.0, 0.0, turn), line(end, at(2.0, 8.0))])], "crosses"),
        (vec![border(vec![spline(&[at(0.0, 0.0), at(9.0, 9.0), at(9.0, 0.0), at(0.0, 9.0)], false)])], "crosses"),
    ] {
        check(&said(check_lines, &outlines), words, TOUCHES, &outlines);
    }
}

fn check(said: &str, expected: &str, crosses: &str, outlines: &[Border]) {
    let (start, place) = expected.split_once(' ').unwrap_or((expected, ""));
    let start = match start {
        "crosses" => crosses,
        "along" => ALONG,
        _ => return assert_eq!(said, expected, "{outlines:?}"),
    };
    assert!(said.starts_with(start) && (place.is_empty() || said.ends_with(place)), "{said}, not {expected}");
}

/// Two splines that run into each other in one direction lie on each other next to their corner.
#[test]
fn splines_in_a_sharp_corner() {
    let bent = |height: f64| {
        let points = vec![at(0.0, 0.0), at(4.0, 0.0), at(9.0, height)];
        let spline = Spline { degree: 2, knots: vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0], points, weights: Vec::new() };
        Segment { curve: Curve::Spline(spline.into()), start: 0.0, end: 1.0 }
    };
    let horn = border(vec![bent(3.0).reversed(), bent(6.0)]);
    assert_eq!(said(check_lines, std::slice::from_ref(&horn)), SOUND);
    let area = [vec![(9, line(at(9.0, 6.0), at(9.0, 3.0)))], horn].concat();
    assert_eq!(said(check_area, &[area]), SOUND);
}

/// Polygons between the points of a small grid cross, touch and run along themselves in every way. Whole numbers tell
/// what they do.
#[test]
fn random_polygons_and_whole_numbers() {
    let mut random = Random::new(77);
    let mut count = [0; 4];
    for _ in 0..4000 {
        let mut corners: Vec<(i64, i64)> = Vec::new();
        for _ in 0..3 + random.below(5) {
            let corner = (random.below(6) as i64, random.below(6) as i64);
            if corners.last() != Some(&corner) {
                corners.push(corner);
            }
        }
        if corners.len() < 3 || corners.first() == corners.last() {
            continue;
        }
        let closed = [&corners[..], &corners[..1]].concat();
        let of = |corners: &[(i64, i64)]| corners.iter().map(|&(x, y)| (x as f64, y as f64)).collect::<Vec<_>>();
        let (open_meets, _) = meets(&corners, false);
        let (closed_meets, closed_along) = meets(&closed, true);
        assert_eq!(check_lines(&[way(&of(&corners))]).is_err(), open_meets, "{corners:?}");
        assert_eq!(check_lines(&[way(&of(&closed))]).is_err(), closed_meets, "{closed:?}");
        let rounds = rounds(&closed);
        let is_area = !closed_along && rounds.iter().max().unwrap() - rounds.iter().min().unwrap() < 2;
        let result = check_area(&[way(&of(&closed))]);
        assert_eq!(result.is_ok(), is_area, "{closed:?} {rounds:?} {result:?}");
        for (i, is_so) in [open_meets, closed_meets, is_area, is_area && closed_meets].into_iter().enumerate() {
            count[i] += is_so as usize;
        }
    }
    assert!(count.iter().all(|&count| count > 30), "{count:?}");
}

type Point = (i64, i64);

fn turn(a: Point, b: Point, c: Point) -> i64 {
    ((b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0)).signum()
}

/// Does a way meet itself, and does it run along itself?
fn meets(way: &[Point], is_closed: bool) -> (bool, bool) {
    let on = |p: Point, a: Point, b: Point| {
        turn(a, b, p) == 0
            && (a.0.min(b.0)..=a.0.max(b.0)).contains(&p.0)
            && (a.1.min(b.1)..=a.1.max(b.1)).contains(&p.1)
    };
    let sides: Vec<(Point, Point)> = way.windows(2).map(|pair| (pair[0], pair[1])).collect();
    let (mut meets, mut along) = (false, false);
    for (i, &(a, b)) in sides.iter().enumerate() {
        for (j, &(c, d)) in sides.iter().enumerate().take(i) {
            // Points that both have; two different ones make a common line.
            let mut common: Vec<Point> = [a, b, c, d].into_iter().filter(|&p| on(p, a, b) && on(p, c, d)).collect();
            common.sort_unstable();
            common.dedup();
            let crosses = turn(a, b, c) * turn(a, b, d) < 0 && turn(c, d, a) * turn(c, d, b) < 0;
            let is_joint = common.len() == 1
                && (j + 1 == i && common[0] == a || is_closed && j == 0 && i + 1 == sides.len() && common[0] == b);
            along |= common.len() > 1;
            meets |= crosses || common.len() > 1 || common.len() == 1 && !is_joint;
        }
    }
    (meets, along)
}

/// How often the way goes around each area that it encloses: looked up on both sides of each part of each side.
fn rounds(way: &[Point]) -> Vec<i32> {
    let real = |p: Point| (p.0 as f64, p.1 as f64);
    let sides: Vec<_> = way.windows(2).map(|pair| (real(pair[0]), real(pair[1]))).collect();
    let mut found = vec![0];
    for &((ax, ay), (bx, by)) in &sides {
        let (dx, dy) = (bx - ax, by - ay);
        let mut stops = vec![0.0, 1.0];
        for &((cx, cy), (ex, ey)) in &sides {
            let (fx, fy) = (ex - cx, ey - cy);
            let sine = dx * fy - dy * fx;
            if sine != 0.0 {
                stops.push((((cx - ax) * fy - (cy - ay) * fx) / sine).clamp(0.0, 1.0));
            }
        }
        stops.sort_by(f64::total_cmp);
        for pair in stops.windows(2).filter(|pair| pair[1] - pair[0] > 1e-6) {
            let t = pair[0] + (pair[1] - pair[0]) * 0.4321;
            for side in [1e-6, -1e-6] {
                let (x, y) = (ax + dx * t - dy * side, ay + dy * t + dx * side);
                let turned = |&((ax, ay), (bx, by)): &((f64, f64), (f64, f64))| {
                    let (a, b) = ((ax - x, ay - y), (bx - x, by - y));
                    (a.0 * b.1 - a.1 * b.0).atan2(a.0 * b.0 + a.1 * b.1)
                };
                found.push((sides.iter().map(turned).sum::<f64>() / TAU).round() as i32);
            }
        }
    }
    found
}
