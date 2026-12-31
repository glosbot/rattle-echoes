// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Numbers with a largest error: the true value, from a closed formula, lies within it.

use crate::shapes::{shift, turn, v};
use body::measure::{Mass, Sure, warranted, warranted_curves};
use body::{Body, Shapes, common, cut, measure, topology};
use feature::{Axis, End, Extrude, Loft, Radius, Revolve, Rounding, Section};
use geom::{Curve, Frame, Segment, Spline};
use num::{Fault, Matrix, Vec3};
use std::f64::consts::{FRAC_PI_2, FRAC_PI_3, PI, TAU};
use std::sync::Arc;

/// What a formula says of a solid: volume, area, centre and the moments about the centre along x, y and z, which are
/// its main axes.
struct Known {
    volume: f64,
    area: f64,
    centre: Vec3,
    moments: [f64; 3],
}

fn holds(what: &str, found: Sure, known: f64) {
    let off = (found.value - known).abs();
    // The formula itself is computed with 64-bit numbers.
    assert!(off <= found.within + 4e-16 * known.abs(), "{what}: {known} is {off:e} away from {found:?}");
}

/// Measures the body where it was made, turned, and far away. Every number of the formula has to lie within the error,
/// and the error has to be no larger than `part` of the number.
fn compare(name: &str, make: impl Fn(&mut Shapes) -> Body, known: &Known, part: f64) {
    let far = Matrix { origin: v(1e5, -2e5, 5e4), ..turn(v(0.3, -1.0, 0.8), 2.2) };
    for (at, place) in [Matrix::IDENTITY, turn(v(1.0, 2.0, -0.7), 0.9), far].into_iter().enumerate() {
        let mut shapes = Shapes::default();
        let body = make(&mut shapes);
        let body = feature::moved(&mut shapes, &body, &place).unwrap();
        let found = warranted(&shapes, &body).unwrap_or_else(|error| panic!("{name} {at}: {error:?}"));
        let solid = found.solid.unwrap();
        println!(
            "{name} {at}: volume off {:.1e} within {:.1e}; area off {:.1e} within {:.1e}; centre {:.1e} mm",
            (solid.amount.value / known.volume - 1.0).abs(),
            solid.amount.within / known.volume,
            (found.skin.amount.value / known.area - 1.0).abs(),
            found.skin.amount.within / known.area,
            solid.centre_within,
        );
        // Far away the coordinates themselves have fewer digits, and the edges of the cut bead lie 1e-7 mm beside its
        // surfaces.
        let part = if at == 2 { part.max(if name == "bead" { 2e-7 } else { 1e-8 }) } else { part };
        let size = (known.moments[2] / known.volume).sqrt();
        let small = |found: Sure, part: f64, known: f64| {
            assert!(found.within <= part * known, "{name} {at}: {found:?} is not known to {part:e} of {known}");
        };
        holds(name, solid.amount, known.volume);
        small(solid.amount, part, known.volume);
        holds(name, found.skin.amount, known.area);
        small(found.skin.amount, part, known.area);
        let off = (solid.centre - place.point(known.centre)).length();
        assert!(off <= solid.centre_within, "{name} {at}: centre {off:e} off, {:e}", solid.centre_within);
        assert!(solid.centre_within <= 10.0 * part * size, "{name} {at}: centre {:e}", solid.centre_within);
        // About each axis, and sorted.
        let mut sorted = known.moments;
        sorted.sort_by(f64::total_cmp);
        for (i, axis) in [place.x, place.y, place.z].into_iter().enumerate() {
            holds(name, solid.about(place.point(known.centre), axis).unwrap(), known.moments[i]);
            let main = solid.main_axes()[i];
            holds(name, main.moment, sorted[i]);
            small(main.moment, 100.0 * part, sorted[i]);
            holds(name, solid.gyration().unwrap()[i], (sorted[i] / known.volume).sqrt());
        }
        let faces: f64 = found.faces.iter().flatten().map(|face| face.amount.value).sum();
        assert!((faces / known.area - 1.0).abs() < 1e-7, "{name}: the faces have {faces}");
    }
}

