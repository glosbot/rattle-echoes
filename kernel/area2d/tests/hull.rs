// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The convex hull and the Minkowski sum of flat areas, against closed formulas and second ways to build them.

use area2d::{Area, BRIDGE, Border, closed, enclosed, hull, join, minkowski};
use geom::{Curve, Segment};
use num::{Fault, Vec2, Vec3};
use std::f64::consts::{PI, TAU};

fn arc(number: u32, x: f64, y: f64, r: f64, from: f64, to: f64) -> (u32, Segment) {
    let frame = geom::Frame::new(Vec3::new(x, y, 0.0), Vec3::Z, Vec3::X).expect("a frame");
    (number, Segment { curve: Curve::Circle { frame, radius: r }, start: from, end: to })
}

fn circle(number: u32, x: f64, y: f64, r: f64) -> (u32, Segment) {
    arc(number, x, y, r, 0.0, TAU)
}

fn line(number: u32, a: (f64, f64), b: (f64, f64)) -> (u32, Segment) {
    let (a, b) = (Vec3::new(a.0, a.1, 0.0), Vec3::new(b.0, b.1, 0.0));
    let direction = (b - a).unit().expect("two points");
    (number, Segment { curve: Curve::Line { origin: a, direction }, start: 0.0, end: (b - a).length() })
}

/// The size of the area inside one border, which has to be counter-clockwise, closed and simple.
fn size(border: &Border) -> f64 {
    assert_eq!(closed(border).expect("closed").len(), border.len());
    let areas = enclosed(border).expect("an area");
    assert_eq!(areas.len(), 1, "one area");
    assert_eq!(areas[0].borders.len(), 1, "no hole");
    areas[0].size
}

fn near(a: f64, b: f64) {
    assert!((a - b).abs() <= 1e-9 * b.abs().max(1.0), "{a} is not {b}");
}

/// The hull of two circles of radii `r` and `s` with their centres `d` apart.
fn two_circles(r: f64, s: f64, d: f64) -> f64 {
    let a = ((r - s) / d).acos();
    r * r * (PI - a) + s * s * a + (r + s) * d * a.sin()
}

#[test]
fn two_circles_of_different_sizes() {
    for (r, s, d, x) in [(10.0, 4.0, 30.0, 0.0), (7.0, 7.0, 12.0, 0.0), (500.0, 1.0, 800.0, 0.0), (3.0, 1.0, 10.0, 1e5)]
    {
        let border = hull(&[circle(1, x, 0.0, r), circle(2, x + d, 0.0, s)], &[]).expect("hull");
        assert_eq!(border.len(), 4, "{border:?}");
        assert_eq!(border.iter().filter(|p| p.0 == BRIDGE).count(), 2);
        near(size(&border), two_circles(r, s, d));
        // The bridges touch: at their ends the way of the line is that of the circle.
        for (number, segment) in &border {
            if *number == BRIDGE {
                let way = segment.end_point() - segment.start_point();
                for (p, c, rad) in [(segment.start_point(), x, r), (segment.end_point(), x + d, s)] {
                    let other = if (p - Vec3::new(c, 0.0, 0.0)).length() < rad + 1e-9 { c } else { x + x + d - c };
                    let out = p - Vec3::new(other, 0.0, 0.0);
                    assert!(way.dot(out).abs() < 1e-7 * way.length() * out.length());
                }
            }
        }
    }
}

#[test]
fn circle_and_point() {
    let (r, d) = (5.0, 13.0f64);
    let border = hull(&[circle(1, 0.0, 0.0, r)], &[Vec2::new(d, 0.0)]).expect("hull");
    let a = (r / d).acos();
    near(size(&border), r * r * (PI - a) + r * d * a.sin());
    assert_eq!(border.len(), 3);
    // A point barely outside.
    let d: f64 = 5.0001;
    let a = (r / d).acos();
    let border = hull(&[circle(1, 0.0, 0.0, r)], &[Vec2::new(d, 0.0)]).expect("hull");
    near(size(&border), r * r * (PI - a) + r * d * a.sin());
}

