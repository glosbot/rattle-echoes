// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Invented shapes for which no closed answer exists, or on which searches like to fail.

use super::tests::*;
use super::*;
use crate::spline::tests::Dice;
use crate::{Curve, Frame, Spline, SplineSurface, Surface};
use std::f64::consts::{FRAC_PI_2, PI};

fn even_knots(degree: usize, count: usize) -> Vec<f64> {
    let inner = (1..count - degree).map(|i| i as f64);
    let ends = |t: f64| std::iter::repeat_n(t, degree + 1);
    ends(0.0).chain(inner).chain(ends((count - degree) as f64)).collect()
}

/// Points on a grid from -size to size, lifted by `height`.
fn sheet(degree: usize, count: usize, size: f64, height: &mut dyn FnMut(f64, f64) -> f64) -> SplineSurface {
    let at = |i: usize| -size + 2.0 * size * i as f64 / (count - 1) as f64;
    let mut points = Vec::new();
    for i in 0..count {
        for j in 0..count {
            points.push(v(at(i), at(j), height(at(i), at(j))));
        }
    }
    let knots = even_knots(degree, count);
    let weights = vec![1.0; count * count];
    SplineSurface { degree_u: degree, degree_v: degree, knots_u: knots.clone(), knots_v: knots, points, weights }
}

/// The same surface with its z axis along `z`.
fn placed(surface: SplineSurface, origin: Vec3, z: Vec3) -> SplineSurface {
    let frame = frame(origin, z);
    let points = surface.points.iter().map(|&p| frame.point(p)).collect();
    SplineSurface { points, ..surface }
}

fn area(surface: &SplineSurface) -> Area {
    Area::whole(Surface::Spline(surface.clone().into()))
}

fn all(surface: &SplineSurface) -> [f64; 4] {
    let ((a, b), (c, d)) = (surface.domain_u(), surface.domain_v());
    [a, b, c, d]
}

#[test]
fn free_surfaces_lose_no_line() {
    let mut dice = Dice::new(41);
    let (mut lines, mut places) = (0, 0);
    for round in 0..12 {
        let degree = 2 + round % 2;
        let mut one = sheet(degree, 6, 5.0, &mut |_, _| dice.between(-1.5, 1.5));
        let mut two = sheet(3, 5, 5.0, &mut |_, _| dice.between(-1.5, 1.5));
        if round % 3 == 0 {
            one.weights.iter_mut().for_each(|w| *w = dice.between(0.6, 1.8));
        }
        two = placed(two, v(0.1, 0.2, 0.0), v(0.1, 0.05, 1.0));
        let (a, b) = (area(&one), area(&two));
        let crossing = cross(&a, &b, 1e-5);
        assert!(crossing.touches.is_empty() && crossing.unclear.is_empty(), "round {round}: {crossing:?}");
        places += complete(&a.surface, all(&one), &b, &crossing, 25, 2e-4);
        lines += crossing.lines.len();
    }
    assert!(lines > 20 && places > 1000, "{lines} lines, {places} places");
}

#[test]
fn a_tiny_loop_is_found_and_a_top_that_touches_is_no_loop() {
    // z = (x² + y²) / 10 on a sheet with many pieces, and a plane at the height h, not in the middle of a cell
    let bowl = sheet(3, 12, 5.0, &mut |_, _| 0.0);
    let bowl = {
        // The points of a cubic spline that is exactly this bowl
        let knots = bowl.knots_u.clone();
        let polar = |i: usize| {
            let t = &knots[i + 1..i + 4];
            let x = |t: f64| -5.0 + 10.0 * t / 9.0;
            let (p, q, r) = (x(t[0]), x(t[1]), x(t[2]));
            ((p + q + r) / 3.0, (p * q + q * r + r * p) / 3.0)
        };
        let mut points = Vec::new();
        for i in 0..12 {
            for j in 0..12 {
                let ((x, xx), (y, yy)) = (polar(i), polar(j));
                points.push(v(x, y, (xx + yy) / 10.0));
            }
        }
        SplineSurface { points, ..bowl }
    };
    let moved = placed(bowl, v(0.313, 0.171, 0.0), v(0.02, 0.01, 1.0));
    let bottom = {
        let frame = frame(v(0.313, 0.171, 0.0), v(0.02, 0.01, 1.0));
        (frame.origin, frame.z)
    };
    for h in [1.0, 1e-2, 1e-4, 1e-5] {
        let level = Area::whole(plane(bottom.0 + bottom.1 * h, bottom.1));
        for (a, b) in [(area(&moved), level.clone()), (level.clone(), area(&moved))] {
            let crossing = cross(&a, &b, 1e-6);
            assert_eq!((crossing.lines.len(), crossing.touches.len()), (1, 0), "{h}: {crossing:?}");
            assert!(crossing.lines[0].closed && crossing.unclear.is_empty());
            let round = 2.0 * PI * (10.0 * h).sqrt();
            assert!((length(&crossing.lines[0].segment) - round).abs() < 1e-3 * round, "{h}");
        }
    }
    let level = |h: f64| Area::whole(plane(bottom.0 + bottom.1 * h, bottom.1));
    let crossing = cross(&area(&moved), &level(0.0), 1e-6);
    assert_eq!((crossing.lines.len(), points(&crossing).len(), crossing.touches.len()), (0, 1, 1), "{crossing:?}");
    assert!((points(&crossing)[0] - bottom.0).length() < 1e-6);
    let crossing = cross(&area(&moved), &level(-1e-5), 1e-6);
    assert!(crossing.lines.is_empty() && crossing.touches.is_empty() && crossing.unclear.is_empty());
}