/// A solid that is round about z: `square` is the square of its radius at a height, up to the fourth degree.
fn round(square: impl Fn(f64) -> f64, low: f64, high: f64, area: f64) -> Known {
    // Gauss's rule with five places is exact for polynomials up to the ninth degree.
    let (a, b) = ((5.0 - 2.0 * (10.0f64 / 7.0).sqrt()).sqrt() / 3.0, (5.0 + 2.0 * (10.0f64 / 7.0).sqrt()).sqrt() / 3.0);
    let (wa, wb) = ((322.0 + 13.0 * 70f64.sqrt()) / 900.0, (322.0 - 13.0 * 70f64.sqrt()) / 900.0);
    let rule = [(0.0, 128.0 / 225.0), (a, wa), (-a, wa), (b, wb), (-b, wb)];
    let sum = |f: &dyn Fn(f64) -> f64| {
        let (middle, half) = ((low + high) / 2.0, (high - low) / 2.0);
        rule.iter().map(|(t, weight)| weight * half * f(middle + half * t)).sum::<f64>()
    };
    let volume = PI * sum(&square);
    let height = PI * sum(&|z| square(z) * z) / volume;
    let about = PI / 2.0 * sum(&|z| square(z).powi(2));
    let across = about / 2.0 + PI * sum(&|z| square(z) * (z - height).powi(2));
    Known { volume, area, centre: v(0.0, 0.0, height), moments: [across, across, about] }
}

fn rod(shapes: &mut Shapes, from: Vec3, to: Vec3, radius: f64) -> Body {
    feature::cone(shapes, End { centre: from, radius }, End { centre: to, radius }).unwrap()
}

/// The way around an ellipse, by the arithmetic-geometric mean (Gauss and Legendre).
fn around_ellipse(a: f64, b: f64) -> f64 {
    let (mut x, mut y, mut power, mut sum) = (a, b, 0.5, a * a - 0.5 * (a * a - b * b));
    for _ in 0..12 {
        (x, y, power, sum) = {
            let half = (x - y) / 2.0;
            ((x + y) / 2.0, (x * y).sqrt(), 2.0 * power, sum - 2.0 * power * half * half)
        };
    }
    TAU * sum / x
}

#[test]
fn a_box() {
    let (a, b, c) = (30.0, 20.0, 7.0);
    let volume = a * b * c;
    let moment = |p: f64, q: f64| volume * (p * p + q * q) / 12.0;
    let known = Known {
        volume,
        area: 2.0 * (a * b + b * c + c * a),
        centre: v(a / 2.0, b / 2.0, c / 2.0),
        moments: [moment(b, c), moment(a, c), moment(a, b)],
    };
    let middle = Frame { origin: v(a / 2.0, b / 2.0, c / 2.0), ..Frame::WORLD };
    compare("box", |shapes| feature::cuboid(shapes, &middle, v(a, b, c)).unwrap(), &known, 1e-10);
}

#[test]
fn cylinders_and_cones() {
    let (r, h) = (8.0, 30.0);
    let known = round(|_| r * r, 0.0, h, TAU * r * (r + h));
    compare("cylinder", |shapes| rod(shapes, Vec3::ZERO, Vec3::Z * h, r), &known, 1e-10);
    for top in [0.0, 3.0, 7.999] {
        let slant = h.hypot(r - top);
        let area = PI * (r * r + top * top + (r + top) * slant);
        let known = round(|z| (r + (top - r) * z / h).powi(2), 0.0, h, area);
        let ends = [End { centre: Vec3::ZERO, radius: r }, End { centre: Vec3::Z * h, radius: top }];
        compare(&format!("cone to {top}"), |shapes| feature::cone(shapes, ends[0], ends[1]).unwrap(), &known, 1e-10);
    }
}