#[test]
fn one_circle_comes_back() {
    let small = circle(2, 1.0, 1.0, 1.0);
    let big = circle(7, 0.0, 0.0, 9.0);
    let border = hull(&[small.clone(), big.clone()], &[Vec2::new(2.0, 2.0)]).expect("hull");
    assert_eq!(border.len(), 1);
    assert_eq!(border[0], (7, big.1.clone()));
    // Given clockwise, it comes back the other way round.
    let back = hull(&[(7, big.1.reversed())], &[]).expect("hull");
    assert_eq!(back[0], (7, big.1));
    // A circle that touches inside.
    let border = hull(&[circle(1, 0.0, 0.0, 9.0), circle(2, 5.0, 0.0, 4.0)], &[]).expect("hull");
    near(size(&border), 81.0 * PI);
}

#[test]
fn circles_that_touch_and_cross() {
    for d in [2.0, 3.0, 0.5, 1e-3] {
        let border = hull(&[circle(1, 0.0, 0.0, 1.0), circle(2, d, 0.0, 1.0)], &[]).expect("hull");
        near(size(&border), two_circles(1.0, 1.0, d));
    }
}

#[test]
fn lines_and_arcs() {
    // A half circle with its chord: the hull is the shape itself.
    let half = [arc(1, 0.0, 0.0, 4.0, 0.0, PI), line(2, (-4.0, 0.0), (4.0, 0.0))];
    let border = hull(&half, &[]).expect("hull");
    near(size(&border), 8.0 * PI);
    assert_eq!(border.len(), 2);
    assert!(border.iter().any(|p| p.0 == 2), "{border:?}");
    // The same without the chord: a bridge.
    let border = hull(&half[..1], &[]).expect("hull");
    assert!(border.iter().any(|p| p.0 == BRIDGE));
    near(size(&border), 8.0 * PI);
    // An L: its notch is bridged; lines on the hull keep their numbers.
    let corners = [(0.0, 0.0), (6.0, 0.0), (6.0, 2.0), (2.0, 2.0), (2.0, 8.0), (0.0, 8.0)];
    let lines: Vec<(u32, Segment)> = (0..6).map(|i| line(i as u32, corners[i], corners[(i + 1) % 6])).collect();
    let border = hull(&lines, &[]).expect("hull");
    // The L has 24 square millimetres, the bridge over its notch adds a triangle of 12.
    near(size(&border), 36.0);
    let numbers: Vec<u32> = border.iter().map(|p| p.0).collect();
    assert_eq!(numbers.iter().filter(|&&n| n == BRIDGE).count(), 1);
    assert!([0, 1, 4, 5].iter().all(|n| numbers.contains(n)), "{numbers:?}");
}

#[test]
fn a_slot_from_arcs() {
    // Two half circles of radius 3, 10 apart, given apart from each other: two bridges close them to a slot.
    let curves = [arc(1, 0.0, 0.0, 3.0, PI / 2.0, 1.5 * PI), arc(2, 10.0, 0.0, 3.0, -PI / 2.0, PI / 2.0)];
    let border = hull(&curves, &[]).expect("hull");
    near(size(&border), 60.0 + 9.0 * PI);
    assert_eq!(border.len(), 4);
    // Four circles at the corners of a rectangle: a rounded rectangle.
    let four = [(0.0, 0.0), (20.0, 0.0), (20.0, 10.0), (0.0, 10.0)];
    let circles: Vec<(u32, Segment)> = (0..4).map(|i| circle(i as u32, four[i].0, four[i].1, 2.0)).collect();
    let border = hull(&circles, &[]).expect("hull");
    near(size(&border), 200.0 + 2.0 * 2.0 * 30.0 + 4.0 * PI);
    assert_eq!(border.len(), 8);
}