#[test]
fn neighbours_meet_in_their_edge() {
    let mut dice = Dice::new(7);
    let whole = sheet(3, 7, 4.0, &mut |_, _| dice.between(-1.0, 1.0));
    let (one, two) = whole.split_u(1.7);
    let edge = whole.line_at_u(1.7);
    let (from, to) = edge.domain();
    // One goes on smoothly in the other: they touch along the edge
    let crossing = cross(&area(&one), &area(&two), 1e-6);
    assert!(crossing.lines.is_empty() && crossing.unclear.is_empty(), "{crossing:?}");
    let [Touch::Curve { segment, closed: false, .. }] = &crossing.touches[..] else {
        panic!("{:?}", crossing.touches);
    };
    assert!((length(segment) - edge.length(from, to)).abs() < 1e-6);
    // Folded along a straight edge
    let straight = Spline {
        degree: 1,
        knots: vec![0.0, 0.0, 1.0, 1.0],
        points: vec![v(0.0, 0.0, 0.0), v(0.0, 6.0, 1.0)],
        weights: vec![1.0; 2],
    };
    for angle in [1.0f64, 0.1, 0.01] {
        let a = SplineSurface::extruded(&straight, v(3.0, 0.0, 0.0));
        let b = SplineSurface::extruded(&straight, v(-3.0 * angle.cos(), 0.0, 3.0 * angle.sin()));
        let crossing = cross(&area(&a), &area(&b), 1e-6);
        assert_eq!((crossing.lines.len(), crossing.touches.len()), (1, 0), "{angle}: {crossing:?}");
        assert!(crossing.unclear.is_empty());
        let segment = &crossing.lines[0].segment;
        assert!((length(segment) - 37f64.sqrt()).abs() < 1e-6);
        assert!((0..=10).all(|i| from_lines(&crossing, straight.point(i as f64 / 10.0)) < 1e-6));
    }
}

#[test]
fn the_same_surface_in_part_is_an_area() {
    let mut dice = Dice::new(9);
    let whole = sheet(3, 7, 4.0, &mut |_, _| dice.between(-1.0, 1.0));
    let (domain_v, piece) = (whole.domain_v(), |from: f64, to: f64| area(&whole.piece((from, to), whole.domain_v())));
    let crossing = cross(&piece(0.0, 2.6), &piece(1.4, 4.0), 1e-6);
    assert!(crossing.lines.is_empty() && crossing.unclear.is_empty());
    let areas: Vec<&Vec<Vec3>> = crossing
        .touches
        .iter()
        .filter_map(|touch| if let Touch::Area { points } = touch { Some(points) } else { None })
        .collect();
    assert_eq!(areas.len(), 1);
    for &p in areas[0] {
        let foot = whole.nearest(p);
        assert!(foot.distance.abs() < 1e-9 && foot.u > 1.4 && foot.u < 2.6 && foot.v >= domain_v.0);
    }
}

#[test]
fn a_kink_does_not_break_the_line() {
    // A roof of two flat halves, and a ball that goes through the ridge
    let ridge = Spline {
        degree: 1,
        knots: vec![0.0, 0.0, 1.0, 2.0, 2.0],
        points: vec![v(-4.0, -4.0, 0.0), v(0.0, -4.0, 2.0), v(4.0, -4.0, 0.0)],
        weights: vec![1.0; 3],
    };
    let roof = SplineSurface::extruded(&ridge, v(0.0, 8.0, 0.0));
    let ball = Area::whole(sphere(v(0.0, 0.0, 2.0), 1.5));
    let crossing = cross(&area(&roof), &ball, 1e-6);
    assert!(crossing.touches.is_empty() && crossing.unclear.is_empty(), "{crossing:?}");
    // Two half circles of the full size
    let sum: f64 = crossing.lines.iter().map(|line| length(&line.segment)).sum();
    assert!((sum - 2.0 * PI * 1.5).abs() < 1e-5, "{sum}");
    complete(&Surface::Spline(roof.clone().into()), all(&roof), &ball, &crossing, 40, 1e-5);
}