#[test]
fn balls_and_their_parts() {
    let r = 11.0;
    let known = round(|z| r * r - z * z, -r, r, 2.0 * TAU * r * r);
    compare("ball", |shapes| feature::sphere(shapes, Vec3::ZERO, r).unwrap(), &known, 1e-10);
    for (low, high) in [(0.0, r), (6.0, r), (-r, 9.0), (-5.0, 2.0)] {
        let cap = |z: f64| PI * (r * r - z * z);
        let known = round(|z| r * r - z * z, low, high, TAU * r * (high - low) + cap(low) + cap(high));
        let make = |shapes: &mut Shapes| feature::sphere_part(shapes, &Frame::WORLD, r, [low, high], TAU).unwrap();
        // The edge may lie 1e-9 mm beside the ball, and it is long for such a small body.
        compare(&format!("ball from {low} to {high}"), make, &known, 3e-9);
    }
    // A ball with a round hole keeps a sixth of π h³, whatever its radius.
    let h = 12.0;
    let hole = (r * r - h * h / 4.0).sqrt();
    let known = round(|z| r * r - z * z, -h / 2.0, h / 2.0, TAU * h * (r + hole));
    let inner = round(|_| hole * hole, -h / 2.0, h / 2.0, 0.0);
    let volume = PI * h.powi(3) / 6.0;
    let moments = [0, 1, 2].map(|i| known.moments[i] - inner.moments[i]);
    let known = Known { volume, moments, ..known };
    let make = |shapes: &mut Shapes| {
        let ball = feature::sphere(shapes, Vec3::ZERO, r).unwrap();
        let drill = rod(shapes, v(0.0, 0.0, -20.0), v(0.0, 0.0, 20.0), hole);
        cut(shapes, &ball, &[&drill]).unwrap()
    };
    compare("bead", make, &known, 3e-9);
}

#[test]
fn rings_and_bends() {
    let (ring, tube) = (20.0, 6.0);
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    let volume = 2.0 * PI * PI * ring * tube * tube;
    let about = volume * (ring * ring + 0.75 * tube * tube);
    let across = volume * (ring * ring / 2.0 + 0.625 * tube * tube);
    let known =
        Known { volume, area: 4.0 * PI * PI * ring * tube, centre: Vec3::ZERO, moments: [across, across, about] };
    compare("ring", |shapes| feature::torus(shapes, &axis, ring, tube).unwrap(), &known, 1e-10);
    // A bend, whose round face has two borders around the tube.
    for angle in [FRAC_PI_3, FRAC_PI_2, 5.0] {
        let volume = angle * PI * tube * tube * ring;
        let out = (ring * ring + tube * tube / 4.0) / ring * (angle / 2.0).sin() / (angle / 2.0);
        let square = ring * ring + 0.75 * tube * tube;
        let along = 0.5 + angle.sin() / (2.0 * angle);
        let known = Known {
            volume,
            area: angle * TAU * tube * ring + TAU * tube * tube,
            centre: v(out, 0.0, 0.0),
            moments: [
                volume * (square * (1.0 - along) + tube * tube / 4.0),
                volume * (square * along + tube * tube / 4.0 - out * out),
                volume * (square - out * out),
            ],
        };
        let make = |shapes: &mut Shapes| {
            let bend = feature::torus_slice(shapes, &Frame::WORLD, ring, tube, angle).unwrap();
            feature::moved(shapes, &bend, &turn(Vec3::Z, -angle / 2.0)).unwrap()
        };
        compare(&format!("bend of {angle}"), make, &known, 1e-10);
    }
}

#[test]
fn two_rods_through_each_other() {
    // Steinmetz: what two rods of one radius have in common has flat squares as sections.
    let r = 7.0f64;
    let fifth = r.powi(5) / 45.0;
    let known = Known {
        volume: 16.0 / 3.0 * r.powi(3),
        area: 16.0 * r * r,
        centre: Vec3::ZERO,
        moments: [112.0 * fifth, 112.0 * fifth, 128.0 * fifth],
    };
    let make = |shapes: &mut Shapes| {
        let one = rod(shapes, v(-20.0, 0.0, 0.0), v(20.0, 0.0, 0.0), r);
        let two = rod(shapes, v(0.0, -20.0, 0.0), v(0.0, 20.0, 0.0), r);
        common(shapes, &[&one, &two]).unwrap()
    };
    compare("rods", make, &known, 1e-8);
}

