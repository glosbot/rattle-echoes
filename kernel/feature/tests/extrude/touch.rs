// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Outlines that touch themselves, thin places and sharp corners.

use crate::outlines::*;
use body::{Body, Shapes};
use geom::{Curve, Frame, Segment};
use num::Vec3;
use sketch::Border;
use std::f64::consts::{PI, TAU};

fn made(borders: &[Border], height: f64) -> (Shapes, Body) {
    let mut shapes = Shapes::default();
    let body = push(&mut shapes, Frame::WORLD, borders, 0.0, height).unwrap();
    assert_eq!(body.mesh.check(), Ok(()));
    (shapes, body)
}

/// Where parts of the area meet only in a corner, the bodies above them stay apart: each has its own points.
#[test]
fn parts_that_meet_in_a_corner_stay_apart() {
    let one = rectangle(v(0.0, 0.0), v(10.0, 10.0));
    let other = rectangle(v(10.0, 10.0), v(30.0, 20.0));
    let (shapes, body) = made(&[one, other], 4.0);
    near(volume(&body), 4.0 * 300.0, 1e-9);
    assert_eq!(body.mesh.points.len(), 16);
    let pieces = body::pieces(&body).unwrap();
    assert_eq!(pieces.len(), 2);
    near(volume(&pieces[0]), 800.0, 1e-9);
    near(volume(&pieces[1]), 400.0, 1e-9);
    let all = body::cut(&shapes, &body, &[&pieces[0]]).unwrap();
    near(volume(&all), 400.0, 1e-6);
}

/// A square hole stands on its corner in the middle of a side, and another one in a corner of the outline: there the
/// body falls apart.
#[test]
fn a_hole_touches_the_border() {
    // As two borders, and as the one border that walks into the hole.
    let hole = [v(10.0, 0.0), v(5.0, 5.0), v(10.0, 10.0), v(15.0, 5.0)];
    let outer = polygon(&[v(0.0, 0.0), v(10.0, 0.0), v(20.0, 0.0), v(20.0, 20.0), v(0.0, 20.0)]);
    let single = [&[v(0.0, 0.0)], &hole[..], &[v(10.0, 0.0), v(20.0, 0.0), v(20.0, 20.0), v(0.0, 20.0)]].concat();
    for borders in [vec![outer, polygon(&hole)], vec![polygon(&single)]] {
        let (shapes, body) = made(&borders, 3.0);
        near(volume(&body), 3.0 * 350.0, 1e-9);
        assert_eq!(body::topology(&shapes, &body).unwrap().edges.iter().filter(|e| e.length == 3.0).count(), 9);
        assert_eq!(body.mesh.points.len(), 2 * 9);
    }
    // The hole touches the outline in two corners.
    let across = [v(0.0, 0.0), v(12.0, 13.0), v(20.0, 20.0), v(13.0, 12.0)];
    let square = rectangle(v(0.0, 0.0), v(20.0, 20.0));
    let (_, body) = made(&[square, polygon(&across)], 3.0);
    let halves = body::pieces(&body).unwrap();
    assert_eq!(halves.len(), 2);
    near(volume(&halves[0]), volume(&halves[1]), 1e-9);
}

/// A round hole inside a disc that touches its rim: both circles run in the same direction there.
#[test]
fn a_round_hole_touches_the_rim() {
    for angle in [0.0, 0.3, 1.0, 2.5, 4.4] {
        let turned = |x: f64| v(x * f64::cos(angle), x * f64::sin(angle));
        // As the areas of a sketch bring it: both circles begin and end where they touch.
        let rim = border(vec![arc(v(0.0, 0.0), 20.0, angle, angle + TAU)]);
        let hole = border(vec![arc(turned(12.5), 7.5, angle + TAU, angle)]);
        let (_, body) = made(&[rim, hole], 2.0);
        near(volume(&body), 2.0 * PI * (400.0 - 56.25), 0.0005 * volume(&body));
        assert_eq!(body::pieces(&body).unwrap().len(), 1, "it hangs together on the other side");
    }
}