#[test]
fn borders_cut_the_lines() {
    let tube = Area::whole(cylinder(v(0.0, 0.0, 0.0), v(0.0, 0.0, 1.0), 2.0));
    let corner = |x: f64, y: f64| v(x, y, 0.5);
    let ways = |points: &[Vec3]| -> Vec<Segment> {
        let next = points.iter().cycle().skip(1);
        points.iter().zip(next).map(|(&p, &q)| line(p, q)).collect()
    };
    // The triangle holds the part of the circle with x > 1, without what its hole takes away
    let outer = ways(&[corner(1.0, -4.0), corner(6.0, 0.0), corner(1.0, 4.0)]);
    let hole = ways(&[corner(1.5, -0.5), corner(1.5, 0.5), corner(2.5, 0.5), corner(2.5, -0.5)]);
    let level = plane(v(0.0, 0.0, 0.5), v(0.0, 0.0, 1.0));
    let flat = |loops: Vec<Vec<Segment>>| Area { surface: level.clone(), borders: Borders::Loops(loops) };
    let round = 2.0 * (1.0f64 / 2.0).acos() * 2.0;
    let crossing = cross(&flat(vec![outer.clone()]), &tube, 1e-6);
    assert_eq!((crossing.lines.len(), crossing.touches.len()), (1, 0), "{crossing:?}");
    assert!((length(&crossing.lines[0].segment) - round).abs() < 1e-9);
    let gap = 2.0 * (0.5f64 / 2.0).asin() * 2.0;
    for tube in [tube.clone(), as_spline(&tube.surface, [-PI, PI, -3.0, 4.0])] {
        let crossing = cross(&flat(vec![outer.clone(), hole.clone()]), &tube, 1e-6);
        assert_eq!((crossing.lines.len(), crossing.touches.len()), (2, 0), "{crossing:?}");
        let sum: f64 = crossing.lines.iter().map(|line| length(&line.segment)).sum();
        assert!((sum - (round - gap)).abs() < 2e-6, "{sum}");
    }
}

#[test]
fn grazing_surfaces() {
    // Two lines 0.04 mm apart, and a plane that leaves the wall of the tube at 0.001 radians
    let tube = as_spline(&cylinder(v(0.0, 0.0, 0.0), v(0.0, 0.0, 1.0), 2.0), [-PI, PI, -5.0, 5.0]);
    let near = window(plane(v(2.0 - 1e-4, 0.0, 0.0), v(1.0, 0.0, 0.0)), [-4.0, 4.0, -4.0, 4.0]);
    let crossing = cross(&tube, &near, 1e-6);
    assert_eq!((crossing.lines.len(), crossing.touches.len()), (2, 0), "{crossing:?}");
    assert!(crossing.unclear.is_empty());
    let tilted = window(plane(v(2.0, 0.0, 0.0), v(1.0, 0.0, 1e-3)), [-3.0, 3.0, -3.0, 3.0]);
    let crossing = cross(&tube, &tilted, 1e-6);
    assert_eq!((crossing.lines.len(), crossing.touches.len()), (1, 0), "{:?}", crossing.touches);
    assert!(crossing.unclear.is_empty());
    complete(&tilted.surface, [-3.0, 3.0, -3.0, 3.0], &tube, &crossing, 40, 1e-4);
}

#[test]
fn a_ring_and_what_goes_through_it() {
    let (major, minor) = (3.0f64, 1.0);
    let ring = Area::whole(torus(v(0.0, 0.0, 0.0), v(0.0, 0.0, 1.0), major, minor));
    // The plane that touches the ring in two places cuts it in two circles of the large radius
    let tilt = (minor / major).asin();
    let slanted = Area::whole(plane(v(0.0, 0.0, 0.0), v(-tilt.sin(), 0.0, tilt.cos())));
    let crossing = cross(&ring, &slanted, 1e-6);
    assert_eq!((crossing.lines.len(), points(&crossing).len()), (4, 2), "{crossing:?}");
    assert!(crossing.unclear.is_empty());
    let sum: f64 = crossing.lines.iter().map(|line| length(&line.segment)).sum();
    assert!((sum - 4.0 * PI * major).abs() < 1e-4, "{sum}");
    for line in &crossing.lines {
        let Segment { curve, start, end } = &line.segment;
        for i in 0..=50 {
            let p = curve.point(start + (end - start) * i as f64 / 50.0);
            let round = |y: f64| ((p - v(0.0, y, 0.0)).length() - major).abs();
            assert!(round(minor).min(round(-minor)) < 2e-6, "{p:?}");
        }
    }
    let mut dice = Dice::new(3);
    for _ in 0..6 {
        let tube = Area::whole(cylinder(dice.point(1.5), dice.point(1.0), dice.between(0.3, 2.5)));
        let crossing = cross(&ring, &tube, 1e-4);
        assert!(crossing.unclear.is_empty());
        complete(&ring.surface, [-PI, PI, -PI, PI], &tube, &crossing, 40, 2e-3);
        let other = Area::whole(torus(dice.point(2.0), dice.point(1.0), 2.5, dice.between(0.3, 1.5)));
        let crossing = cross(&ring, &other, 1e-4);
        assert!(crossing.unclear.is_empty());
        complete(&ring.surface, [-PI, PI, -PI, PI], &other, &crossing, 40, 2e-3);
    }
}