#[test]
fn ellipses_and_a_spline() {
    let ellipse = |number: u32, x: f64, a: f64, b: f64| {
        let frame = geom::Frame::new(Vec3::new(x, 0.0, 0.0), Vec3::Z, Vec3::X).expect("a frame");
        (number, Segment { curve: Curve::Ellipse { frame, major: a, minor: b }, start: 0.0, end: TAU })
    };
    let border = hull(&[ellipse(1, 0.0, 5.0, 2.0)], &[]).expect("hull");
    near(size(&border), 10.0 * PI);
    // Two equal ellipses side by side: the ellipse and the parallelogram between them.
    let border = hull(&[ellipse(1, 0.0, 5.0, 2.0), ellipse(2, 20.0, 5.0, 2.0)], &[]).expect("hull");
    near(size(&border), 10.0 * PI + 20.0 * 4.0);
    // A spline with a dent: a parabola arc y = x(x-4)^2 like shape with inflections, bridged over its dent.
    let points = [(0.0, 0.0), (1.0, 6.0), (3.0, -4.0), (5.0, 6.0), (6.0, 0.0)].map(|(x, y)| Vec3::new(x, y, 0.0));
    let spline = geom::Spline {
        degree: 3,
        knots: vec![0.0, 0.0, 0.0, 0.0, 0.5, 1.0, 1.0, 1.0, 1.0],
        points: points.to_vec(),
        weights: Vec::new(),
    };
    let curve = Curve::Spline(std::sync::Arc::new(spline));
    let segment = Segment { curve: curve.clone(), start: 0.0, end: 1.0 };
    let border = hull(&[(3, segment.clone())], &[]).expect("hull");
    let total = size(&border);
    // Nothing of the spline lies outside.
    for i in 0..=2000 {
        let p = curve.point(i as f64 / 2000.0);
        for (_, s) in &border {
            for k in 0..=20 {
                let t = s.start + (s.end - s.start) * k as f64 / 20.0;
                let [q, v, _] = s.curve.derivatives(t);
                let way = if s.end > s.start { v } else { -v };
                let way = way.unit().expect("direction");
                let out = Vec3::new(way.y, -way.x, 0.0);
                assert!((p - q).dot(out) < 1e-6);
            }
        }
    }
    assert!(total > 0.0);
}

#[test]
fn refused_input() {
    let fails = |curves: &[(u32, Segment)], points: &[Vec2]| {
        let error = hull(curves, points).expect_err("refused");
        assert_eq!(error.fault, Fault::Refused, "{}", error.text);
    };
    fails(&[], &[]);
    fails(&[], &[Vec2::new(1.0, 1.0); 3]);
    fails(&[], &[Vec2::new(0.0, 0.0), Vec2::new(1.0, 1.0), Vec2::new(2.0, 2.0)]);
    fails(&[line(1, (0.0, 0.0), (5.0, 0.0))], &[Vec2::new(10.0, 0.0)]);
    fails(&[], &[Vec2::new(f64::NAN, 0.0)]);
    let lifted = circle(1, 0.0, 0.0, 1.0).1.moved(&num::Matrix {
        origin: Vec3::new(0.0, 0.0, 1.0),
        ..num::Matrix { x: Vec3::X, y: Vec3::Y, z: Vec3::Z, origin: Vec3::ZERO }
    });
    fails(&[(1, lifted.expect("moved"))], &[]);
}

#[test]
fn many_shapes_far_and_tiny() {
    // Tiny circle beside a huge one.
    let border = hull(&[circle(1, 0.0, 0.0, 1000.0), circle(2, 1000.5, 0.0, 1.0)], &[]).expect("hull");
    near(size(&border), two_circles(1000.0, 1.0, 1000.5));
    let border = hull(&[circle(1, 2e4, -3e4, 0.01), circle(2, 2e4 + 0.03, -3e4, 0.005)], &[]).expect("hull");
    assert!((size(&border) - two_circles(0.01, 0.005, 0.03)).abs() < 1e-9);
}

#[test]
fn random_circles_and_lines_keep_everything_inside() {
    let mut seed = 0x2545_f491_4f6c_dd1du64;
    let mut random = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed >> 11) as f64 / (1u64 << 53) as f64
    };
    for round in 0..600 {
        let mut curves = Vec::new();
        for i in 0..2 + round % 4 {
            let (x, y, r) = (random() * 40.0, random() * 30.0, 0.1 + random() * 8.0);
            let from = random() * TAU;
            curves.push(match round % 5 {
                3 => {
                    let frame = geom::Frame::new(Vec3::new(x, y, 0.0), Vec3::Z, Vec3::new(from.cos(), from.sin(), 0.0))
                        .expect("a frame");
                    let ellipse = Curve::Ellipse { frame, major: r + 1.0, minor: r / 3.0 + 0.1 };
                    let end = if i % 2 == 0 { from + TAU } else { from + 0.5 + random() * 5.0 };
                    (i as u32, Segment { curve: ellipse, start: from, end })
                }
                4 => {
                    let mut near =
                        |k: f64| Vec3::new(x + k * 2.0 + random() * r - r / 2.0, y + random() * r * 2.0 - r, 0.0);
                    let points = vec![near(0.0), near(1.0), near(2.0), near(3.0), near(4.0), near(5.0)];
                    let knots = vec![0.0, 0.0, 0.0, 0.0, 0.3, 0.6, 1.0, 1.0, 1.0, 1.0];
                    let spline = geom::Spline { degree: 3, knots, points, weights: Vec::new() };
                    (i as u32, Segment { curve: Curve::Spline(std::sync::Arc::new(spline)), start: 0.0, end: 1.0 })
                }
                0 => circle(i as u32, x, y, r),
                1 => arc(i as u32, x, y, r, from, from + random() * 6.0),
                _ => {
                    if i % 2 == 0 {
                        arc(i as u32, x, y, r, from, from - random() * 3.0)
                    } else {
                        line(i as u32, (x, y), (random() * 40.0, random() * 30.0))
                    }
                }
            });
        }
        let border = hull(&curves, &[]).unwrap_or_else(|e| panic!("round {round}: {} {curves:?}", e.text));
        let total = size(&border);
        // At least as large as the hull of points on the curves, and no larger than by the sagitta.
        let mut points = Vec::new();
        for (_, s) in &curves {
            for k in 0..=1000 {
                let p = s.curve.point(s.start + (s.end - s.start) * k as f64 / 1000.0);
                points.push((p.x, p.y));
            }
        }
        let sampled = hull_area(points);
        if !(total >= sampled - 1e-9 && total - sampled < 0.01) {
            for (n, s) in &border {
                eprintln!("  {n} {:?} {:?} {} {}", s.start_point(), s.end_point(), s.start, s.end);
            }
            panic!("round {round}: {total} {sampled}");
        }
    }
}

