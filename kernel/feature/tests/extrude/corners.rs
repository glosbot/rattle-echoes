// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Extrusions whose sides lean around corners that an arc makes. The volumes come from the area of the outline at every
//! height, written down for the whole shape: nothing here says where a corner goes.

use crate::outlines::*;
use crate::sound::sound;
use crate::tapers::lean;
use body::Shapes;
use geom::{Frame, Surface};
use num::Fault;
use sketch::Border;
use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, PI};

/// The integral of the area over a height, when the sides move outwards by tan(angle) per millimetre.
pub fn volume_of(area: &dyn Fn(f64) -> f64, height: f64, angle: f64) -> f64 {
    let steps = 200;
    let at = |i: usize| area(height * i as f64 / steps as f64 * angle.tan());
    let inner: f64 = (1..steps).map(|i| at(i) * if i % 2 == 1 { 4.0 } else { 2.0 }).sum();
    (at(0) + inner + at(steps)) * height / steps as f64 / 3.0
}

/// The upper half of a disc.
fn half(radius: f64) -> Border {
    border(vec![arc(v(0.0, 0.0), radius, 0.0, PI), line(v(-radius, 0.0), v(radius, 0.0))])
}

/// The part of the larger disc above the lower line.
fn half_area(radius: f64) -> impl Fn(f64) -> f64 {
    move |by| {
        let wide = radius + by;
        wide * wide * (FRAC_PI_2 + (by / wide).asin()) + by * (wide * wide - by * by).sqrt()
    }
}

/// The part of a ring within an angle to both sides of the x axis.
fn sector(inner: f64, outer: f64, angle: f64) -> Border {
    let at = |radius: f64, angle: f64| v(radius * angle.cos(), radius * angle.sin());
    border(vec![
        arc(v(0.0, 0.0), outer, -angle, angle),
        line(at(outer, angle), at(inner, angle)),
        arc(v(0.0, 0.0), inner, angle, -angle),
        line(at(inner, -angle), at(outer, -angle)),
    ])
}

/// On the circle with radius r the sides stand asin(by / r) beside their old angle.
fn sector_area(inner: f64, outer: f64, angle: f64) -> impl Fn(f64) -> f64 {
    move |by| {
        let within = |r: f64| r * r * (angle + (by / r).asin()) + by * (r * r - by * by).sqrt();
        within(outer + by) - within(inner - by)
    }
}

/// What two discs have in common whose centres are `apart`.
fn lens_area(a: f64, b: f64, apart: f64) -> f64 {
    let segment = |r: f64, far: f64| r * r * (far / r).acos() - far * (r * r - far * far).sqrt();
    let far = (a * a - b * b + apart * apart) / (2.0 * apart);
    segment(a, far) + segment(b, apart - far)
}

/// A disc around the origin and one at (apart, 0): what they have in common, and what the first has alone.
fn lens_and_moon(a: f64, b: f64, apart: f64) -> [Border; 2] {
    let far = (a * a - b * b + apart * apart) / (2.0 * apart);
    let (first, second) = ((far / a).acos(), ((apart - far) / b).acos());
    let right = v(apart, 0.0);
    [
        border(vec![arc(v(0.0, 0.0), a, -first, first), arc(right, b, PI - second, PI + second)]),
        border(vec![arc(v(0.0, 0.0), a, first, 2.0 * PI - first), arc(right, b, PI + second, PI - second)]),
    ]
}

#[track_caller]
pub fn check(borders: &[Border], area: &dyn Fn(f64) -> f64, [low, high]: [f64; 2], taper: [f64; 2]) -> Shapes {
    let mut random = Random(83);
    let expected = volume_of(area, -low, taper[0]) + volume_of(area, high, taper[1]);
    let mut result = Shapes::default();
    for place in [random.frame(), Frame::WORLD] {
        let (shapes, body) = lean(place, borders, [low, high], taper);
        // On cones `body::measure` is right to a millionth
        near(sound(&shapes, &body.unwrap()).volume, expected, 2e-6 * expected);
        result = shapes;
    }
    result
}