fn line(p: Vec3, q: Vec3) -> Segment {
    let way = q - p;
    Segment { curve: Curve::Line { origin: p, direction: way.unit().unwrap() }, start: 0.0, end: way.length() }
}

#[test]
fn a_curve_meets_a_surface() {
    let ball = Area::whole(sphere(v(0.0, 0.0, 0.0), 2.0));
    let cases = [
        // Through, touching, ending on it, beside it
        (line(v(-3.0, 0.5, 0.0), v(3.0, 0.5, 0.0)), 2, 0),
        (line(v(-3.0, 2.0, 0.0), v(3.0, 2.0, 0.0)), 1, 1),
        (line(v(0.0, 0.0, 0.0), v(2.0, 0.0, 0.0)), 1, 0),
        (line(v(-3.0, 2.00001, 0.0), v(3.0, 2.00001, 0.0)), 0, 0),
    ];
    for (index, (segment, count, touching)) in cases.iter().enumerate() {
        for area in [ball.clone(), as_spline(&ball.surface, [-PI, PI, -FRAC_PI_2, FRAC_PI_2])] {
            let common = curve_and_surface(segment, &area).unwrap();
            let touches = common.places.iter().filter(|hit| hit.touches).count();
            assert_eq!(
                (common.places.len(), touches, common.along.len()),
                (*count, *touching, 0),
                "{index}: {common:?}"
            );
            for hit in &common.places {
                let d = (segment.curve.point(hit.t) - hit.point).length();
                let e = (area.surface.point(hit.u, hit.v) - hit.point).length();
                assert!(d < 1e-9 && e < 2e-6, "{index}: {d:e} {e:e}");
            }
        }
    }
    // A line in the wall of a tube that is higher than the tube
    let tube = window(cylinder(v(0.0, 0.0, 0.0), v(0.0, 0.0, 1.0), 2.0), [-PI, PI, -1.0, 1.5]);
    let common = curve_and_surface(&line(v(2.0, 0.0, -4.0), v(2.0, 0.0, 4.0)), &tube).unwrap();
    assert!(common.places.is_empty() && common.along.len() == 1, "{common:?}");
    assert!((common.along[0].0 - 3.0).abs() < 1e-5 && (common.along[0].1 - 5.5).abs() < 1e-5, "{common:?}");
    // Free curves against a count of the changes of side
    let mut dice = Dice::new(12);
    let mut sum = 0;
    for _ in 0..20 {
        let sheet = sheet(3, 6, 5.0, &mut |_, _| dice.between(-1.5, 1.5));
        let through: Vec<Vec3> =
            (0..8).map(|i| v(-4.5 + 9.0 * i as f64 / 7.0, dice.between(-4.0, 4.0), dice.between(-1.0, 1.0))).collect();
        let curve = Spline::through(&through, None, None).unwrap();
        let (start, end) = curve.domain();
        let side = |t: f64| sheet.nearest(curve.point(t)).distance;
        let mut count = 0;
        let mut last = side(start);
        for i in 1..=1500 {
            let next = side(start + (end - start) * i as f64 / 1500.0);
            if last * next < 0.0 && (last - next).abs() < 0.5 {
                count += 1;
            }
            last = next;
        }
        let segment = Segment { curve: Curve::Spline(curve.clone().into()), start, end };
        let common = curve_and_surface(&segment, &area(&sheet)).unwrap();
        // Where the curve leaves the sheet sideways the side can change without a hit
        assert!(common.places.len() <= count + 1 && common.along.is_empty());
        for hit in &common.places {
            assert!((curve.point(hit.t) - sheet.point(hit.u, hit.v)).length() < 1e-9);
        }
        let inside = |t: f64| curve.point(t).y.abs() < 4.9;
        if (0..=300).all(|i| inside(start + (end - start) * i as f64 / 300.0)) {
            assert_eq!(common.places.len(), count);
            sum += count;
        }
    }
    assert!(sum > 20, "{sum}");
}

