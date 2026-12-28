// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Ends that begin in a direction, lean, go on from other faces, or are round.

use crate::shapes::*;
use body::{Body, Shapes, measure};
use feature::{LoftEnd, LoftWays};
use geom::{Frame, Surface};
use num::Vec3;
use sketch::Border;
use std::f64::consts::PI;

type Place = (Frame, Vec<Border>);

fn disc(z: f64, r: f64) -> Place {
    (at(z), vec![circle(Vec3::ZERO, r)])
}

fn ends<'a>(one: LoftEnd<'a>, two: LoftEnd<'a>) -> LoftWays<'a> {
    LoftWays { ends: [one, two], ..LoftWays::default() }
}

fn made(shapes: &mut Shapes, sections: &[Place], ways: &LoftWays) -> Body {
    let body = with(shapes, sections, false, ways).expect("a loft");
    sound(shapes, &body);
    body
}

fn volume_of(sections: &[Place], ways: &LoftWays) -> f64 {
    let mut shapes = Shapes::default();
    let body = made(&mut shapes, sections, ways);
    measure(&shapes, &body).expect("a size").volume
}

fn near(found: f64, exact: f64, off: f64) {
    assert!((found - exact).abs() <= off * exact.abs().max(1.0), "{found} instead of {exact}");
}

/// A curve of degree 3 from its ends and its directions there.
fn hermite([a, b]: [f64; 2], [p, q]: [f64; 2], t: f64) -> (f64, f64) {
    let (bend, turn) = (p + q - 2.0 * (b - a), 3.0 * (b - a) - 2.0 * p - q);
    (a + t * (p + t * (turn + t * bend)), p + t * (2.0 * turn + 3.0 * t * bend))
}

/// The content of a round body from the curves of its radius and its height.
fn turned(radius: impl Fn(f64) -> (f64, f64), height: impl Fn(f64) -> (f64, f64)) -> f64 {
    let count = 2000;
    let at = |i: usize| {
        let t = i as f64 / count as f64;
        PI * radius(t).0.powi(2) * height(t).1
    };
    let weight = |i: usize| if i == 0 || i == count { 1.0 } else { 2.0 + 2.0 * (i % 2) as f64 };
    (0..=count).map(|i| weight(i) * at(i)).sum::<f64>() / (3 * count) as f64
}

#[test]
fn a_round_tip() {
    let tip = |z: f64| (at(z), vec![]);
    let round = |weight: f64| LoftEnd::Round { weight };
    // With a weight of 1 a paraboloid
    near(volume_of(&[tip(0.0), disc(7.0, 3.0)], &ends(round(1.0), LoftEnd::Free)), PI * 9.0 * 7.0 / 2.0, 1e-8);
    near(volume_of(&[disc(0.0, 3.0), tip(7.0)], &ends(LoftEnd::Free, round(1.0))), PI * 9.0 * 7.0 / 2.0, 1e-8);
    // With another one: r = w r t + (1 - w) r t², z = h t²
    let w = 1.5;
    let exact = turned(|t| (3.0 * (w * t + (1.0 - w) * t * t), 0.0), |t| (0.0, 14.0 * t));
    near(volume_of(&[tip(0.0), disc(7.0, 3.0)], &ends(round(w), LoftEnd::Free)), exact, 1e-8);
    // The tip touches its plane, also over a square
    let mut shapes = Shapes::default();
    let body = made(&mut shapes, &[(at(0.0), vec![square(3.0)]), tip(7.0)], &ends(LoftEnd::Free, round(1.0)));
    near(measure(&shapes, &body).expect("a size").volume, 36.0 * 7.0 / 2.0, 1e-9);
}