fn cones(shapes: &Shapes) -> usize {
    shapes.surfaces.iter().filter(|surface| matches!(surface, Surface::Cone { .. })).count()
}

#[test]
fn an_arc_and_a_line() {
    for angle in [FRAC_PI_4, 0.3, 1e-3, -1e-3, -0.3, -0.6] {
        let shapes = check(&[half(5.0)], &half_area(5.0), [0.0, 3.0], [0.0, angle]);
        assert_eq!((shapes.surfaces.len(), cones(&shapes)), (4, 1), "{angle}");
    }
}

#[test]
fn a_part_of_a_ring() {
    for angle in [FRAC_PI_4, 0.2, -0.2, -FRAC_PI_4] {
        for half in [0.2, 0.9, 1.5] {
            let shapes = check(&[sector(12.0, 16.0, half)], &sector_area(12.0, 16.0, half), [0.0, 1.5], [0.0, angle]);
            assert_eq!((shapes.surfaces.len(), cones(&shapes)), (6, 2), "{angle} {half}");
        }
    }
}

/// As thin as a line at first, and then a millimetre thick.
#[test]
fn a_thin_part_of_a_ring_that_grows() {
    let (inner, outer, half) = (19.98, 20.0, 0.03);
    check(&[sector(inner, outer, half)], &sector_area(inner, outer, half), [0.0, 0.5], [0.0, FRAC_PI_4]);
    let (_, body) = lean(Frame::WORLD, &[sector(inner, outer, half)], [0.0, 0.5], [FRAC_PI_4; 2]);
    // Its corners are sharp: they stand on the larger circle, not on an arc around the old corner.
    let points = body.unwrap().mesh.points;
    let top = points.iter().filter(|p| p.z > 0.5 - 1e-9 && (p.x.hypot(p.y) - 20.5).abs() < 1e-9);
    let widest = top.map(|p| p.y.atan2(p.x)).fold(0.0, f64::max);
    near(widest, half + (0.5f64 / 20.5).asin(), 1e-9);
}

/// Where two arcs meet, the corner runs along a hyperbola or an ellipse.
#[test]
fn two_arcs() {
    for (a, b, apart) in [(6.0, 6.0, 7.0), (6.0, 4.0, 5.0), (9.0, 4.0, 8.5)] {
        let [lens, moon] = lens_and_moon(a, b, apart);
        for angle in [0.4, 0.05, -0.05, -0.3] {
            check(&[lens.clone()], &|by| lens_area(a + by, b + by, apart), [0.0, 2.0], [0.0, angle]);
            let alone = |by: f64| PI * (a + by).powi(2) - lens_area(a + by, b - by, apart);
            check(&[moon.clone()], &alone, [0.0, 2.0], [0.0, angle]);
        }
    }
}

#[test]
fn both_ends_lean_on_their_own() {
    for (taper, faces) in [([0.3, -0.2], 6), ([0.0, 0.25], 6), ([-0.1, -0.1], 6), ([-0.2, 0.2], 4)] {
        let shapes = check(&[half(5.0)], &half_area(5.0), [-2.0, 3.0], taper);
        assert_eq!(shapes.surfaces.len(), faces, "{taper:?}");
    }
    // The plane of the outline lies outside, so the body has the size of the outline where it starts.
    let (shapes, body) = lean(Frame::WORLD, &[half(5.0)], [4.0, 6.0], [0.2; 2]);
    let expected = volume_of(&half_area(5.0), 2.0, 0.2);
    near(sound(&shapes, &body.unwrap()).volume, expected, 2e-6 * expected);
    let (shapes, body) = lean(Frame::WORLD, &[half(5.0)], [-4.0, -6.0], [0.2; 2]);
    near(sound(&shapes, &body.unwrap()).volume, expected, 2e-6 * expected);
}