fn hull_area(mut points: Vec<(f64, f64)>) -> f64 {
    points.sort_by(|a, b| a.partial_cmp(b).expect("numbers"));
    let turn = |a: (f64, f64), b: (f64, f64), c: (f64, f64)| (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0);
    let half = |order: Vec<(f64, f64)>| {
        let mut ring: Vec<(f64, f64)> = Vec::new();
        for p in order {
            while ring.len() >= 2 && turn(ring[ring.len() - 2], ring[ring.len() - 1], p) <= 0.0 {
                ring.pop();
            }
            ring.push(p);
        }
        ring.pop();
        ring
    };
    let mut ring = half(points.clone());
    ring.extend(half(points.into_iter().rev().collect()));
    (0..ring.len()).map(|i| turn((0.0, 0.0), ring[i], ring[(i + 1) % ring.len()])).sum::<f64>() / 2.0
}

fn polygon(number: u32, corners: &[(f64, f64)]) -> Border {
    (0..corners.len()).map(|i| line(number, corners[i], corners[(i + 1) % corners.len()])).collect()
}

fn square(x: f64, y: f64, w: f64, h: f64) -> Border {
    polygon(1, &[(x, y), (x + w, y), (x + w, y + h), (x, y + h)])
}

fn disc(x: f64, y: f64, r: f64) -> Border {
    vec![circle(2, x, y, r)]
}

fn reversed(border: &Border) -> Border {
    border.iter().rev().map(|(n, s)| (*n, s.reversed())).collect()
}

fn total(areas: &[Area]) -> f64 {
    areas.iter().map(|a| a.size).sum()
}

fn holes(areas: &[Area]) -> usize {
    areas.iter().map(|a| a.borders.len() - 1).sum()
}

fn close(a: f64, b: f64, limit: f64) {
    assert!((a - b).abs() <= limit, "{a} is not {b}");
}

#[test]
fn convex_sums() {
    let sum = minkowski(&[square(0.0, 0.0, 10.0, 6.0)], &[square(1.0, 1.0, 3.0, 2.0)]).expect("sum");
    assert_eq!(sum.len(), 1);
    close(sum[0].size, 13.0 * 8.0, 1e-9);
    let sum = minkowski(&[disc(0.0, 0.0, 5.0)], &[disc(20.0, 3.0, 2.0)]).expect("sum");
    close(total(&sum), 49.0 * PI, 1e-9);
    assert!(sum[0].borders[0].iter().all(|p| matches!(p.1.curve, Curve::Circle { .. })));
    let sum = minkowski(&[square(0.0, 0.0, 10.0, 10.0)], &[disc(0.0, 0.0, 2.0)]).expect("sum");
    close(total(&sum), 100.0 + 80.0 + 4.0 * PI, 1e-9);
    // A triangle and a square, against the hull of all sums of their corners.
    let triangle = polygon(3, &[(0.0, 0.0), (7.0, 1.0), (2.0, 5.0)]);
    let sum = minkowski(&[triangle.clone()], &[square(0.0, 0.0, 2.0, 2.0)]).expect("sum");
    let mut points = Vec::new();
    for (x, y) in [(0.0, 0.0), (7.0, 1.0), (2.0, 5.0)] {
        for (u, v) in [(0.0, 0.0), (2.0, 0.0), (2.0, 2.0), (0.0, 2.0)] {
            points.push(Vec2::new(x + u, y + v));
        }
    }
    close(total(&sum), size(&hull(&[], &points).expect("hull")), 1e-9);
}