#[test]
fn a_block_with_a_hole_and_a_hollow() {
    let (a, b, c, r, inner) = (40.0, 30.0, 20.0, 5.0, 4.0);
    let parts = [
        (a * b * c, [b * b + c * c, a * a + c * c, a * a + b * b].map(|sum| sum / 12.0), 0.0),
        (-PI * r * r * c, [r * r / 4.0 + c * c / 12.0, r * r / 4.0 + c * c / 12.0, r * r / 2.0], 8.0),
        (-4.0 / 3.0 * PI * inner * inner * inner, [0.4 * inner * inner; 3], -12.0),
    ];
    let volume: f64 = parts.iter().map(|part| part.0).sum();
    let x: f64 = parts.iter().map(|part| part.0 * part.2).sum::<f64>() / volume;
    let moments = [0, 1, 2].map(|i| {
        let beside = |at: f64| if i == 0 { 0.0 } else { (at - x).powi(2) };
        parts.iter().map(|(size, own, at)| size * (own[i] + beside(*at))).sum()
    });
    let area = 2.0 * (a * b + b * c + c * a) - TAU * r * r + TAU * r * c + 4.0 * PI * inner * inner;
    let known = Known { volume, area, centre: v(x, 0.0, 0.0), moments };
    let make = |shapes: &mut Shapes| {
        let block = feature::cuboid(shapes, &Frame::WORLD, v(a, b, c)).unwrap();
        let drill = rod(shapes, v(8.0, 0.0, -30.0), v(8.0, 0.0, 30.0), r);
        let ball = feature::sphere(shapes, v(-12.0, 0.0, 0.0), inner).unwrap();
        cut(shapes, &block, &[&drill, &ball]).unwrap()
    };
    compare("block", make, &known, 1e-10);
}

#[test]
fn an_elliptical_rod() {
    let (a, b, h) = (12.0, 5.0, 25.0);
    let volume = PI * a * b * h;
    let known = Known {
        volume,
        area: TAU * a * b + around_ellipse(a, b) * h,
        centre: v(0.0, 0.0, h / 2.0),
        moments: [b * b / 4.0 + h * h / 12.0, a * a / 4.0 + h * h / 12.0, (a * a + b * b) / 4.0].map(|m| m * volume),
    };
    let ends = [Vec3::ZERO, Vec3::Z * h].map(|centre| End { centre, radius: a });
    let make = |shapes: &mut Shapes| feature::elliptical_cone(shapes, ends[0], ends[1], Vec3::X, b).unwrap();
    compare("elliptical rod", make, &known, 1e-8);
}

fn wire(name: &str, curves: &[Segment], length: f64, centre: Vec3, part: f64) -> Mass {
    let found = warranted_curves(curves).unwrap();
    println!("{name}: off {:.1e} within {:.1e}", found.amount.value / length - 1.0, found.amount.within / length);
    holds(name, found.amount, length);
    assert!(found.amount.within <= part * length, "{name}: {found:?}");
    assert!((found.centre - centre).length() <= found.centre_within, "{name}: {found:?} {centre:?}");
    assert!(found.centre_within <= 10.0 * part * length);
    found
}