#[test]
fn curves_meet_curves() {
    let circle = |x: f64, radius: f64, from: f64, to: f64| Segment {
        curve: Curve::Circle { frame: frame(v(x, 0.0, 0.0), v(0.0, 0.0, 1.0)), radius },
        start: from,
        end: to,
    };
    let whole = |x: f64, radius: f64| circle(x, radius, -PI, PI);
    let cases = [
        (line(v(-3.0, 0.5, 0.0), v(3.0, 0.5, 0.0)), whole(0.0, 2.0), 2, 0),
        (line(v(-3.0, 2.0, 0.0), v(3.0, 2.0, 0.0)), whole(0.0, 2.0), 1, 1),
        (line(v(-3.0, 0.5, 1e-5), v(3.0, 0.5, 1e-5)), whole(0.0, 2.0), 0, 0),
        (whole(0.0, 2.0), whole(1.0, 2.0), 2, 0),
        (whole(0.0, 2.0), whole(3.0, 1.0), 1, 1),
        (whole(0.0, 2.0), whole(1.0, 1.0), 1, 1),
        (whole(0.0, 2.0), whole(0.5, 1.0), 0, 0),
        // Ends that meet
        (line(v(0.0, 0.0, 0.0), v(1.0, 0.0, 0.0)), line(v(1.0, 0.0, 0.0), v(1.0, 1.0, 1.0)), 1, 0),
    ];
    for (index, (one, two, count, touching)) in cases.iter().enumerate() {
        let spline = |segment: &Segment| {
            let spline = segment.to_spline();
            let (start, end) = spline.domain();
            Segment { curve: Curve::Spline(spline.into()), start, end }
        };
        for (one, two) in [(one.clone(), two.clone()), (two.clone(), one.clone()), (spline(one), spline(two))] {
            let common = curve_and_curve(&one, &two).unwrap();
            let touches = common.places.iter().filter(|place| place.touches).count();
            assert_eq!(
                (common.places.len(), touches, common.along.len()),
                (*count, *touching, 0),
                "{index}: {common:?}"
            );
            for place in &common.places {
                let (p, q) = (one.curve.point(place.t), two.curve.point(place.other_t));
                assert!((p - place.point).length().max((q - place.point).length()) < 1e-6, "{index}: {place:?}");
            }
        }
    }
    // Arcs of one circle that lie on each other in part
    let common = curve_and_curve(&circle(0.0, 2.0, 0.0, 2.0), &circle(0.0, 2.0, 1.2, 3.0)).unwrap();
    assert!(common.places.is_empty() && common.along.len() == 1, "{common:?}");
    assert!((common.along[0].0 - 1.2).abs() < 1e-5 && (common.along[0].1 - 2.0).abs() < 1e-5, "{common:?}");
    // Free curves in a plane against polygons
    let mut dice = Dice::new(30);
    let mut sum = 0;
    for _ in 0..25 {
        let mut free = || {
            let points: Vec<Vec3> = (0..7).map(|_| v(dice.between(-3.0, 3.0), dice.between(-3.0, 3.0), 0.0)).collect();
            let curve = Spline::through(&points, None, None).unwrap();
            let (start, end) = curve.domain();
            Segment { curve: Curve::Spline(curve.into()), start, end }
        };
        let (one, two) = (free(), free());
        let polygon = |segment: &Segment| -> Vec<Vec3> {
            (0..=1000)
                .map(|i| segment.curve.point(segment.start + (segment.end - segment.start) * i as f64 / 1000.0))
                .collect()
        };
        let (p, q) = (polygon(&one), polygon(&two));
        let turn = |a: Vec3, b: Vec3, c: Vec3| (b - a).cross(c - a).z > 0.0;
        let mut count = 0;
        for a in p.windows(2) {
            for b in q.windows(2) {
                if (a[0] - b[0]).length() < 0.5
                    && turn(a[0], a[1], b[0]) != turn(a[0], a[1], b[1])
                    && turn(b[0], b[1], a[0]) != turn(b[0], b[1], a[1])
                {
                    count += 1;
                }
            }
        }
        let common = curve_and_curve(&one, &two).unwrap();
        assert_eq!((common.places.len(), common.along.len()), (count, 0));
        for place in &common.places {
            assert!((one.curve.point(place.t) - two.curve.point(place.other_t)).length() < 1e-9);
        }
        sum += count;
    }
    assert!(sum > 60, "{sum}");
}

/// An ellipse that is a little longer than the circle around it is wide: they lie within `TOUCH` of each other for up to
/// 0.03 mm around each place where they cross.
#[test]
fn curves_that_cross_at_a_small_angle_meet_in_one_place() {
    let (radius, minor) = (34.0, 30.0);
    let whole = |curve: Curve| Segment { curve, start: -PI, end: PI };
    let circle = whole(Curve::Circle { frame: Frame::WORLD, radius });
    for beyond in [2e-6, 3e-6, 1e-5, 1e-4] {
        let major = radius + beyond;
        let ellipse = whole(Curve::Ellipse { frame: Frame::WORLD, major, minor });
        let common = curve_and_curve(&circle, &ellipse).unwrap();
        assert_eq!((common.places.len(), common.along.len()), (4, 0), "{beyond}: {common:?}");
        // (x/a)^2 + (y/b)^2 = 1 and x^2 + y^2 = r^2
        let x = major * ((radius - minor) * (radius + minor) / ((major - minor) * (major + minor))).sqrt();
        for place in &common.places {
            assert!((place.point.x.abs() - x).abs() < 1e-9 && !place.touches, "{beyond}: {place:?} and not {x}");
        }
    }
}