#[test]
fn along_a_direction() {
    // Up from both ends: the square is pushed aside in an S, every cut keeps its area
    let square_at = |z: f64, x: f64| (at(z), vec![rectangle(v(x - 2.0, -2.0), v(x + 2.0, 2.0))]);
    let up = |weight: f64| LoftEnd::Along { direction: Vec3::Z * 3.0, weight };
    let sections = [square_at(0.0, 0.0), square_at(10.0, 5.0)];
    near(volume_of(&sections, &ends(up(1.0), up(1.0))), 160.0, 1e-9);
    near(volume_of(&sections, &ends(up(0.5), up(2.0))), 160.0, 1e-9);
    near(
        volume_of(&[square_at(0.0, 0.0), square_at(6.0, 1.0), square_at(10.0, 5.0)], &ends(up(1.0), up(0.7))),
        160.0,
        1e-9,
    );
    // Straight up between two equal ones: flat sides
    let mut shapes = Shapes::default();
    let same = [square_at(0.0, 0.0), square_at(10.0, 0.0)];
    made(&mut shapes, &same, &ends(up(1.0), up(1.0)));
    assert_eq!(kinds(&shapes)[0], 6);
    // An edge can have a direction, too: the cut is 4 wide, and as deep as the line in y says
    let edge = (at(10.0), vec![border(vec![line(v(-2.0, 0.0), v(2.0, 0.0))])]);
    let long = 104.0_f64.sqrt();
    let depth = |t: f64| hermite([2.0, 0.0], [0.0, 0.0], t).0;
    let height = |t: f64| hermite([0.0, 10.0], [long, long], t).1;
    let count = 2000;
    let sum: f64 = (0..count).map(|i| (i as f64 + 0.5) / count as f64).map(|t| 8.0 * depth(t) * height(t)).sum();
    let found = volume_of(&[square_at(0.0, 0.0), edge], &ends(up(1.0), up(1.0)));
    assert!((found - sum / count as f64).abs() < 0.8, "{found} beside {}", sum / count as f64);
}

#[test]
fn leaning_outwards_and_inwards() {
    let (r, s, h): (f64, f64, f64) = (3.0, 5.0, 8.0);
    let long = (h * h + (s - r) * (s - r)).sqrt();
    for (one, two, w) in [(0.0, 0.0, 1.0), (0.4, 0.0, 1.0), (-0.3, 0.5, 0.8)] {
        let lean = |angle: f64| LoftEnd::Leaning { angle, weight: w };
        // Into the loft the body becomes wider at the first end, and at the last one seen from there
        let speed = long * w;
        let radius = |t: f64| hermite([r, s], [speed * f64::sin(one), -speed * f64::sin(two)], t);
        let height = |t: f64| hermite([0.0, h], [speed * f64::cos(one), speed * f64::cos(two)], t);
        near(volume_of(&[disc(0.0, r), disc(h, s)], &ends(lean(one), lean(two))), turned(radius, height), 1e-6);
    }
    // A square prism whose sides lean at the start by 45 degrees and are free at the end
    let sides = [(at(0.0), vec![square(3.0)]), (at(8.0), vec![square(3.0)])];
    let w = 1.0;
    let found = volume_of(&sides, &ends(LoftEnd::Leaning { angle: PI / 4.0, weight: w }, LoftEnd::Free));
    // The line is a parabola: with T at the start and the slope S it is T t + (S - T) t²
    let lean = 8.0 * w * (PI / 4.0).sin();
    let half = |t: f64| 3.0 + lean * (t - t * t);
    let height = |t: f64| lean + 2.0 * (8.0 - lean) * t;
    let count = 4000;
    let sum: f64 = (0..count).map(|i| (i as f64 + 0.5) / count as f64).map(|t| 4.0 * half(t).powi(2) * height(t)).sum();
    near(found, sum / count as f64, 1e-6);
    // Around a hole leaning outwards makes the hole narrower
    let ring = |z: f64| (at(z), vec![circle(Vec3::ZERO, 6.0), reversed(&circle(Vec3::ZERO, 3.0))]);
    let lean = |angle: f64| LoftEnd::Leaning { angle, weight: 1.0 };
    let height = |t: f64| hermite([0.0, 8.0], [8.0 * f64::cos(0.3), 8.0], t);
    let radius = |r: f64, sign: f64| move |t: f64| hermite([r, r], [sign * 8.0 * f64::sin(0.3), 0.0], t);
    let exact = turned(radius(6.0, 1.0), height) - turned(radius(3.0, -1.0), height);
    near(volume_of(&[ring(0.0), ring(8.0)], &ends(lean(0.3), lean(0.0))), exact, 1e-6);
}