/// Both borders in triangles, the sum of each pair as the hull of the sums of their corners, all joined.
fn second_way(a: &[(f64, f64)], triangles_a: &[[usize; 3]], b: &[(f64, f64)], triangles_b: &[[usize; 3]]) -> f64 {
    let mut borders = Vec::new();
    for x in triangles_a {
        for y in triangles_b {
            let points: Vec<Vec2> =
                x.iter().flat_map(|&i| y.iter().map(move |&j| Vec2::new(a[i].0 + b[j].0, a[i].1 + b[j].1))).collect();
            borders.push(hull(&[], &points).unwrap_or_else(|e| panic!("hull: {} {points:?}", e.text)));
        }
    }
    total(&join(&borders).expect("join"))
}

#[test]
fn polygons_that_are_not_convex() {
    // An L and a triangle, and two Ls.
    let l = [(0.0, 0.0), (8.0, 0.0), (8.0, 3.0), (3.0, 3.0), (3.0, 9.0), (0.0, 9.0)];
    let parts = [[0, 1, 2], [0, 2, 3], [0, 3, 4], [0, 4, 5]];
    let t = [(0.0, 0.0), (2.0, 0.5), (1.0, 2.0)];
    let one = [[0, 1, 2]];
    let sum = minkowski(&[polygon(1, &l)], &[polygon(2, &t)]).expect("sum");
    close(total(&sum), second_way(&l, &parts, &t, &one), 1e-9);
    let small: Vec<(f64, f64)> = l.iter().map(|p| (p.0 / 4.0, p.1 / 3.0)).collect();
    let sum = minkowski(&[polygon(1, &l)], &[polygon(2, &small)]).expect("sum");
    close(total(&sum), second_way(&l, &parts, &small, &parts), 1e-9);
    // A comb whose slots the other shape closes to holes.
    let c = [(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0), (0.0, 6.0), (8.0, 6.0), (8.0, 4.0), (0.0, 4.0)];
    let c_parts = [[0, 1, 6], [0, 6, 7], [1, 2, 5], [1, 5, 6], [2, 3, 4], [2, 4, 5]];
    for height in [0.9, 2.0, 2.1] {
        let bar = [(-3.0, 0.0), (0.0, 0.0), (0.0, height), (-0.5, height), (-0.5, 0.5), (-3.0, 0.5)];
        let bar_parts = [[0, 1, 4], [0, 4, 5], [1, 2, 3], [1, 3, 4]];
        let sum = minkowski(&[polygon(1, &c)], &[polygon(2, &bar)]).expect("sum");
        close(total(&sum), second_way(&c, &c_parts, &bar, &bar_parts), 1e-9);
    }
}

#[test]
fn holes_stay_or_close() {
    let ring = [disc(0.0, 0.0, 10.0), reversed(&disc(0.0, 0.0, 6.0))];
    for r in [1.0, 5.0, 5.999, 6.0, 7.0] {
        let sum = minkowski(&ring, &[disc(0.0, 0.0, r)]).expect("sum");
        let inner: f64 = f64::max(6.0 - r, 0.0);
        close(total(&sum), PI * ((10.0 + r).powi(2) - inner.powi(2)), 1e-7);
        assert_eq!(holes(&sum), usize::from(r < 6.0), "r {r}");
    }
    let frame = [square(0.0, 0.0, 20.0, 20.0), reversed(&square(5.0, 5.0, 10.0, 10.0))];
    for (t, expected) in [(2.0, 22.0 * 22.0 - 64.0), (10.0, 900.0), (12.0, 32.0 * 32.0)] {
        let sum = minkowski(&frame, &[square(0.0, 0.0, t, t)]).expect("sum");
        close(total(&sum), expected, 1e-9);
    }
    // The hole in the second area, and both with holes.
    let sum = minkowski(&[square(0.0, 0.0, 2.0, 2.0)], &frame).expect("sum");
    close(total(&sum), 22.0 * 22.0 - 64.0, 1e-9);
    let sum = minkowski(&frame, &frame).expect("sum");
    close(total(&sum), 40.0 * 40.0, 1e-9);
    // Two areas in one list, and they grow into one.
    let two = [square(0.0, 0.0, 1.0, 1.0), square(5.0, 0.0, 1.0, 1.0)];
    let sum = minkowski(&two, &[square(0.0, 0.0, 1.0, 1.0)]).expect("sum");
    assert_eq!(sum.len(), 2);
    let sum = minkowski(&two, &[square(0.0, 0.0, 4.0, 1.0)]).expect("sum");
    assert_eq!(sum.len(), 1);
}