/// Between two circles that nearly touch, facets stay within a tenth of the wall.
#[test]
fn thin_walls_get_finer_facets() {
    let count = |thin: f64| {
        let hole = reversed(&circle(v(20.0 - 5.0 - thin, 0.0), 5.0));
        let (_, body) = made(&[circle(v(0.0, 0.0), 20.0), hole], 1.0);
        near(volume(&body), 375.0 * PI, 0.0005 * 375.0 * PI);
        body.mesh.points.len()
    };
    let (thick, thin, thinner) = (count(1.0), count(0.01), count(0.001));
    assert!(thick < 2000 && thin > thick && thinner > thin, "{thick} {thin} {thinner}");
    // A ring that is 0.01 mm thick has the volume of a ring.
    let (_, ring) = made(&[circle(v(0.0, 0.0), 10.01), reversed(&circle(v(0.0, 0.0), 10.0))], 1.0);
    near(volume(&ring), PI * (10.01f64.powi(2) - 100.0), 0.0005 * 0.63);
}

/// The same down to where two places are one. Few angles, because every one has 36,000 points.
#[test]
fn circles_that_all_but_touch() {
    for (thin, angle) in [(1e-4, 0.123), (1e-5, 0.456), (4e-6, 3.3), (2e-6, 0.0)] {
        let away = 15.0 - thin;
        let hole = reversed(&circle(v(away * f64::cos(angle), away * f64::sin(angle)), 5.0));
        let (_, body) = made(&[circle(v(0.0, 0.0), 20.0), hole], 1.0);
        near(volume(&body), 375.0 * PI, 0.0005 * 375.0 * PI);
    }
}

/// The first hole touches the rim and nearly touches the second one. The thin wall gives it finer facets than the rim
/// has, and these would cross the rim's next to the touching point.
#[test]
fn a_touching_hole_with_finer_facets() {
    let mut random = Random(21);
    for _ in 0..20 {
        let angle = random.between(0.0, TAU);
        let away = |x: f64| v(x * angle.cos(), x * angle.sin());
        let borders = [
            border(vec![arc(v(0.0, 0.0), 20.0, angle, angle + TAU)]),
            border(vec![arc(away(15.0), 5.0, angle + TAU, angle)]),
            reversed(&circle(away(15.0 - 10.002), 5.0)),
        ];
        // Seen from the other side, the same circle has its angles the other way round.
        let mut borders = borders;
        if random.chance(0.5) {
            let frame = Frame::new(away(15.0), -Vec3::Z, Vec3::X).unwrap();
            let (start, end) = (-angle - TAU, -angle);
            borders[1] = border(vec![Segment { curve: Curve::Circle { frame, radius: 5.0 }, start, end }]);
        }
        let (_, body) = made(&borders, 1.0);
        near(volume(&body), 350.0 * PI, 0.0005 * 350.0 * PI);
        assert!(body.mesh.points.len() < 20_000, "{} points", body.mesh.points.len());
    }
}

/// A crescent: two arcs that run into each other at a small angle. Their facets may cross where the arcs do not.
#[test]
fn sharp_corners_close() {
    let mut random = Random(3);
    for _ in 0..200 {
        let radius = random.between(2.0, 40.0);
        let half = random.between(0.2, 1.4);
        let ends = (PI / 2.0 - half, PI / 2.0 + half);
        // The second arc goes through the same two ends around a centre a little higher or lower.
        let height = radius * half.cos();
        let width = radius * half.sin();
        let lower = height - 10f64.powf(random.between(-3.0, 0.5));
        let other = width.hypot(lower);
        let angle = width.atan2(lower);
        let outer = arc(v(0.0, 0.0), radius, ends.0, ends.1);
        let inner = arc(v(0.0, height - lower), other, PI / 2.0 + angle, PI / 2.0 - angle);
        let borders = [border(vec![outer, inner])];
        let (exact, _) = areas(&borders);
        let mut borders = borders;
        if exact < 0.0 {
            borders[0] = reversed(&borders[0]);
        }
        let mut shapes = Shapes::default();
        let body = match push(&mut shapes, Frame::WORLD, &borders, 0.0, 1.0) {
            Ok(body) => body,
            Err(e) => panic!("{e}: {borders:?}"),
        };
        near(volume(&body), exact.abs(), 0.0015 * size(&body.mesh).area);
        assert_eq!(
            body.mesh.points.iter().filter(|p| (**p - Vec3::new(width, height, 0.0)).length() < 1e-9).count(),
            1
        );
    }
}
