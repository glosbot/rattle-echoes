// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Rings of squares that turn on their way around.

use crate::shapes::*;
use crate::ways::{integral, made, patch, same, turned};
use body::topology;
use feature::{Loft, Section, loft};
use geom::{Curve, Frame, Segment};
use num::Vec3;
use sketch::Border;
use std::f64::consts::TAU;

/// The radius of the ring, and half a side of the squares.
const RING: f64 = 17.0;
const HALF: f64 = 4.0;

/// The plane across the ring after a part of the round, its x axis away from the middle.
fn place(part: f64) -> Frame {
    let (sin, cos) = (part * TAU).sin_cos();
    let out = Vec3::new(cos, 0.0, sin);
    Frame::new(out * RING, out.cross(Vec3::Y), out).expect("a frame")
}

/// Eight squares that turn by `turns` over the round. The first one stands after the part `begin` of it.
fn squares(begin: f64, turns: f64) -> Vec<(Frame, Vec<Border>)> {
    let part = |i: usize| i as f64 / 8.0;
    (0..8).map(|i| (place(begin + part(i)), vec![turned(&square(HALF), turns * TAU * part(i))])).collect()
}

/// The rule of `skin` for how far the sections lie apart: as the mean of 14 chords that begin at even steps along the
/// outline of the first one, both ends of it included. A turned square has other chords than an upright one, so the steps
/// differ by some thousandths.
fn steps(turns: f64) -> Vec<f64> {
    let on = |i: usize, k: usize| {
        let part = k as f64 / 13.0 * 4.0;
        let side = (part.floor() as usize).min(3);
        let (sin, cos) = (side as f64 * TAU / 4.0 + turns * TAU * i as f64 / 8.0).sin_cos();
        let (x, y) = (HALF, HALF);
        // `square` begins at the corner to the lower left, and its sides run counter-clockwise
        let flat = v(-x + 2.0 * x * (part - side as f64), -y);
        place(i as f64 / 8.0).point(v(flat.x * cos - flat.y * sin, flat.x * sin + flat.y * cos))
    };
    (0..8).map(|i| (0..14).map(|k| (on(i + 1, k) - on(i, k)).length()).sum::<f64>() / 14.0).collect()
}

/// The way of a corner from section i to the next one, with the direction of the parabola through three at each.
fn way(corner: impl Fn(i32) -> Vec3, steps: &[f64], i: i32, t: f64) -> Vec3 {
    let [a, b, c, d] = [i - 1, i, i + 1, i + 2].map(corner);
    let [before, own, behind] = [i - 1, i, i + 1].map(|i| steps[i.rem_euclid(8) as usize]);
    let parabola = |one: Vec3, two: Vec3, first: f64, second: f64| {
        (one * (second / first) + two * (first / second)) * (own / (first + second))
    };
    let (leave, enter) = (parabola(b - a, c - b, before, own), parabola(c - b, d - c, own, behind));
    let (s, square) = (1.0 - t, t * t);
    b * (s * s * (1.0 + 2.0 * t)) + leave * (t * s * s) + c * (square * (3.0 - 2.0 * t)) - enter * (square * s)
}

/// Along the circle the corners move in the plane that rides on it. The middle of the square stays on the circle, so
/// the volume is the mean area times the length of the circle (Pappus). It was refused, or made with a kink where the
/// ring closes: there the lines went on from places that were not seen from the plane.
#[test]
fn along_the_circle() {
    for (begin, sense, turns) in
        [(0.0, 1.0, 0.5), (0.25, 1.0, 0.5), (0.25, -1.0, 0.5), (0.6, 1.0, -0.5), (0.25, 1.0, 0.25), (0.1, 1.0, 1.0)]
    {
        let across = Vec3::X.cross(Vec3::Z) * sense;
        let circle = Curve::Circle { frame: Frame::new(Vec3::ZERO, across, Vec3::X).expect("a frame"), radius: RING };
        let line = [Segment { curve: circle, start: 0.0, end: TAU }];
        let places = squares(begin, turns);
        let sections: Vec<Section> = places.iter().map(|(place, borders)| Section { place: *place, borders }).collect();
        let name = format!("from {begin}, {sense} around, {turns} turns");
        let step = Loft { sections: &sections, rails: &[], centre_line: Some(&line), closed: true, solid: true };
        let (shapes, body, sizes) = made(&name, |shapes| loft(shapes, &step));
        let corner = |i: i32| {
            let (sin, cos) = (turns * TAU * f64::from(i) / 8.0).sin_cos();
            Vec3::new(cos - sin, sin + cos, 0.0) * HALF
        };
        let steps = steps(turns);
        let area = |i: i32| {
            integral([0.0, 1.0], 1, |t| {
                let radius = way(corner, &steps, i, t);
                // How fast the plane runs along the circle there, against an even step
                let angle = way(|i| Vec3::X * f64::from(i), &steps, i, t + 1e-5)
                    - way(|i| Vec3::X * f64::from(i), &steps, i, t - 1e-5);
                2.0 * radius.dot(radius) * angle.x / 2e-5
            })
        };
        let area = (0..8).map(area).sum::<f64>() / 8.0;
        // The skin follows this way within 0.00001 mm
        same(&name, sizes.volume, TAU * RING * area, 1e-6);
        // Whole quarters lead each side back to itself; the half joins two of them, too
        let faces = topology(&shapes, &body).expect("a sound body").faces.len();
        assert_eq!(faces, 4, "{name}");
    }
}

/// Without a centre line the corners move in space. The sides lie straight between them.
#[test]
fn freely() {
    for turns in [0.25, 0.5, 1.0] {
        let places = squares(0.0, turns);
        let (_, _, sizes) = made("a free ring", |shapes| through(shapes, &places, true, true));
        let corner = |k: i32, i: i32| {
            let round = f64::from(i) / 8.0;
            let (sin, cos) = (turns * TAU * round + f64::from(k) * TAU / 4.0).sin_cos();
            place(round).point(Vec3::new(cos - sin, sin + cos, 0.0) * HALF)
        };
        let steps = steps(turns);
        let (mut volume, mut area) = (0.0, 0.0);
        for (k, i) in (0..4).flat_map(|k| (0..8).map(move |i| (k, i))) {
            let line = |k: i32, v: f64| way(|i| corner(k, i), &steps, i, v);
            let [part, face] = patch([2, 4], |u, v| line(k, v) * (1.0 - u) + line(k + 1, v) * u);
            (volume, area) = (volume + part, area + face);
        }
        same("the volume of a free ring", sizes.volume, volume.abs(), 1e-8);
        same("the area of a free ring", sizes.area, area, 1e-7);
    }
}