/// Two half circles around one centre, written as splines.
fn half_circles(radius: f64, gap: f64) -> [Segment; 2] {
    [radius, radius + gap].map(|radius| {
        let circle = Curve::Circle { frame: Frame::WORLD, radius };
        let spline = Segment { curve: circle, start: 0.0, end: PI }.to_spline();
        let (start, end) = spline.domain();
        Segment { curve: Curve::Spline(spline.into()), start, end }
    })
}

#[test]
fn curves_beside_each_other_are_told_apart() {
    for (radius, gap) in [(1.0, 1.1), (10.0, 2.0), (100.0, 5.0), (100.0, 100.0), (1000.0, 20.0)] {
        let [one, two] = half_circles(radius, gap * TOUCH);
        let common = curve_and_curve(&one, &two).unwrap();
        assert!(common.places.is_empty() && common.along.is_empty(), "{radius}, {gap}: {common:?}");
    }
    let free = |points: [(f64, f64); 5]| {
        let curve = Spline::through(&points.map(|(x, y)| v(x, y, 0.0)), None, None).unwrap();
        let (start, end) = curve.domain();
        Segment { curve: Curve::Spline(curve.into()), start, end }
    };
    let points = [(0.0, 0.0), (5.0, 3.0), (10.0, -1.0), (17.0, 2.0), (25.0, 0.0)];
    let common = curve_and_curve(&free(points), &free(points.map(|(x, y)| (x, y + 1e-5)))).unwrap();
    assert!(common.places.is_empty() && common.along.is_empty(), "{common:?}");
    // One point moved: the curves cross in the other four, at such small angles that they lie on each other around them
    let mut moved = points;
    moved[2].1 += 1e-3;
    let (one, two) = (free(points), free(moved));
    let common = curve_and_curve(&one, &two).unwrap();
    let on = |p: (f64, f64)| {
        let t = one.nearest(v(p.0, p.1, 0.0));
        common.along.iter().any(|&(from, to)| from <= t && t <= to)
            || common.places.iter().any(|place| (place.point - v(p.0, p.1, 0.0)).length() < TOUCH)
    };
    assert_eq!(points.map(on), [true, true, false, true, true], "{common:?}");
}

/// Whether curves that are `TOUCH` apart all along touch, and where, is a matter of rounding. The search gives up after
/// 50 places or 200 000 pairs of cells, instead of going on for minutes.
#[test]
fn curves_that_almost_touch_all_along_are_refused() {
    for (radius, gap) in [(10.0, 1.0), (100.0, 1.0), (100.0, 1.0001), (1000.0, 1.01)] {
        let [one, two] = half_circles(radius, gap * TOUCH);
        assert_eq!(curve_and_curve(&one, &two), Err(super::pairs::TOO_CLOSE), "{radius}, {gap}");
    }
}

/// The touching places in short.
fn places(crossing: &Crossing) -> Vec<(&'static str, Vec3, Vec3)> {
    let place = |touch: &Touch| match touch {
        Touch::Point(p) => ("point", *p, *p),
        Touch::Curve { segment, .. } => ("curve", segment.start_point(), segment.end_point()),
        Touch::Area { points } => ("area", points[0], points[points.len() - 1]),
    };
    crossing.touches.iter().map(place).collect()
}

/// The profile carried along the path without turning.
fn carried(profile: &Spline, path: &Spline) -> SplineSurface {
    let mut points = Vec::new();
    let mut weights = Vec::new();
    for (&p, &w) in profile.points.iter().zip(&profile.weights) {
        for (&q, &x) in path.points.iter().zip(&path.weights) {
            points.push(p + q);
            weights.push(w * x);
        }
    }
    SplineSurface {
        degree_u: profile.degree,
        degree_v: path.degree,
        knots_u: profile.knots.clone(),
        knots_v: path.knots.clone(),
        points,
        weights,
    }
}

