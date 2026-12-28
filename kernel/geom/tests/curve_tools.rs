// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The tools for every curve, against formulas and against a second way to the same number.

use geom::curve_tools::{Extend, Shape, near};
use geom::{Curve, Frame, Segment, Spline, SplineSurface, Surface};
use num::Vec3;
use std::f64::consts::{FRAC_PI_2, PI, TAU};
use std::sync::Arc;

fn close(a: f64, b: f64, by: f64) {
    assert!((a - b).abs() <= by, "{a} is not {b}, they are {:e} apart", a - b);
}

fn same(a: Vec3, b: Vec3, by: f64) {
    assert!((a - b).length() <= by, "{a:?} is not {b:?}");
}

fn v(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

fn at(x: f64, y: f64, z: f64) -> Frame {
    Frame { origin: v(x, y, z), ..Frame::WORLD }
}

fn whole(spline: Spline) -> Segment {
    let (start, end) = spline.domain();
    Segment { curve: Curve::Spline(Arc::new(spline)), start, end }
}

fn spline_of(segment: &Segment) -> &Spline {
    let Curve::Spline(spline) = &segment.curve else { panic!("no spline: {segment:?}") };
    spline
}

fn circle(radius: f64, from: f64, to: f64) -> Segment {
    Segment { curve: Curve::Circle { frame: Frame::WORLD, radius }, start: from, end: to }
}

fn line(a: Vec3, b: Vec3) -> Segment {
    Segment { curve: Curve::Line { origin: a, direction: (b - a).unit().unwrap() }, start: 0.0, end: (b - a).length() }
}

/// A cubic with some knots, bent in space.
fn wave() -> Spline {
    let points: Vec<Vec3> =
        (0..12).map(|i| v(4.0 * i as f64, 5.0 * (i as f64 * 1.1).sin(), 2.0 * (i as f64 * 0.7).cos())).collect();
    Spline::through(&points, None, None).unwrap()
}

#[test]
fn knots_that_were_put_in_come_out_again() {
    let old = wave();
    let more = old.with_knot(7.3, 2).with_knot(20.0, 1).with_knot(21.0, 3);
    let back = more.without_knots(1e-9).unwrap();
    assert_eq!(back.knots, old.knots);
    for (a, b) in back.points.iter().zip(&old.points) {
        same(*a, *b, 1e-9);
    }
    let one = more.without_knot(21.0, 3, 1e-9).unwrap();
    assert_eq!(one.points.len(), old.points.len() + 3);
    assert!(more.without_knot(21.0, 4, 1e-9).is_err());
    let inner = old.knots[5];
    assert!(old.without_knot(inner, 1, 1e-9).is_err());
    assert!(old.without_knot(inner, 1, 50.0).is_ok());
    // With weights, far from the origin
    let ring = whole(circle(10.0, 0.0, PI).to_spline().with_knot(0.4, 1).with_knot(2.0, 2));
    let far = ring.moved(&num::Matrix { origin: v(1e4, -2e4, 3e4), ..num::Matrix::IDENTITY }).unwrap();
    assert_eq!(spline_of(&far).without_knots(1e-8).unwrap().points.len(), 5);
}

#[test]
fn what_leaves_a_knot_out_stays_within_the_tolerance() {
    let points: Vec<Vec3> = (0..=400).map(|i| i as f64 * 0.05).map(|t| v(10.0 * t.cos(), 10.0 * t.sin(), t)).collect();
    let old = Spline::through(&points, None, None).unwrap();
    let mut last = old.points.len();
    for tolerance in [1e-5, 1e-3, 1e-1] {
        let new = old.simpler(tolerance).unwrap();
        assert!(new.points.len() < last, "{} points at {tolerance}", new.points.len());
        last = new.points.len();
        assert!(old.most_apart(&new).unwrap() <= tolerance);
        for i in 0..=2000 {
            let t = old.domain().1 * i as f64 / 2000.0;
            assert!((old.point(t) - new.point(t)).length() <= tolerance);
        }
        same(old.point(0.0), new.point(0.0), 1e-12);
    }
    assert!(last < 40, "{last} points are left");
}

#[test]
fn a_lower_degree() {
    let old = wave();
    let back = old.raised(6).lowered(3, 1e-9).unwrap();
    assert_eq!((back.degree, back.points.len()), (3, old.points.len()));
    assert!(old.most_apart(&back).unwrap() < 1e-9);
    let lines = old.lowered(1, 0.01).unwrap();
    assert_eq!(lines.degree, 1);
    assert!(old.most_apart(&lines).unwrap() <= 0.01);
    for (a, b) in lines.points.iter().zip(&lines.knots[1..]) {
        same(old.point(*b), *a, 1e-9);
    }
    // With weights: an arc of degree 5 and back
    let arc = circle(10.0, 0.0, 2.0).to_spline();
    let back = arc.raised(5).lowered(2, 1e-9).unwrap();
    assert_eq!(back.points.len(), arc.points.len());
    assert!(old.lowered(4, 1e-3).is_err() && old.lowered(0, 1e-3).is_err() && old.lowered(2, 0.0).is_err());
}

#[test]
fn surfaces_lose_knots_and_degrees_too() {
    let curves: Vec<Spline> = (0..6)
        .map(|k| {
            let turn = k as f64 * 0.8;
            let points: Vec<Vec3> =
                (0..8).map(|i| v(3.0 * i as f64, 5.0 * k as f64, (i as f64 + turn).sin())).collect();
            Spline::through(&points, None, None).unwrap()
        })
        .collect();
    let old = SplineSurface::through(&curves, false, None, None).unwrap();
    let more = old.with_knot_u(0.33, 1).with_knot_v(0.71, 2).raised(4, 5);
    let back = more.lowered(3, 3, 1e-8).unwrap().without_knots(1e-8).unwrap();
    // The added knot is gone. Not always equal: old knots very close together can go as well
    assert!(back.count_u() <= old.count_u() && back.count_v() == old.count_v());
    let least = old.without_knots(1e-8).unwrap();
    assert!(least.count_u() <= old.count_u());
    let rough = old.simpler(0.05).unwrap();
    assert!(rough.points.len() < old.points.len());
    for i in 0..=400 {
        let (u, w) = ((i % 20) as f64 / 20.0, (i / 20) as f64 / 20.0);
        same(back.point(u, w), old.point(u, w), 1e-7);
        same(rough.point(u, w), old.point(u, w), 0.05);
    }
    let patches = old.beziers().unwrap();
    assert!(patches.iter().flatten().all(|patch| patch.points.len() == 16));
    let again = SplineSurface::from_beziers(&patches).unwrap();
    assert!(again.points.len() <= old.points.len());
    same(again.point(0.4, 0.6), old.point(0.4, 0.6), 1e-9);
    let window = [0.0, 3.0, 0.0, 2.0];
    let ball = Surface::Sphere { frame: Frame::WORLD, radius: 5.0 };
    let half = SplineSurface::revolved(&circle(5.0, 0.0, 1.0).to_spline(), &at(0.0, 0.0, 0.0), window[0], window[1]);
    let round = SplineSurface::from_beziers(&half.beziers().unwrap()).unwrap();
    assert_eq!(round.points.len(), half.points.len());
    assert!(ball.nearest(v(0.0, 0.0, 9.0)).distance == 4.0);
}

#[test]
fn pieces_and_back() {
    let old = wave();
    let pieces = old.beziers().unwrap();
    assert!(pieces.len() == 11 && pieces.iter().all(|piece| piece.points.len() == 4));
    let back = Spline::from_beziers(&pieces).unwrap();
    assert_eq!(back.knots, old.knots);
    assert!(Spline::from_beziers(&[pieces[0].clone(), pieces[2].clone()]).is_err());
    assert!(Spline::from_beziers(&[]).is_err());
    let corner = Spline {
        degree: 1,
        knots: vec![0.0, 0.0, 1.0, 2.0, 2.0],
        points: vec![v(0.0, 0.0, 0.0), v(1.0, 0.0, 0.0), v(1.0, 1.0, 0.0)],
        weights: vec![],
    };
    assert_eq!(corner.smooth_pieces(0.1).unwrap().len(), 2);
    assert_eq!(old.smooth_pieces(0.1).unwrap().len(), 1);
}

#[test]
fn several_curves_into_one() {
    let (a, b) = (v(10.0, -7.0, 0.0), v(10.0, 0.0, 0.0));
    // The second one is turned around, and so is the first
    let pieces = [line(b, a), circle(10.0, FRAC_PI_2, 0.0), line(v(0.0, 10.0, 0.0), v(-5.0, 10.0, 0.0))];
    let one = Spline::joined(&pieces, 1e-9).unwrap();
    let long = whole(one.clone()).length();
    close(long, 12.0 + 5.0 * PI, 1e-9);
    same(one.point(one.domain().0), a, 1e-12);
    for i in 0..=300 {
        let (low, high) = one.domain();
        let p = one.point(low + (high - low) * i as f64 / 300.0);
        let off = pieces.iter().map(|s| (s.curve.point(s.nearest(p)) - p).length()).fold(f64::INFINITY, f64::min);
        assert!(off < 1e-12);
    }
    // Pieces of one spline become that spline again
    let old = whole(wave());
    let parts = old.split(&[5.0, 22.0]).unwrap();
    assert_eq!(Spline::joined(&parts, 1e-9).unwrap().points.len(), wave().points.len());
    let gap = [line(a, b), line(v(10.0, 0.01, 0.0), v(3.0, 3.0, 3.0))];
    assert!(Spline::joined(&gap, 1e-3).is_err() && Spline::joined(&gap, 0.02).is_ok());
    assert!(Spline::joined(&[], 1.0).is_err());
}

#[test]
fn longer_curves() {
    let arc = circle(10.0, 0.0, 1.0);
    let more = arc.extended(true, 5.0, Extend::Natural).unwrap();
    assert_eq!((more.curve.clone(), more.start), (arc.curve.clone(), 0.0));
    close(more.end, 1.5, 1e-14);
    close(arc.extended(false, 5.0, Extend::Natural).unwrap().start, -0.5, 1e-14);
    let straight = arc.extended(true, 5.0, Extend::Straight).unwrap();
    same(straight.end_point(), arc.end_point() + arc.curve.tangent(1.0).unwrap() * 5.0, 1e-12);
    close(straight.length(), 15.0, 1e-9);
    let oval = Segment { curve: Curve::Ellipse { frame: Frame::WORLD, major: 10.0, minor: 4.0 }, start: 0.0, end: 1.0 };
    let round = oval.extension(true, 3.0, Extend::Round).unwrap();
    let Curve::Circle { radius, .. } = round.curve else { panic!("not round") };
    close(radius, 1.0 / oval.curve.bend(1.0).unwrap().curvature, 1e-9);
    let far = oval.extended(true, 100.0, Extend::Natural).unwrap();
    close(far.length() - oval.length(), 100.0, 1e-8);
    // A spline goes on as its last polynomial does
    let old = wave();
    let (first, last) = old.domain();
    let cut = Segment { curve: Curve::Spline(Arc::new(old.piece(first, last - 1.5))), start: first, end: last - 1.5 };
    let rest = whole(old.piece(last - 1.5, last)).length();
    let back = cut.extended(true, rest, Extend::Natural).unwrap();
    assert_eq!(spline_of(&back).points.len(), old.points.len());
    same(back.end_point(), old.point(last), 1e-9);
    let cut = Segment { curve: Curve::Spline(Arc::new(old.piece(first + 1.5, last))), start: last, end: first + 1.5 };
    let rest = whole(old.piece(first, first + 1.5)).length();
    let back = cut.extended(true, rest, Extend::Natural).unwrap();
    same(back.end_point(), old.point(first), 1e-9);
    same(back.start_point(), old.point(last), 1e-9);
    assert!(arc.extended(true, 0.0, Extend::Straight).is_err());
    let wall =
        geom::crossing::Area::whole(Surface::Plane { frame: Frame::new(v(20.0, 0.0, 0.0), Vec3::X, Vec3::Y).unwrap() });
    let reach = line(Vec3::ZERO, v(5.0, 5.0, 0.0)).extended_until(true, 100.0, Extend::Straight, &wall).unwrap();
    same(reach.end_point(), v(20.0, 20.0, 0.0), 1e-9);
    assert!(line(Vec3::ZERO, v(5.0, 5.0, 0.0)).extended_until(true, 3.0, Extend::Straight, &wall).is_err());
}

#[test]
fn longer_up_to_a_point() {
    let curves = [
        whole(wave()),
        circle(10.0, 0.0, 2.0),
        circle(10.0, 2.0, 0.0),
        Segment { curve: Curve::Ellipse { frame: at(1.0, 2.0, 3.0), major: 9.0, minor: 4.0 }, start: 0.4, end: 2.2 },
    ];
    for old in &curves {
        for order in 1..=3 {
            for at_end in [false, true] {
                let end = if at_end { old.clone() } else { old.reversed() };
                let to = end.end_point() + v(3.0, -4.0, 6.0);
                let new = old.extension_to(at_end, to, order).unwrap();
                same(new.end_point(), to, 1e-12);
                let (t, sign) = (end.end, (end.end - end.start).signum());
                let step = 1e-6 * sign;
                let (one, two) = (end.curve.bend(t - step).unwrap(), new.curve.bend(0.0).unwrap());
                same(one.point, two.point, 1e-4);
                same(one.tangent * sign, two.tangent, 1e-5);
                if order >= 2 {
                    same(one.normal.unwrap() * one.curvature, two.normal.unwrap() * two.curvature, 1e-5);
                }
                if order >= 3 {
                    close(one.twist.unwrap(), two.twist.unwrap(), 1e-4);
                    // How fast the curvature changes along the way, by differences
                    let rate = |curve: &Curve, t: f64, step: f64| {
                        let way = (curve.point(t + step) - curve.point(t)).length() * step.signum();
                        (curve.bend(t + step).unwrap().curvature - curve.bend(t).unwrap().curvature) / way
                    };
                    let old = rate(&end.curve, t - 1e-9 * sign, -1e-4 * sign) * sign;
                    close(old, rate(&new.curve, 0.0, 1e-4), 1e-3);
                }
                let all = old.extended_to(at_end, to, order).unwrap();
                close(all.length(), old.length() + new.length(), 1e-8);
            }
        }
    }
    let old = &curves[1];
    assert!(old.extension_to(true, old.end_point(), 1).is_err() && old.extension_to(true, Vec3::ZERO, 4).is_err());
}

#[test]
fn where_a_curve_bends_most() {
    use geom::curve_tools::Special::{Least, Most, Turning};
    // An ellipse: at the ends of its axes, with a / b² and b / a²
    let curve = Curve::Ellipse { frame: at(1.0, 2.0, 3.0), major: 9.0, minor: 4.0 };
    let found = Segment { curve, start: 0.5, end: 6.5 }.special_places().unwrap();
    assert_eq!(found.iter().map(|p| p.kind).collect::<Vec<_>>(), [Least, Most, Least, Most]);
    for (place, turn) in found.iter().zip(1..) {
        close(place.at, turn as f64 * PI / 2.0, 1e-8);
        close(place.curvature, if place.kind == Most { 9.0 / 16.0 } else { 4.0 / 81.0 }, 1e-12);
    }
    // y = x³ - 3 x: turning point in the middle. Its curvature 6 x / (1 + 9 (x² - 1)²)^1.5 has its peak where
    // 1 + 9 (x² - 1)² = 54 x² (x² - 1)
    let points = vec![v(-3.0, -18.0, 0.0), v(-1.0, 30.0, 0.0), v(1.0, -30.0, 0.0), v(3.0, 18.0, 0.0)];
    let cubic = Spline { degree: 3, knots: [[0.0; 4], [1.0; 4]].concat(), points, weights: Vec::new() };
    same(cubic.point(5.0 / 6.0), v(2.0, 2.0, 0.0), 1e-12);
    let found = whole(cubic.clone()).special_places().unwrap();
    assert_eq!(found.iter().map(|p| p.kind).collect::<Vec<_>>(), [Most, Turning, Most]);
    let square = (36.0 + (36.0f64 * 36.0 + 4.0 * 45.0 * 10.0).sqrt()) / 90.0;
    close(found[2].point.x, square.sqrt(), 1e-9);
    close(found[1].point.x, 0.0, 1e-9);
    // The same in the other direction and with a knot more
    let back = whole(cubic.with_knot(0.5, 1).with_knot(0.8, 2)).reversed().special_places().unwrap();
    assert_eq!(back.len(), 3);
    close(back[0].point.x, square.sqrt(), 1e-8);
    // Nothing on a line, a circle, and a circle as a spline; a curve through points has peaks at its knots as well
    assert!(circle(5.0, 0.0, 3.0).special_places().unwrap().is_empty());
    assert!(whole(circle(5.0, 0.0, 3.0).to_spline()).special_places().unwrap().is_empty());
    let curve = whole(wave());
    let found = curve.special_places().unwrap();
    let (first, last) = (curve.start, curve.end);
    let bend = |i: usize| curve.curve.bend(first + (last - first) * i as f64 / 20_000.0).unwrap().curvature;
    let peaks = (1..20_000).filter(|&i| bend(i) > bend(i - 1) && bend(i) >= bend(i + 1)).count();
    assert_eq!(found.iter().filter(|p| p.kind == Most).count(), peaks);
}

#[test]
fn places_along_a_curve() {
    let old = whole(wave());
    let whole_length = old.length();
    let places = old.evenly(8).unwrap();
    for pair in places.windows(2) {
        close(Segment { start: pair[0], end: pair[1], ..old.clone() }.length(), whole_length / 7.0, 1e-8);
    }
    let back = old.reversed();
    close(back.at_length(5.0).unwrap(), old.at_length(-5.0).unwrap(), 1e-9);
    close(old.at_length(whole_length).unwrap(), old.end, 1e-12);
    assert!(old.at_length(whole_length + 1.0).is_err());
    let arc = circle(10.0, 0.0, 1.0);
    assert_eq!(arc.every(3.0).unwrap().len(), 4);
    close(arc.every(3.0).unwrap()[2], 0.6, 1e-12);
    close(arc.every(5.0).unwrap()[2], 1.0, 1e-12);
    // An arc of the angle a has a height of r (1 - cos a/2)
    let places = circle(10.0, 0.0, TAU).polyline(0.01, 1.0).unwrap();
    let most = 10.0 * (1.0 - (TAU / (places.len() - 1) as f64 / 2.0).cos());
    assert!(most <= 0.01 && most > 0.002);
    assert_eq!(circle(10.0, 0.0, TAU).polyline(100.0, PI / 4.0 + 1e-9).unwrap().len(), 9);
    assert!(arc.evenly(1).is_err() && arc.every(0.0).is_err());
}

#[test]
fn how_curves_and_surfaces_bend() {
    let oval = Curve::Ellipse { frame: Frame::WORLD, major: 10.0, minor: 4.0 };
    close(oval.bend(0.0).unwrap().curvature, 10.0 / 16.0, 1e-13);
    close(oval.bend(FRAC_PI_2).unwrap().curvature, 4.0 / 100.0, 1e-13);
    let net = Segment { curve: oval, start: 0.0, end: TAU }.to_spline();
    let bend = Curve::Spline(Arc::new(net)).bend(0.0).unwrap();
    close(bend.curvature, 10.0 / 16.0, 1e-12);
    same(bend.centre().unwrap(), v(8.4, 0.0, 0.0), 1e-11);
    assert_eq!(line(Vec3::ZERO, v(1.0, 2.0, 3.0)).curve.bend(0.4).unwrap().normal, None);
    let ball = Surface::Sphere { frame: Frame::WORLD, radius: 5.0 }.bend(0.3, FRAC_PI_2).unwrap();
    assert!(ball.is_even() && (ball.gauss() - 0.04).abs() < 1e-15 && (ball.mean() + 0.2).abs() < 1e-15);
    let ring = Surface::Torus { frame: Frame::WORLD, major: 10.0, minor: 3.0 };
    let outside = ring.bend(1.0, 0.0).unwrap();
    close(outside.curvatures[0], -1.0 / 3.0, 1e-14);
    close(outside.curvatures[1], -1.0 / 13.0, 1e-14);
    same(outside.directions[1], v(-1f64.sin(), 1f64.cos(), 0.0), 1e-12);
    let inside = ring.bend(1.0, PI).unwrap();
    close(inside.curvatures[1], 1.0 / 7.0, 1e-14);
    assert!(inside.gauss() < 0.0);
    close(inside.along(v(0.0, 0.0, 2.0)).unwrap(), -1.0 / 3.0, 1e-13);
    // On a cone it is cos(half angle) / radius, along the wall nothing
    let cone = Surface::Cone { frame: Frame::WORLD, radius: 4.0, half_angle: 0.5 };
    for (height, radius) in [(2.0, 4.0 + 2.0 * 0.5f64.tan()), (-20.0, (4.0 - 20.0 * 0.5f64.tan()).abs())] {
        let bend = cone.bend(0.7, height).unwrap();
        close(bend.curvatures[0].abs().max(bend.curvatures[1].abs()), 0.5f64.cos() / radius, 1e-13);
        close(bend.gauss(), 0.0, 1e-15);
    }
    // The saddle z = x y has the curvatures 1 and -1 in its middle, along the diagonals
    let saddle = SplineSurface {
        degree_u: 1,
        degree_v: 1,
        knots_u: vec![-1.0, -1.0, 1.0, 1.0],
        knots_v: vec![-1.0, -1.0, 1.0, 1.0],
        points: vec![v(-1.0, -1.0, 1.0), v(-1.0, 1.0, -1.0), v(1.0, -1.0, -1.0), v(1.0, 1.0, 1.0)],
        weights: vec![],
    };
    let bend = Surface::Spline(Arc::new(saddle)).bend(0.0, 0.0).unwrap();
    close(bend.curvatures[0], -1.0, 1e-13);
    close(bend.directions[1].x.abs(), 0.5f64.sqrt(), 1e-13);
    close(bend.directions[1].x, bend.directions[1].y, 1e-13);
}

#[test]
fn curves_beside_curves() {
    let arc = circle(10.0, 0.0, 2.0);
    let Curve::Circle { radius, .. } = arc.offset(Vec3::Z, 3.0, 1e-3).unwrap().curve else { panic!() };
    assert_eq!(radius, 13.0);
    let Curve::Circle { radius, .. } = arc.reversed().offset(Vec3::Z, 3.0, 1e-3).unwrap().curve else { panic!() };
    assert_eq!(radius, 7.0);
    assert!(arc.offset(Vec3::Z, -10.0, 1e-3).is_err());
    let oval = Segment { curve: Curve::Ellipse { frame: Frame::WORLD, major: 10.0, minor: 6.0 }, start: 0.0, end: TAU };
    let beside = oval.offset(Vec3::Z, 2.0, 1e-5).unwrap();
    // Steiner: the length of a convex curve grows by 2 π d
    close(beside.length(), oval.length() + 2.0 * TAU, 1e-4);
    for i in 0..60 {
        let p = beside.curve.point(i as f64 * 0.1);
        close((oval.curve.point(oval.curve.nearest(p)) - p).length(), 2.0, 1.1e-5);
    }
    // The tightest bend has the radius 3.6
    assert!(oval.offset(Vec3::Z, -3.5, 1e-4).is_ok() && oval.offset(Vec3::Z, -3.7, 1e-4).is_err());
    let old = whole(wave());
    let beside = old.offset(Vec3::Z, 0.5, 1e-5).unwrap();
    for i in 0..=50 {
        let t = old.end * i as f64 / 50.0;
        let way = beside.curve.point(t) - old.curve.point(t);
        close(way.length(), 0.5, 1e-5);
        close(way.z, 0.0, 1e-5);
        close(way.dot(old.curve.tangent(t).unwrap()), 0.0, 1e-5);
    }
    assert!(line(Vec3::ZERO, Vec3::Z).offset(Vec3::Z, 1.0, 1e-3).is_err());
}

#[test]
fn curves_near_points() {
    // A noise of at most 0.01 around a circle
    let points: Vec<Vec3> = (0..500)
        .map(|i| {
            let (t, noise) = (i as f64 * TAU / 500.0, 0.01 * (i as f64 * 77.7).sin());
            v((20.0 + noise) * t.cos(), (20.0 + noise) * t.sin(), 5.0)
        })
        .collect();
    for closed in [false, true] {
        let fit = Spline::near_points(&points, closed, [None, None], 0.02).unwrap();
        assert!(fit.distance <= 0.02 && fit.curve.points.len() < 40, "{} points", fit.curve.points.len());
        for p in &points {
            assert!((fit.curve.point(fit.curve.nearest(*p)) - *p).length() <= 0.02);
        }
        assert_eq!(fit.curve.is_closed(), closed);
    }
    let fit = Spline::near_points(&points[..250], false, [Some(Vec3::Y), Some(-Vec3::Y)], 0.02).unwrap();
    same(fit.curve.derivatives(0.0)[1].unit().unwrap(), Vec3::Y, 1e-9);
    same(fit.curve.point(0.0), points[0], 1e-12);
    // Tighter than the noise it goes through all of them
    let fit = Spline::near_points(&points, true, [None, None], 1e-6).unwrap();
    assert!(fit.distance <= 1e-6);
    assert!(Spline::near_points(&points[..1], false, [None, None], 0.1).is_err());
    assert!(Spline::near_points(&points, true, [Some(Vec3::X), None], 0.1).is_err());
    assert!(Spline::near_points(&points, false, [None, None], 0.0).is_err());
}

#[test]
fn a_circle_without_weights() {
    for limit in [1e-2, 1e-5] {
        let plain = circle(30.0, 0.0, TAU).without_weights(limit).unwrap();
        assert!(spline_of(&plain).weights.is_empty());
        for i in 0..=500 {
            let t = TAU * i as f64 / 500.0;
            same(plain.curve.point(t), circle(30.0, 0.0, 1.0).curve.point(t), limit);
        }
    }
}

#[test]
fn closed_curves_with_directions() {
    let points = [v(0.0, 0.0, 0.0), v(10.0, 2.0, 0.0), v(14.0, 9.0, 3.0), v(5.0, 12.0, 0.0), v(-3.0, 7.0, 1.0)];
    for chosen in 0..5 {
        let mut ways = [None; 5];
        ways[chosen] = Some(v(0.0, -3.0, 1.0));
        let curve = Spline::through_with(&points, true, &ways).unwrap();
        assert!(curve.is_closed());
        let (first, last) = curve.domain();
        let mut place = 0.0;
        for i in 0..5 {
            same(curve.point(place), points[i], 1e-12);
            let after = curve.derivatives(place);
            let before = curve.reversed().derivatives(first + last - if i == 0 { last } else { place });
            same(after[1], -before[1], 1e-10);
            if i == chosen {
                same(after[1], v(0.0, -3.0, 1.0).unit().unwrap(), 1e-10);
            } else {
                same(after[2], before[2], 1e-10);
            }
            place += (points[(i + 1) % 5] - points[i]).length();
        }
    }
    assert!(Spline::through_with(&points, true, &[None; 4]).is_err());
    assert!(Spline::through_with(&points, true, &[Some(Vec3::ZERO), None, None, None, None]).is_err());
}

#[test]
fn a_closed_curve_begins_elsewhere() {
    let old = whole(
        Spline::through_closed(&[v(0.0, 0.0, 0.0), v(9.0, 1.0, 0.0), v(8.0, 7.0, 2.0), v(1.0, 6.0, 0.0)]).unwrap(),
    );
    let new = old.starting_at(11.0).unwrap();
    same(new.start_point(), old.curve.point(11.0), 1e-12);
    close(new.length(), old.length(), 1e-9);
    same(new.curve.point(12.0), old.curve.point(12.0), 1e-12);
    same(new.curve.point(old.end + 3.0), old.curve.point(3.0), 1e-10);
    assert!(circle(3.0, 0.0, 1.0).starting_at(0.5).is_err());
    close(circle(3.0, 0.0, TAU).starting_at(0.5).unwrap().end, 0.5 + TAU, 1e-15);
}

#[test]
fn a_point_pulls_the_curve() {
    let to = v(20.0, 9.0, 1.0);
    let new = wave().pulled(18.0, to, 2, 9).unwrap();
    same(new.point(18.0), to, 1e-12);
    assert_eq!(new.points[..2], wave().points[..2]);
    assert!(wave().pulled(18.0, to, 0, 1).is_err() && wave().pulled(-1.0, to, 0, 9).is_err());
}

#[test]
fn circles_through_points() {
    let points = [v(1.0, 2.0, 3.0), v(4.0, -2.0, 5.0), v(-3.0, 1.0, 1.0)];
    let arc = Segment::arc_through(points).unwrap();
    same(arc.end_point(), points[2], 1e-12);
    same(arc.curve.point(arc.nearest(points[1])), points[1], 1e-12);
    let arc = Segment::arc_from(Vec3::ZERO, Vec3::Y, v(5.0, 5.0, 0.0)).unwrap();
    close(arc.length(), 2.5 * PI, 1e-12);
    same(arc.end_point(), v(5.0, 5.0, 0.0), 1e-12);
    let oval = Curve::Ellipse { frame: Frame::WORLD, major: 7.0, minor: 2.0 };
    let Curve::Ellipse { minor, .. } = Curve::ellipse_through(Vec3::ZERO, v(7.0, 0.0, 0.0), oval.point(1.0)).unwrap()
    else {
        panic!()
    };
    close(minor, 2.0, 1e-13);
    assert!(Curve::circle_through([Vec3::ZERO, Vec3::X, Vec3::X * 3.0]).is_err());
}

#[test]
fn all_nearest_places() {
    // Two skew lines: x axis, and one along y at the height 5
    let (a, b) = (line(v(-10.0, 0.0, 0.0), v(10.0, 0.0, 0.0)), line(v(2.0, -10.0, 5.0), v(2.0, 10.0, 5.0)));
    let found = near(Shape::Curve(&a), Shape::Curve(&b)).unwrap();
    let square: Vec<_> = found.spots.iter().filter(|spot| spot.square).collect();
    assert_eq!(square.len(), 1);
    close(square[0].distance, 5.0, 1e-12);
    same(square[0].points[0], v(2.0, 0.0, 0.0), 1e-12);
    assert_eq!(found.spots.iter().filter(|spot| spot.lowest).count(), 1);
    // A point inside an ellipse near its middle: two nearest and two farthest places
    let oval = Segment { curve: Curve::Ellipse { frame: Frame::WORLD, major: 10.0, minor: 6.0 }, start: 0.0, end: TAU };
    let found = near(Shape::Point(v(1.0, 0.5, 0.0)), Shape::Curve(&oval)).unwrap();
    assert_eq!(found.spots.iter().filter(|spot| spot.square).count(), 4);
    assert_eq!(found.spots.iter().filter(|spot| spot.lowest).count(), 2);
    // Two circles in one plane, 30 apart: four places on the line through both centres
    let (one, two) = (
        circle(5.0, 0.0, TAU),
        Segment { curve: Curve::Circle { frame: at(30.0, 0.0, 0.0), radius: 8.0 }, start: 0.0, end: TAU },
    );
    let found = near(Shape::Curve(&one), Shape::Curve(&two)).unwrap();
    let distances: Vec<f64> = found.spots.iter().filter(|spot| spot.square).map(|spot| spot.distance).collect();
    assert_eq!(distances.len(), 4, "{found:?}");
    for (own, right) in distances.iter().zip([17.0, 27.0, 33.0, 43.0]) {
        close(*own, right, 1e-9);
    }
    // Around one centre every place is as near as every other
    let found = near(Shape::Curve(&one), Shape::Curve(&circle(8.0, 0.0, TAU))).unwrap();
    assert!(!found.level.is_empty());
    close(found.nearest().unwrap().distance, 3.0, 1e-9);
}

#[test]
fn nearest_places_of_surfaces() {
    let ball = Surface::Sphere { frame: at(0.0, 0.0, 20.0), radius: 5.0 };
    let whole_ball = [-PI, PI, -FRAC_PI_2, FRAC_PI_2];
    let floor = Surface::Plane { frame: Frame::WORLD };
    let found = near(Shape::Surface(&ball, whole_ball), Shape::Surface(&floor, [-9.0, 9.0, -9.0, 9.0])).unwrap();
    close(found.nearest().unwrap().distance, 15.0, 1e-9);
    let square: Vec<f64> = found.spots.iter().filter(|spot| spot.square).map(|spot| spot.distance).collect();
    assert_eq!(square.len(), 2, "{found:?}");
    close(square[1], 25.0, 1e-9);
    let other = Surface::Sphere { frame: at(9.0, 12.0, 0.0), radius: 3.0 };
    let found = near(Shape::Surface(&ball, whole_ball), Shape::Surface(&other, whole_ball)).unwrap();
    let centres = (81.0f64 + 144.0 + 400.0).sqrt();
    let square: Vec<f64> = found.spots.iter().filter(|spot| spot.square).map(|spot| spot.distance).collect();
    assert_eq!(square.len(), 4, "{found:?}");
    for (own, right) in square.iter().zip([-8.0, -2.0, 2.0, 8.0]) {
        close(*own, centres + right, 1e-9);
    }
    let rod = line(v(-20.0, 3.0, 8.0), v(20.0, 3.0, 8.0));
    let pipe = Surface::Cylinder { frame: Frame::new(Vec3::ZERO, Vec3::Y, Vec3::X).unwrap(), radius: 4.0 };
    let found = near(Shape::Curve(&rod), Shape::Surface(&pipe, [-PI, PI, -10.0, 10.0])).unwrap();
    let nearest = found.nearest().unwrap();
    close(nearest.distance, 4.0, 1e-9);
    same(nearest.points[1], v(0.0, 3.0, 4.0), 1e-9);
}