/// The first and the second derivative of the skin across the first section, at some places of it.
fn starts(shapes: &Shapes, from: usize) -> Vec<(Vec3, Vec3, Vec3)> {
    let mut result = Vec::new();
    for surface in &shapes.surfaces[from..] {
        if let Surface::Spline(spline) = surface {
            for n in 0..5 {
                let u = 0.1 + 0.2 * f64::from(n);
                let d = spline.derivatives(u, 0.0);
                result.push((spline.point(u, 0.0), d.v, d.vv));
            }
        }
    }
    result
}

#[test]
fn beside_a_cone_and_beside_flat_sides() {
    let mut shapes = Shapes::default();
    // A cone that ends in the section, half angle atan(1/2)
    let cone = made(&mut shapes, &[disc(-4.0, 5.0), disc(0.0, 3.0)], &LoftWays::default());
    let from = shapes.surfaces.len();
    let beside = |bends: bool| LoftEnd::Beside { body: &cone, bends, weight: 1.0 };
    let sections = [disc(0.0, 3.0), disc(8.0, 5.0)];
    let body = made(&mut shapes, &sections, &ends(beside(false), LoftEnd::Free));
    for (point, way, _) in starts(&shapes, from) {
        let out = v(point.x, point.y) / 3.0;
        let along = (Vec3::Z * 2.0 - out) / 5.0_f64.sqrt();
        assert!((way.unit().expect("a way") - along).length() < 1e-6, "{way:?} beside {along:?}");
    }
    // The same as leaning by that angle
    let lean = LoftEnd::Leaning { angle: -(0.5_f64.atan()), weight: 1.0 };
    let own = measure(&shapes, &body).expect("a size").volume;
    near(own, volume_of(&sections, &ends(lean, LoftEnd::Free)), 1e-7);
    // A frustum of a pyramid: the edges of the loft go on along those of the frustum
    let mut shapes = Shapes::default();
    let foot = made(&mut shapes, &[(at(-4.0), vec![square(5.0)]), (at(0.0), vec![square(3.0)])], &LoftWays::default());
    let from = shapes.surfaces.len();
    let beside = LoftEnd::Beside { body: &foot, bends: false, weight: 1.0 };
    made(&mut shapes, &[(at(0.0), vec![square(3.0)]), (at(8.0), vec![square(4.0)])], &ends(beside, LoftEnd::Free));
    for (point, way, _) in starts(&shapes, from) {
        let side = if point.x.abs() > point.y.abs() { v(point.x.signum(), 0.0) } else { v(0.0, point.y.signum()) };
        let normal = (side * 2.0 + Vec3::Z).unit().expect("a normal");
        assert!(way.dot(normal).abs() < 1e-6 * way.length(), "{way:?} leaves the side");
    }
}

#[test]
fn with_the_curvature_of_a_ball() {
    // A slice of a ball of radius 5 between two cuts, and a loft that goes on from it
    let mut shapes = Shapes::default();
    let ball = feature::sphere(&mut shapes, Vec3::ZERO, 5.0).expect("a ball");
    let plane = Frame { origin: Vec3::Z * 3.0, ..Frame::WORLD };
    let below = feature::split(&mut shapes, &ball, feature::Knife::Plane(&plane)).expect("two pieces");
    let below = below.into_iter().find(|part| part.mesh.points.iter().any(|p| p.z < 0.0)).expect("a part");
    for bends in [false, true] {
        let from = shapes.surfaces.len();
        let beside = LoftEnd::Beside { body: &below, bends, weight: 1.0 };
        made(&mut shapes, &[disc(3.0, 4.0), disc(9.0, 3.0)], &ends(beside, LoftEnd::Free));
        for (point, way, bend) in starts(&shapes, from) {
            let normal = point / 5.0;
            assert!(way.dot(normal).abs() < 1e-5 * way.length(), "{way:?} leaves the ball");
            // On the ball every way bends by its square over the radius
            let bent = bend.dot(normal) / way.dot(way);
            assert_eq!((bent + 0.2).abs() < 1e-4, bends, "{bent} instead of -0.2");
        }
    }
}