#[test]
fn a_fillet_touches_its_neighbours() {
    // A quarter of a circle carried along a free path, between a floor and a wall
    let through = [v(0.0, 0.0, 0.0), v(3.0, 1.0, 0.0), v(6.0, -0.5, 0.0), v(10.0, 0.7, 0.0)];
    let path = Spline::through(&through, None, None).unwrap();
    let path = Spline { weights: vec![1.0; path.points.len()], ..path };
    let middle = Frame { origin: v(0.0, -1.0, 1.0), x: v(0.0, 0.0, -1.0), y: v(0.0, 1.0, 0.0), z: v(1.0, 0.0, 0.0) };
    let round = Segment { curve: Curve::Circle { frame: middle, radius: 1.0 }, start: 0.0, end: FRAC_PI_2 };
    let fillet = carried(&round.to_spline(), &path);
    let wall = SplineSurface::extruded(&path, v(0.0, 0.0, 5.0));
    let level = window(plane(v(0.0, 0.0, 0.0), v(0.0, 0.0, 1.0)), [-20.0, 20.0, -20.0, 20.0]);
    let floor = as_spline(&level.surface, [-20.0, 20.0, -20.0, 20.0]);
    let (start, end) = path.domain();
    for (other, moved) in [(&level, v(0.0, -1.0, 0.0)), (&floor, v(0.0, -1.0, 0.0)), (&area(&wall), v(0.0, 0.0, 1.0))] {
        for (a, b) in [(&area(&fillet), other), (other, &area(&fillet))] {
            let crossing = cross(a, b, 1e-6);
            assert!(crossing.lines.is_empty() && crossing.unclear.is_empty(), "{crossing:?}");
            let [Touch::Curve { segment, closed: false, .. }] = &crossing.touches[..] else {
                panic!("{:?}", places(&crossing));
            };
            assert!((length(segment) - path.length(start, end)).abs() < 1e-5);
            for i in 0..=20 {
                let p = path.point(start + (end - start) * i as f64 / 20.0) + moved;
                assert!((segment.curve.point(segment.nearest(p)) - p).length() < 1e-5, "{p:?}");
            }
        }
    }
}

#[test]
fn a_common_edge_that_wavers_is_followed() {
    // The edge of the second sheet lies up to `gap` above and below the first one
    let mut dice = Dice::new(5);
    for (slope, gap) in [(0.3, 4e-7), (1e-2, 4e-7), (5e-4, 4e-7), (0.3, 2e-6)] {
        let edge = Spline {
            degree: 3,
            knots: even_knots(3, 9),
            points: (0..9).map(|i| v(0.0, i as f64, gap * dice.between(-1.5, 1.5))).collect(),
            weights: vec![1.0; 9],
        };
        let one = window(plane(v(0.0, 4.0, 0.0), v(0.0, 0.0, 1.0)), [-6.0, 6.0, -6.0, 6.0]);
        let two = area(&SplineSurface::extruded(&edge, v(3.0, 0.0, 3.0 * slope)));
        for (a, b) in [(&one, &two), (&two, &one)] {
            let crossing = surfaces(a, b, 1e-6).unwrap();
            assert!(crossing.unclear.is_empty(), "{slope} {gap}: {crossing:?}");
            // A border within `TOUCH` of the other sheet is a line as it is
            for line in &crossing.lines {
                for on in &line.on {
                    let p = line.segment.curve.point(on.t);
                    assert!(off(&a.surface, p).max(off(&b.surface, p)) <= 1.01 * TOUCH, "{slope} {gap}: {on:?}");
                }
            }
            // Beside the edge the true line runs at the height of the edge over the slope
            for i in 0..=200 {
                let p = edge.point(6.0 * i as f64 / 200.0);
                let far = |segment: &Segment| (segment.curve.point(segment.nearest(p)) - p).length();
                let near = crossing.touches.iter().map(|touch| match touch {
                    Touch::Point(q) => (*q - p).length(),
                    Touch::Curve { segment, .. } => far(segment),
                    Touch::Area { .. } => f64::INFINITY,
                });
                let near = near.fold(from_lines(&crossing, p), f64::min);
                // Where the edge is above, the second sheet ends before it meets the first one. That only counts where
                // the edge goes farther away than `TOUCH`
                if p.z < -1e-9 || gap < 0.5 * TOUCH {
                    assert!(near <= 2e-6 + 1.1 * p.z.abs() / slope, "{slope} {gap}: {near:e} at {p:?}: {crossing:?}");
                }
            }
        }
    }
}

#[test]
fn borders_with_a_hole_hold_a_curve() {
    let ways = |points: &[Vec3]| -> Vec<Segment> {
        points.iter().zip(points.iter().cycle().skip(1)).map(|(&p, &q)| line(p, q)).collect()
    };
    let outer = ways(&[v(0.0, 0.0, 0.0), v(4.0, 0.0, 0.0), v(4.0, 4.0, 0.0), v(0.0, 4.0, 0.0)]);
    let hole = ways(&[v(1.0, 1.0, 0.0), v(1.0, 2.0, 0.0), v(2.0, 2.0, 0.0), v(2.0, 1.0, 0.0)]);
    let flat = Area { surface: plane(v(0.0, 0.0, 0.0), v(0.0, 0.0, 1.0)), borders: Borders::Loops(vec![outer, hole]) };
    // In the area, in the hole, outside, on the outer border
    for (x, y, count) in [(0.5, 0.7, 1), (1.5, 1.4, 0), (4.5, 1.0, 0), (4.0, 3.0, 1)] {
        let common = curve_and_surface(&line(v(x, y, -1.0), v(x + 0.2, y, 1.0)), &flat).unwrap();
        let moved = curve_and_surface(&line(v(x - 0.1, y, -1.0), v(x + 0.1, y, 1.0)), &flat).unwrap();
        let expected = if x == 4.0 { 0 } else { count };
        assert_eq!((common.places.len(), moved.places.len()), (expected, count), "{x} {y}");
    }
    // In the plane, across both borders of the area and across the hole
    let common = curve_and_surface(&line(v(-1.0, 1.5, 0.0), v(6.0, 1.5, 0.0)), &flat).unwrap();
    assert_eq!((common.places.len(), common.along.len()), (0, 2), "{common:?}");
    for (found, known) in common.along.iter().zip([(1.0, 2.0), (3.0, 5.0)]) {
        assert!((found.0 - known.0).abs() < 1e-5 && (found.1 - known.1).abs() < 1e-5, "{common:?}");
    }
}