#[test]
fn wires() {
    let line = |a: Vec3, b: Vec3| {
        let way = b - a;
        Segment { curve: Curve::Line { origin: a, direction: way.unit().unwrap() }, start: 0.0, end: way.length() }
    };
    let one = wire("line", &[line(v(1.0, 2.0, 3.0), v(4.0, 6.0, 15.0))], 13.0, v(2.5, 4.0, 9.0), 1e-13);
    holds("line", one.main_axes()[2].moment, 13f64.powi(3) / 12.0);
    let bend = [line(Vec3::ZERO, Vec3::X * 3.0), line(Vec3::X * 3.0, v(3.0, 4.0, 0.0))];
    wire("corner", &bend, 7.0, v(16.5, 8.0, 0.0) / 7.0, 1e-13);
    let circle = |from: f64, to: f64| Segment {
        curve: Curve::Circle { frame: Frame::WORLD, radius: 5.0 },
        start: from,
        end: to,
    };
    let ring = wire("ring", &[circle(0.0, TAU)], 10.0 * PI, Vec3::ZERO, 1e-13);
    holds("ring", ring.main_axes()[2].moment, 10.0 * PI * 25.0);
    holds("ring", ring.main_axes()[0].moment, 10.0 * PI * 12.5);
    wire("half a ring, backwards", &[circle(PI, 0.0)], 5.0 * PI, v(0.0, 10.0 / PI, 0.0), 1e-13);
    let ellipse = Curve::Ellipse { frame: Frame::WORLD, major: 9.0, minor: 0.5 };
    let ellipse = Segment { curve: ellipse, start: 0.0, end: TAU };
    wire("flat ellipse", &[ellipse], around_ellipse(9.0, 0.5), Vec3::ZERO, 1e-12);
    // y = x² from 0 to 1: √5 / 2 + asinh(2) / 4.
    let parabola = Spline {
        degree: 2,
        knots: vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
        points: vec![Vec3::ZERO, v(0.5, 0.0, 0.0), v(1.0, 1.0, 0.0)],
        weights: Vec::new(),
    };
    let length = 5f64.sqrt() / 2.0 + 2f64.asinh() / 4.0;
    let found = warranted_curves(&[Segment { curve: Curve::Spline(Arc::new(parabola)), start: 0.0, end: 1.0 }]);
    let found = found.unwrap();
    holds("parabola", found.amount, length);
    // (x², x³) has a cusp at 0, where nothing is smooth: ((1 + 9/4)^1.5 - 1) 8 / 27 long.
    let cusp = Spline {
        degree: 3,
        knots: vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0],
        points: vec![Vec3::ZERO, Vec3::ZERO, v(1.0 / 3.0, 0.0, 0.0), v(1.0, 1.0, 0.0)],
        weights: Vec::new(),
    };
    let found = warranted_curves(&[Segment { curve: Curve::Spline(Arc::new(cusp)), start: 0.0, end: 1.0 }]).unwrap();
    println!("cusp: {:?}", found.amount);
    holds("cusp", found.amount, (3.25f64.powf(1.5) - 1.0) * 8.0 / 27.0);
    assert!(found.amount.within < 1e-6);
}

#[test]
fn an_ellipsoid_with_two_poles() {
    // Turned from half an ellipse: a spline surface that ends in two points.
    let (a, b) = (15.0, 6.0);
    let half = Segment { curve: Curve::Ellipse { frame: Frame::WORLD, major: a, minor: b }, start: 0.0, end: PI };
    let axis = Segment { curve: Curve::Line { origin: v(-a, 0.0, 0.0), direction: Vec3::X }, start: 0.0, end: 2.0 * a };
    let volume = 4.0 / 3.0 * PI * a * b * b;
    let e = (1.0 - b * b / (a * a)).sqrt();
    let known = Known {
        volume,
        area: TAU * b * b * (1.0 + a / (b * e) * e.asin()),
        centre: Vec3::ZERO,
        moments: [2.0 * b * b, a * a + b * b, a * a + b * b].map(|m| m * volume / 5.0),
    };
    let make = |shapes: &mut Shapes| {
        let step = Revolve {
            place: Frame::WORLD,
            borders: &[vec![(0, half.clone()), (1, axis.clone())]],
            axis: Axis { origin: Vec3::ZERO, direction: Vec3::X },
            start: 0.0,
            end: TAU,
            solid: true,
        };
        feature::revolve(shapes, &step).unwrap()
    };
    compare("ellipsoid", make, &known, 1e-7);
}