#[test]
fn concave_arcs() {
    // A square with a half circle cut out of its upper side, and a disc: the notch gets narrower.
    let notch = vec![
        line(1, (0.0, 0.0), (20.0, 0.0)),
        line(1, (20.0, 0.0), (20.0, 10.0)),
        line(1, (20.0, 10.0), (16.0, 10.0)),
        arc(1, 10.0, 10.0, 6.0, 0.0, -PI),
        line(1, (4.0, 10.0), (0.0, 10.0)),
        line(1, (0.0, 10.0), (0.0, 0.0)),
    ];
    let sum = minkowski(&[notch], &[disc(0.0, 0.0, 2.0)]).expect("sum");
    // The rectangle grown by 2 has 320 + 4 pi. It loses what of the notch stays free: a half disc of radius 4 below the
    // line y = 10, and above it the strip from x = 4 to 16 up to y = 12 without two quarter discs of radius 2.
    close(total(&sum), 296.0 - 2.0 * PI, 1e-7);
}

#[test]
fn ellipses_and_splines() {
    let ellipse = |x: f64, a: f64, b: f64| {
        let frame = geom::Frame::new(Vec3::new(x, 0.0, 0.0), Vec3::Z, Vec3::X).expect("a frame");
        vec![(4, Segment { curve: Curve::Ellipse { frame, major: a, minor: b }, start: 0.0, end: TAU })]
    };
    // Convex: the area from the support function h(x) as half the integral of h^2 - h'^2.
    let area = |h: &dyn Fn(f64) -> f64| {
        let n = 20000;
        (0..n)
            .map(|i| {
                let t = TAU * i as f64 / n as f64;
                let slope = (h(t + 1e-5) - h(t - 1e-5)) / 2e-5;
                (h(t) * h(t) - slope * slope) / 2.0 * TAU / n as f64
            })
            .sum::<f64>()
    };
    let support = |a: f64, b: f64| move |t: f64| ((a * t.cos()).powi(2) + (b * t.sin()).powi(2)).sqrt();
    let (e, f) = (support(8.0, 3.0), support(2.0, 5.0));
    let sum = minkowski(&[ellipse(0.0, 8.0, 3.0)], &[disc(0.0, 0.0, 2.0)]).expect("sum");
    close(total(&sum), area(&|t| e(t) + 2.0), 1e-5);
    let turned = geom::Frame::new(Vec3::ZERO, Vec3::Z, Vec3::Y).expect("a frame");
    let other =
        vec![(5, Segment { curve: Curve::Ellipse { frame: turned, major: 5.0, minor: 2.0 }, start: 0.0, end: TAU })];
    let sum = minkowski(&[ellipse(1.0, 8.0, 3.0)], &[other]).expect("sum");
    close(total(&sum), area(&|t| e(t) + f(t)), 1e-5);
    // An ellipse and a square: lines move, the ellipse is moved in four pieces.
    let sum = minkowski(&[ellipse(0.0, 8.0, 3.0)], &[square(0.0, 0.0, 2.0, 2.0)]).expect("sum");
    close(total(&sum), PI * 24.0 + 4.0 + 2.0 * 16.0 + 2.0 * 6.0, 1e-7);
    // A spline with inflections and a disc: every point of the border is the radius away from the curve.
    let points = [(0.0, 0.0), (10.0, 8.0), (20.0, -6.0), (30.0, 0.0)].map(|(x, y)| Vec3::new(x, y, 0.0));
    let spline = geom::Spline {
        degree: 3,
        knots: vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0],
        points: points.to_vec(),
        weights: Vec::new(),
    };
    let curve = Curve::Spline(std::sync::Arc::new(spline));
    let shape = vec![
        (6, Segment { curve: curve.clone(), start: 0.0, end: 1.0 }),
        line(1, (30.0, 0.0), (30.0, 15.0)),
        line(1, (30.0, 15.0), (0.0, 15.0)),
        line(1, (0.0, 15.0), (0.0, 0.0)),
    ];
    let r = 1.5;
    let sum = minkowski(&[shape.clone()], &[disc(0.0, 0.0, r)]).expect("sum");
    assert_eq!(sum.len(), 1);
    for (_, s) in &sum[0].borders[0] {
        for k in 0..=20 {
            let p = s.curve.point(s.start + (s.end - s.start) * k as f64 / 20.0);
            let near =
                shape.iter().map(|(_, c)| (c.curve.point(c.nearest(p)) - p).length()).fold(f64::INFINITY, f64::min);
            assert!((near - r).abs() < 2e-7, "{p:?}: {near}");
        }
    }
    // And a polygon.
    let sum = minkowski(&[shape], &[square(0.0, 0.0, 1.0, 1.0)]).expect("sum");
    assert_eq!(sum.len(), 1);
}