/// A cone whose only border is the circle at its foot: a plane near the tip and one through the axis must be found.
#[test]
fn the_tip_of_a_cone_lies_in_its_area() {
    let axis = Frame::WORLD;
    let foot = |back: bool| {
        let curve = Curve::Circle { frame: axis, radius: 6.0 };
        let (start, end) = if back { (2.0 * PI, 0.0) } else { (0.0, 2.0 * PI) };
        Borders::Loops(vec![vec![Segment { curve, start, end }]])
    };
    // 8 high with the tip above, and the same one hanging down
    for (half_angle, side) in [(-(0.75f64.atan()), 1.0), (0.75f64.atan(), -1.0)] {
        let cone = Area { surface: Surface::Cone { frame: axis, radius: 6.0, half_angle }, borders: foot(side < 0.0) };
        for height in [0.5, 4.0, 7.5] {
            let flat = Area::whole(plane(v(0.0, 0.0, side * height), v(0.0, 0.0, 1.0)));
            let found = surfaces(&cone, &flat, 1e-6).unwrap();
            assert_eq!(found.lines.len(), 1, "{side} {height}");
            assert!(found.lines[0].closed);
        }
        let none = surfaces(&cone, &Area::whole(plane(v(0.0, 0.0, side * 8.5), v(0.0, 0.0, 1.0))), 1e-6).unwrap();
        assert!(none.lines.is_empty(), "the other half of the cone is not in the area");
        let along = surfaces(&cone, &Area::whole(plane(v(0.0, 0.0, 0.0), v(1.0, 0.0, 0.0))), 1e-6).unwrap();
        // Two sides of 10 mm that meet in the tip
        let length: f64 = along.lines.iter().map(|l| (l.segment.end_point() - l.segment.start_point()).length()).sum();
        assert!((length - 20.0).abs() < 1e-5, "{length}");
    }
}

/// The border of a face can lie up to `TOUCH` beside its surface. A line that begins on such a border has to end there
/// when it comes back; it once passed its start by and went around hundreds of times.
#[test]
fn a_line_from_a_border_beside_its_surface_goes_around_once() {
    let ring = torus(v(0.0, 0.0, 0.0), v(0.0, 0.0, 1.0), 18.0, 5.0);
    let Surface::Torus { frame, .. } = &ring else { unreachable!() };
    let wall = Area::whole(plane(v(16.0, 0.0, 0.0), v(1.0, 0.0, 0.0)));
    let whole = cross(&Area::whole(ring.clone()), &wall, 1e-6);
    let whole: f64 = whole.lines.iter().map(|line| line.segment.length()).sum();
    for beside in [0.0, 3e-7, -3e-7, 8e-7] {
        // The part of the ring from the angle of the x axis of the world on, between two circles of its tube
        let from = v(1.0, 0.0, 0.0).dot(frame.y).atan2(v(1.0, 0.0, 0.0).dot(frame.x));
        let circle = |u: f64, turn: f64| {
            let out = frame.x * u.cos() + frame.y * u.sin();
            let frame = Frame { origin: out * 18.0, x: out, y: frame.z, z: out.cross(frame.z) };
            vec![Segment { curve: Curve::Circle { frame, radius: 5.0 + beside }, start: 0.0, end: turn * 2.0 * PI }]
        };
        let borders = Borders::Loops(vec![circle(from, -1.0), circle(from + 2.0, 1.0)]);
        let crossing = surfaces(&Area { surface: ring.clone(), borders }, &wall, 1e-6).unwrap();
        let places = crossing.lines.iter().map(|line| line.on.len()).max();
        assert!(crossing.unclear.is_empty() && crossing.lines.len() == 1, "{beside:e}: {places:?}");
        let length = crossing.lines[0].segment.length();
        let segment = &crossing.lines[0].segment;
        for i in 0..=500 {
            let p = segment.curve.point(segment.start + (segment.end - segment.start) * f64::from(i) / 500.0);
            assert!(off(&ring, p) < 1.5e-6 && (p.x - 16.0).abs() < 1e-6, "{beside:e}: {p:?}");
        }
        assert!((length - 0.5 * whole).abs() < 1e-5, "{beside:e}: {length}, half of the whole line is {}", 0.5 * whole);
    }
}