#[test]
fn many_parts_as_one() {
    // Two halves of a box give the box, and a mass can be weighed, moved and put together.
    let mut shapes = Shapes::default();
    let block = |shapes: &mut Shapes, x: f64| {
        let place = Frame { origin: v(x, 0.0, 0.0), ..Frame::WORLD };
        let body = feature::cuboid(shapes, &place, v(10.0, 8.0, 6.0)).unwrap();
        warranted(shapes, &body).unwrap().solid.unwrap().with_density(7.85e-6).unwrap()
    };
    let one = block(&mut shapes, 5.0);
    let parts = [one, one.placed(&shift(-10.0, 0.0, 0.0)).unwrap()];
    let whole = Mass::together(&parts).unwrap();
    let mass = 20.0 * 8.0 * 6.0 * 7.85e-6;
    holds("two halves", whole.amount, mass);
    assert!(whole.centre.length() <= whole.centre_within && whole.centre_within < 1e-9);
    let moments = [64.0 + 36.0, 400.0 + 36.0, 400.0 + 64.0].map(|sum| sum * mass / 12.0);
    for (axis, known) in whole.main_axes().into_iter().zip(moments) {
        holds("two halves", axis.moment, known);
        assert!(axis.within < 1e-9);
    }
    let turned = one.placed(&turn(v(1.0, 1.0, 0.3), 1.1)).unwrap();
    for (a, b) in one.main_axes().into_iter().zip(turned.main_axes()) {
        assert!((a.moment.value - b.moment.value).abs() <= a.moment.within + b.moment.within);
    }
    let cube = feature::cuboid(&mut shapes, &Frame::WORLD, v(5.0, 5.0, 5.0)).unwrap();
    let cube = warranted(&shapes, &cube).unwrap().solid.unwrap();
    assert!(cube.main_axes().iter().all(|axis| axis.within == FRAC_PI_2), "a cube has any axes");
    let error = |result: num::Result<Mass>| result.unwrap_err().fault;
    assert_eq!(error(Mass::together(&[])), Fault::Refused);
    assert_eq!(error(one.with_density(0.0)), Fault::Argument);
    assert_eq!(error(one.with_density(f64::NAN)), Fault::Argument);
    assert_eq!(error(one.placed(&crate::shapes::scale(2.0))), Fault::Refused);
    assert_eq!(one.about(Vec3::ZERO, Vec3::ZERO).unwrap_err().fault, Fault::Argument);
}

#[test]
fn what_cannot_be_measured() {
    let mut shapes = Shapes::default();
    let empty = Body { mesh: Default::default(), solid: true };
    assert_eq!(warranted(&shapes, &empty).unwrap_err().fault, Fault::Refused);
    let none: [&Segment; 0] = [];
    assert_eq!(warranted_curves(none).unwrap_err().fault, Fault::Refused);
    let line = |end: f64| Segment { curve: Curve::Line { origin: Vec3::ZERO, direction: Vec3::X }, start: 0.0, end };
    assert_eq!(warranted_curves(&[line(0.0)]).unwrap_err().fault, Fault::Refused);
    assert_eq!(warranted_curves(&[line(f64::NAN)]).unwrap_err().fault, Fault::Argument);
    // A surface body has an area and no volume.
    let mut body = feature::sphere(&mut shapes, Vec3::ZERO, 3.0).unwrap();
    body.solid = false;
    let found = warranted(&shapes, &body).unwrap();
    assert!(found.solid.is_none());
    holds("skin", found.skin.amount, 36.0 * PI);
    // A thin skin has two thirds of the moment that its mass would have at its radius.
    holds("skin", found.skin.main_axes()[1].moment, 36.0 * PI * 6.0);
}

