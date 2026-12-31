// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Squares that go over into circles.

use crate::shapes::*;
use crate::ways::{integral, made, quarters, same};
use body::topology;
use num::Vec3;
use std::f64::consts::{FRAC_PI_4, PI};

/// Between two parallel outlines all points move on straight lines, and so the areas at the ends and in the middle give
/// the volume. A side of the square, half of a corner at both of its ends, belongs to a quarter of the circle, and what
/// belongs together divides both in the same parts of the length.
fn volume(side: f64, round: f64, radius: f64, height: f64) -> f64 {
    let (flat, bow) = (side / 2.0 - round, FRAC_PI_4 * round);
    let half = flat + bow;
    // The point after a part of the half side, from its middle at the bottom, and the way there
    let low = |part: f64| {
        if part * half <= flat {
            return (v(part * half, -side / 2.0), v(half, 0.0));
        }
        let (sin, cos) = ((part * half - flat) / round).sin_cos();
        (v(flat + round * sin, -flat - round * cos), v(cos, sin) * half)
    };
    let high = |part: f64| {
        let (sin, cos) = (part * FRAC_PI_4).sin_cos();
        (v(sin, -cos) * radius, v(cos, sin) * (radius * FRAC_PI_4))
    };
    let area = |share: f64| {
        let part = |part: f64| {
            let ((a, along), (b, around)) = (low(part), high(part));
            let way = along * (1.0 - share) + around * share;
            (a * (1.0 - share) + b * share).cross(way).z / 2.0
        };
        8.0 * (integral([0.0, flat / half], 8, part) + integral([flat / half, 1.0], 8, part))
    };
    height / 6.0 * (area(0.0) + 4.0 * area(0.5) + area(1.0))
}

/// Nine of these were refused, the other ones took up to 8.5 s.
#[test]
fn a_rounded_square_to_a_circle() {
    let sizes = [
        (20.0, 0.2, 10.0, 10.0),
        (20.0, 0.5, 10.0, 10.0),
        (40.0, 1.0, 20.0, 10.0),
        (60.0, 2.0, 20.0, 10.0),
        (80.0, 2.0, 20.0, 10.0),
        (100.0, 2.0, 20.0, 10.0),
        (130.0, 2.0, 80.0, 90.0),
        (130.0, 14.0, 80.0, 30.0),
        (130.0, 14.0, 80.0, 90.0),
        (20.0, 2.0, 12.0, 10.0),
        (20.0, 4.0, 12.0, 10.0),
        (40.0, 4.0, 24.0, 20.0),
        (100.0, 10.0, 60.0, 50.0),
    ];
    for (side, round, wide, height) in sizes {
        let low = rounded(v(-side / 2.0, -side / 2.0), v(side / 2.0, side / 2.0), round);
        let mut tops = vec![circle(Vec3::ZERO, wide / 2.0)];
        if height == 90.0 {
            tops.push(quarters(wide / 2.0));
        }
        for top in tops {
            let name = format!("{side} rounded by {round} to {wide}, {height} high");
            let sections = [(at(0.0), vec![low.clone()]), (at(height), vec![top])];
            let (shapes, body, sizes) = made(&name, |shapes| through(shapes, &sections, false, true));
            same(&name, sizes.volume, volume(side, round, wide / 2.0, height), 1e-6);
            // Two ends, and one smooth skin
            let faces = topology(&shapes, &body).expect("a sound body").faces.len();
            assert_eq!(faces, 3, "{name}");
        }
    }
}

/// It took 14 and 15.9 s, the small one 3.4 s.
#[test]
fn a_sharp_square_to_a_circle() {
    for (side, wide, height) in [(130.0, 80.0, 90.0), (20.0, 12.0, 10.0)] {
        for top in [quarters(wide / 2.0), circle(Vec3::ZERO, wide / 2.0)] {
            let name = format!("{side} to {wide}, {height} high");
            let sections = [(at(0.0), vec![square(side / 2.0)]), (at(height), vec![top])];
            let (shapes, body, sizes) = made(&name, |shapes| through(shapes, &sections, false, true));
            // The formula of the round corners without them, and the same by hand: the sides reach over the diagonals
            let radius = wide / 2.0;
            let mixed = 8.0
                * integral([0.0, 1.0], 8, |t| {
                    let (sin, cos) = (t * FRAC_PI_4).sin_cos();
                    let (a, b) = (v(t * side / 2.0, -side / 2.0), v(sin, -cos) * radius);
                    let (along, around) = (v(side / 2.0, 0.0), v(cos, sin) * (radius * FRAC_PI_4));
                    (a.cross(around).z + b.cross(along).z) / 2.0
                });
            let exact = height / 3.0 * (side * side + PI * radius * radius + mixed / 2.0);
            same(&name, sizes.volume, exact, 1e-7);
            let faces = topology(&shapes, &body).expect("a sound body").faces.len();
            assert_eq!(faces, 6, "{name}");
        }
    }
}