#[test]
fn far_tiny_and_refused() {
    let sum = minkowski(&[square(1e5, -2e5, 10.0, 10.0)], &[disc(3e5, 1e5, 1.0)]).expect("sum");
    close(total(&sum), 100.0 + 40.0 + PI, 1e-6);
    let sum = minkowski(&[square(0.0, 0.0, 1000.0, 1000.0)], &[disc(0.0, 0.0, 0.001)]).expect("sum");
    close(total(&sum), 1e6 + 4.0 + PI * 1e-6, 1e-6);
    let error = minkowski(&[], &[disc(0.0, 0.0, 1.0)]).expect_err("nothing");
    assert_eq!(error.fault, Fault::Refused, "{}", error.text);
    let error = minkowski(&[disc(0.0, 0.0, 1.0)], &[vec![line(1, (0.0, 0.0), (1.0, 0.0))]]).expect_err("no inside");
    assert_eq!(error.fault, Fault::Refused, "{}", error.text);
}

struct Random(u64);

impl Random {
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }

    /// A star around the origin: corners and the triangles from the middle.
    fn star(&mut self, size: f64, grid: bool) -> (Vec<(f64, f64)>, Vec<[usize; 3]>) {
        let n = 5 + (self.next() * 6.0) as usize;
        let mut corners: Vec<(f64, f64)> = (0..n)
            .map(|i| {
                let angle = TAU * (i as f64 + 0.8 * self.next()) / n as f64;
                let r = size * (0.3 + self.next());
                let (x, y) = (r * angle.cos(), r * angle.sin());
                // On a grid many sides are parallel and corners meet.
                if grid { (x.round(), y.round()) } else { (x, y) }
            })
            .collect();
        corners.push((0.0, 0.0));
        let triangles = (0..n).map(|i| [n, i, (i + 1) % n]).collect();
        (corners, triangles)
    }
}

#[test]
fn random_stars_against_the_second_way() {
    let mut random = Random(0x9e37_79b9_7f4a_7c15);
    for round in 0..150 {
        let grid = round % 2 == 1;
        let (a, ta) = random.star(8.0, grid);
        let (b, tb) = random.star(3.0, grid);
        // On a grid a star can fold over; then its triangles no longer make it, and it is left out.
        let folded = |c: &[(f64, f64)]| {
            let n = c.len() - 1;
            (0..n).any(|i| c[i].0 * c[(i + 1) % n].1 - c[i].1 * c[(i + 1) % n].0 <= 0.0)
        };
        if folded(&a) || folded(&b) {
            continue;
        }
        let shape = |c: &[(f64, f64)]| polygon(1, &c[..c.len() - 1]);
        let (pa, pb) = (shape(&a), shape(&b));
        let sum = minkowski(&[pa], &[pb]).unwrap_or_else(|e| panic!("round {round}: {} {a:?} {b:?}", e.text));
        let other = second_way(&a, &ta, &b, &tb);
        assert!((total(&sum) - other).abs() < 1e-7, "round {round}: {} {other} {a:?} {b:?}", total(&sum));
    }
}

#[test]
fn a_minus_zero_is_a_zero() {
    let points = [(0.0, -2.0), (2.0, -2.0), (4.0, 0.0), (2.0, 2.0), (0.0, 2.0), (-0.0, 0.0), (0.0, 0.0)];
    let border = hull(&[], &points.map(|(x, y)| Vec2::new(x, y))).expect("hull");
    close(size(&border), 12.0, 1e-12);
}