/// Turned from a spline whose squares are integrated piece by piece: rational surfaces of degree 3 by 2.
#[test]
fn a_vase_turned_from_a_spline() {
    // The profile from the axis to a spline and back. Pappus: the volume is 2π times the first moment of the area.
    let points = [v(9.0, 0.0, 0.0), v(14.0, 0.0, 6.0), v(8.0, 0.0, 19.0), v(5.0, 0.0, 28.0), v(9.0, 0.0, 36.0)];
    let side = Spline::through(&points, None, None).unwrap();
    let (start, end) = (side.knots[0], side.knots[side.knots.len() - 1]);
    let mut cuts: Vec<f64> = side.knots.clone();
    cuts.dedup();
    // Simpson's rule on so many steps between two knots that nothing is left to find.
    let sum = |f: &dyn Fn(Vec3, Vec3) -> f64| {
        let steps = 4000;
        let one = |t: f64| {
            let d = side.derivatives(t);
            f(d[0], d[1])
        };
        let part = |a: f64, b: f64| {
            let h = (b - a) / f64::from(steps);
            let inner = |i: u32| one(a + h * f64::from(i)) * if i % 2 == 1 { 4.0 } else { 2.0 };
            let inside = (1..steps).map(inner).sum::<f64>();
            // The slope is taken inside of the step.
            (one(a + h * 1e-9) + one(b - h * 1e-9) + inside) * h / 3.0
        };
        cuts.windows(2).map(|w| part(w[0], w[1])).sum::<f64>()
    };
    let volume = PI * sum(&|p, d| p.x * p.x * d.z);
    let height = PI * sum(&|p, d| p.x * p.x * p.z * d.z) / volume;
    let about = PI / 2.0 * sum(&|p, d| p.x.powi(4) * d.z);
    let across = about / 2.0 + PI * sum(&|p, d| (p.x * (p.z - height)).powi(2) * d.z);
    let area = TAU * sum(&|p, d| p.x * d.length()) + PI * (81.0 + 81.0);
    let line = |a: Vec3, b: Vec3| Segment {
        curve: Curve::Line { origin: a, direction: (b - a).unit().unwrap() },
        start: 0.0,
        end: (b - a).length(),
    };
    // In the plane of x and z, whose normal is -y.
    let border = vec![
        (0, line(Vec3::ZERO, points[0])),
        (1, Segment { curve: Curve::Spline(Arc::new(side.clone())), start, end }),
        (2, line(points[4], v(0.0, 0.0, 36.0))),
        (3, line(v(0.0, 0.0, 36.0), Vec3::ZERO)),
    ];
    let place = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let into = |p: Vec3| v(p.x, p.z, 0.0);
    let flat = |segment: &Segment| Segment {
        curve: match &segment.curve {
            Curve::Line { origin, direction } => Curve::Line { origin: into(*origin), direction: into(*direction) },
            Curve::Spline(s) => {
                Curve::Spline(Arc::new(Spline { points: s.points.iter().map(|&p| into(p)).collect(), ..(**s).clone() }))
            }
            other => other.clone(),
        },
        ..segment.clone()
    };
    let border = border.iter().map(|(name, segment)| (*name, flat(segment))).collect();
    let borders = [border];
    let make = |shapes: &mut Shapes| {
        let step = Revolve {
            place,
            borders: &borders,
            axis: Axis { origin: Vec3::ZERO, direction: Vec3::Z },
            start: 0.0,
            end: TAU,
            solid: true,
        };
        feature::revolve(shapes, &step).unwrap()
    };
    let known = Known { volume, area, centre: v(0.0, 0.0, height), moments: [across, across, about] };
    compare("vase", make, &known, 3e-9);
}

/// What a tool cuts off and what it leaves are together what was there. The surface of the cut runs across all faces, so
/// each border is a new one; the errors say how well the three have to agree.
fn halves(name: &str, shapes: &mut Shapes, body: &Body, tool: &Body, part: f64) {
    let whole = warranted(shapes, body).unwrap().solid.unwrap();
    let inside = common(shapes, &[body, tool]).unwrap();
    let outside = cut(shapes, body, &[tool]).unwrap();
    let parts = [&inside, &outside].map(|body| warranted(shapes, body).unwrap().solid.unwrap());
    let both = Mass::together(&parts).unwrap();
    let off = both.amount.value - whole.amount.value;
    println!(
        "{name}: {} mm³, the parts off {off:.1e} within {:.1e}, the whole within {:.1e}",
        whole.amount.value, both.amount.within, whole.amount.within
    );
    assert!(off.abs() <= both.amount.within + whole.amount.within, "{name}: {off:e}");
    assert!(both.amount.within + whole.amount.within <= part * whole.amount.value, "{name}: {both:?}");
    let slip = (both.centre - whole.centre).length();
    assert!(slip <= both.centre_within + whole.centre_within, "{name}: {slip:e}");
    for (a, b) in both.main_axes().into_iter().zip(whole.main_axes()) {
        let off = (a.moment.value - b.moment.value).abs();
        assert!(off <= a.moment.within + b.moment.within, "{name}: {off:e}");
    }
    // The facets are a second way, right to four digits.
    let size = measure(shapes, body).unwrap();
    assert!((size.volume / whole.amount.value - 1.0).abs() < 1e-4, "{name}: {}", size.volume);
    assert!((size.centre - whole.centre).length() < 1e-2, "{name}: {:?}", size.centre);
}