/// Holes shrink where the outline grows.
#[test]
fn with_holes() {
    let borders = [
        rectangle(v(-20.0, -9.0), v(20.0, 9.0)),
        reversed(&half(5.0)),
        reversed(&circle(v(-13.0, 0.0), 3.0)),
        border(sector(12.0, 16.0, 0.3).iter().rev().map(|(_, piece)| piece.reversed()).collect()),
    ];
    let area = |by: f64| {
        let plate = (40.0 + 2.0 * by) * (18.0 + 2.0 * by);
        plate - half_area(5.0)(-by) - PI * (3.0 - by).powi(2) - sector_area(12.0, 16.0, 0.3)(-by)
    };
    for angle in [0.3, -0.2] {
        let shapes = check(&borders, &area, [0.0, 2.0], [0.0, angle]);
        assert_eq!(cones(&shapes), 4);
    }
}

/// Lines and arcs that go on into each other beside a corner that an arc makes.
#[test]
fn smooth_and_sharp_corners_together() {
    // A slot whose left end is cut off
    let slot = border(vec![
        line(v(0.0, -3.0), v(8.0, -3.0)),
        arc(v(8.0, 0.0), 3.0, -FRAC_PI_2, FRAC_PI_2),
        line(v(8.0, 3.0), v(0.0, 3.0)),
        arc(v(-1.0, 0.0), 10f64.sqrt(), 3f64.atan(), -(3f64.atan())),
    ]);
    // The bite into the left side is a part of a disc around (-1, 0)
    let area = |by: f64| {
        let (high, r) = (3.0 + by, 10f64.sqrt() - by);
        let bite = high * (r * r - high * high).sqrt() + r * r * (high / r).asin();
        2.0 * high * 9.0 + PI * high * high / 2.0 - bite
    };
    for angle in [0.02, -0.2] {
        let shapes = check(&[slot.clone()], &area, [0.0, 2.0], [0.0, angle]);
        assert_eq!((shapes.surfaces.len(), cones(&shapes)), (6, 2), "{angle}");
        assert_eq!(shapes.borders.len(), 2, "the two smooth edges are stored");
    }
}

/// A corner between two lines stays sharp, however sharp it is.
#[test]
fn a_very_sharp_corner() {
    for tip in [0.1f64, 0.02, 0.002] {
        let (long, base) = (30.0, 60.0 * (tip / 2.0).tan());
        let wedge = polygon(&[v(0.0, 0.0), v(long, -base / 2.0), v(long, base / 2.0)]);
        // Half the turn at each corner
        let turns = [FRAC_PI_2 - tip / 2.0, FRAC_PI_4 + tip / 4.0, FRAC_PI_4 + tip / 4.0];
        let corners: f64 = turns.iter().map(|turn| turn.tan()).sum();
        let length = base + 2.0 * long / (tip / 2.0).cos();
        let area = |by: f64| long * base / 2.0 + length * by + corners * by * by;
        check(&[wedge], &area, [0.0, 2.0], [0.0, tip / 8.0]);
    }
}

#[test]
fn what_cannot_lean() {
    let touching = border(vec![
        // Down along a circle to the line that touches it, and back on the line
        arc(v(0.0, 5.0), 5.0, 0.0, -FRAC_PI_2),
        line(v(0.0, 0.0), v(5.0, 0.0)),
        line(v(5.0, 0.0), v(5.0, 5.0)),
    ]);
    let cases = [
        // The arc and the line shrink to a point, or one side does
        (half(5.0), -FRAC_PI_4, Fault::Refused),
        (sector(12.0, 16.0, 0.1), -FRAC_PI_4, Fault::Refused),
        // The two arcs of the moon meet in its middle
        (lens_and_moon(6.0, 6.0, 3.0)[1].clone(), -FRAC_PI_4, Fault::Refused),
        (touching, 0.1, Fault::Refused),
    ];
    for (border, angle, fault) in cases {
        let (_, body) = lean(Frame::WORLD, &[border], [0.0, 3.0], [angle; 2]);
        assert_eq!(body.err().map(|e| e.fault), Some(fault));
    }
}