/// A disc (side 0) or a square of one side, with its lower corner or centre at a place.
#[derive(Clone, Copy, Debug)]
struct Blob {
    x: f64,
    y: f64,
    r: f64,
    side: f64,
}

impl Blob {
    fn border(&self) -> Border {
        if self.side > 0.0 { square(self.x, self.y, self.side, self.side) } else { disc(self.x, self.y, self.r) }
    }

    /// The sum of two, built without the Minkowski sum: a disc, a square, or the hull of four discs.
    fn plus(&self, other: &Blob) -> Border {
        let (x, y) = (self.x + other.x, self.y + other.y);
        let (r, s) = (self.r + other.r, self.side + other.side);
        match (self.side > 0.0, other.side > 0.0) {
            (false, false) => disc(x, y, r),
            (true, true) => square(x, y, s, s),
            _ => {
                let corners = [(0.0, 0.0), (s, 0.0), (s, s), (0.0, s)];
                let circles: Vec<(u32, Segment)> = corners.iter().map(|c| circle(2, x + c.0, y + c.1, r)).collect();
                hull(&circles, &[]).expect("a rounded square")
            }
        }
    }
}

#[test]
fn random_unions_of_discs_and_squares() {
    let mut random = Random(0x1234_5678_9abc_def1);
    for round in 0..60 {
        let mut make = |count: usize, spread: f64, size: f64| -> Vec<Blob> {
            (0..count)
                .map(|_| {
                    let (x, y) = (random.next() * spread, random.next() * spread);
                    let r = size * (0.3 + random.next());
                    if random.next() < 0.4 { Blob { x, y, r: 0.0, side: r } } else { Blob { x, y, r, side: 0.0 } }
                })
                .collect()
        };
        let a = make(2 + round % 6, 20.0, 4.0);
        let b = make(1 + round % 3, 6.0, 1.5);
        let borders = |list: &[Blob]| {
            let loops: Vec<Border> = list.iter().map(Blob::border).collect();
            join(&loops).expect("union").into_iter().flat_map(|area| area.borders).collect::<Vec<Border>>()
        };
        let sum =
            minkowski(&borders(&a), &borders(&b)).unwrap_or_else(|e| panic!("round {round}: {} {a:?} {b:?}", e.text));
        let mut pairs = Vec::new();
        for x in &a {
            pairs.extend(b.iter().map(|y| x.plus(y)));
        }
        let other = join(&pairs).expect("union");
        assert!(
            (total(&sum) - total(&other)).abs() < 1e-7,
            "round {round}: {} {} {a:?} {b:?}",
            total(&sum),
            total(&other)
        );
        assert_eq!((sum.len(), holes(&sum)), (other.len(), holes(&other)), "round {round}: {a:?} {b:?}");
    }
}

#[test]
fn an_elliptic_hole_and_a_disc_larger_than_its_sharpest_bend() {
    // The ends of an ellipse 8 by 3 bend with a radius of 1.125: beyond it the moved border folds over itself.
    let frame = geom::Frame::new(Vec3::ZERO, Vec3::Z, Vec3::X).expect("a frame");
    let curve = Curve::Ellipse { frame, major: 8.0, minor: 3.0 };
    let hole = vec![(4, Segment { curve: curve.clone(), start: TAU, end: 0.0 })];
    let shape = [square(-12.0, -8.0, 24.0, 16.0), hole];
    for r in [0.5, 2.0, 2.9] {
        let sum = minkowski(&shape, &[disc(0.0, 0.0, r)]).unwrap_or_else(|e| panic!("r {r}: {}", e.text));
        assert_eq!((sum.len(), holes(&sum)), (1, 1), "r {r}");
        // Every point of the hole's border is the radius away from the ellipse, inside it.
        for (_, s) in &sum[0].borders[1] {
            for k in 0..=20 {
                let p = s.curve.point(s.start + (s.end - s.start) * k as f64 / 20.0);
                let near = (curve.point(curve.nearest(p)) - p).length();
                assert!((near - r).abs() < 3e-7, "r {r}: {p:?} {near}");
            }
        }
    }
    let sum = minkowski(&shape, &[disc(0.0, 0.0, 3.1)]).expect("sum");
    assert_eq!(holes(&sum), 0);
    close(total(&sum), (24.0 + 6.2) * (16.0 + 6.2) - (4.0 - PI) * 3.1 * 3.1, 1e-6);
}