#[test]
fn free_forms_and_their_halves() {
    let circle = |radius: f64, z: f64, x: f64| {
        let frame = Frame { origin: v(x, 0.0, z), ..Frame::WORLD };
        (frame, [vec![(0, Segment { curve: Curve::Circle { frame: Frame::WORLD, radius }, start: 0.0, end: TAU })]])
    };
    let levels = [circle(12.0, 0.0, 0.0), circle(7.0, 15.0, 3.0), circle(9.0, 31.0, 6.0), circle(4.0, 40.0, 4.0)];
    let sections: Vec<Section> = levels.iter().map(|(place, borders)| Section { place: *place, borders }).collect();
    let mut shapes = Shapes::default();
    let step = Loft { sections: &sections, rails: &[], centre_line: None, closed: false, solid: true };
    let horn = feature::loft(&mut shapes, &step).unwrap();
    // The tool stands askew in it.
    let place = Frame::new(v(-1.0, -30.0, -20.0), v(1.0, 0.2, 0.1), v(-0.1, 1.0, 0.3)).unwrap();
    let block = feature::cuboid(&mut shapes, &place, v(60.0, 70.0, 45.0)).unwrap();
    halves("horn", &mut shapes, &horn, &block, 1e-6);

    // A rounding along an ellipse is a spline surface that follows its ball.
    let ellipse =
        Segment { curve: Curve::Ellipse { frame: Frame::WORLD, major: 14.0, minor: 9.0 }, start: 0.0, end: TAU };
    let borders = [vec![(0, ellipse)]];
    let step =
        Extrude { place: Frame::WORLD, borders: &borders, start: 0.0, end: 12.0, taper: [0.0, 0.0], solid: true };
    let rod = feature::extrude(&mut shapes, &step).unwrap();
    let parts = topology(&shapes, &rod).unwrap();
    let rounding =
        Rounding { edges: (0..parts.edges.len() as u32).collect(), radius: Radius::Constant(2.5), smooth: false };
    let pebble = feature::fillet(&mut shapes, &rod, &parts, &[rounding], true).unwrap();
    halves("pebble", &mut shapes, &pebble, &block, 1e-5);
    let ball = feature::sphere(&mut shapes, v(6.0, 4.0, 9.0), 7.0).unwrap();
    halves("pebble and ball", &mut shapes, &pebble, &ball, 1e-5);
}

/// A plate of 200 x 200 x 10 mm with 400 holes, against its formula, and how long it takes.
#[test]
fn a_plate_with_four_hundred_holes() {
    let mut shapes = Shapes::default();
    let at = |i: u32| f64::from(i % 20) * 10.0 - 95.0;
    let plate = feature::cuboid(&mut shapes, &Frame::WORLD, Vec3::new(200.0, 200.0, 10.0)).unwrap();
    let rods: Vec<Body> = (0..400)
        .map(|i| {
            let origin = Vec3::new(at(i), at(i / 20), -6.0);
            rod(&mut shapes, origin, origin + Vec3::Z * 12.0, 3.0)
        })
        .collect();
    let sieve = cut(&shapes, &plate, &rods.iter().collect::<Vec<_>>()).unwrap();
    let start = std::time::Instant::now();
    let found = warranted(&shapes, &sieve).unwrap();
    println!("{} triangles, {} faces: {:?}", sieve.mesh.triangles.len(), found.faces.len(), start.elapsed());
    let solid = found.solid.unwrap();
    assert!(solid.amount.holds(4e5 - 400.0 * PI * 90.0), "{:?}", solid.amount);
    assert!(found.skin.amount.holds(88_000.0 + 400.0 * PI * (60.0 - 18.0)), "{:?}", found.skin.amount);
    // Each of the 1624 pieces of border adds its error.
    assert!(solid.amount.within < 1e-4 && found.skin.amount.within < 1.5e-5, "{found:?}");
}
