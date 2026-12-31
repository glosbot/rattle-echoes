// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Rims whose arcs touch lines and other arcs. Where two curves touch, the place is known badly, and the last digits
//! once decided whether such a rim could be rounded.

use crate::parts::*;
use body::{Body, Shapes};

use std::f64::consts::PI;

const BAR: f64 = 15.0;
const FLAT: f64 = 9.0;

/// A round bar with two flat sides, whose four upright edges are rounded.
fn bar(edge: f64) -> Part {
    let mut shapes = Shapes::default();
    let rod = prism(&mut shapes, &[circle(0.0, 0.0, BAR)], 0.0, 30.0);
    let slab = prism(&mut shapes, &[rectangle(2.0 * FLAT, 60.0)], -10.0, 40.0);
    let both: Body = body::intersect(&shapes, &rod, &slab).expect("a bar");
    let mut part = Part::new(shapes, both);
    let edges = part.edges(|p| (p.z - 15.0).abs() < 1e-6);
    assert_eq!(edges.len(), 4);
    part.round(edges, edge)
}

/// The section moved inwards by s: once the four small arcs are gone it is the smaller disc between nearer sides, and
/// before that this one with everything that is less than the rest away from it.
fn section(edge: f64, s: f64) -> f64 {
    let sharp = |s: f64| {
        let (r, w) = (BAR - s, FLAT - s);
        let high = (r * r - w * w).sqrt();
        let angle = (w / r).asin();
        (2.0 * (w * high + r * r * angle), 4.0 * (high + r * angle))
    };
    if s >= edge {
        return sharp(s).0;
    }
    let (area, length) = sharp(edge);
    let out = edge - s;
    area + length * out + PI * out * out
}

/// What goes from the upper rim, when the cut lies `inwards(t)` inside at the height t below the top.
fn lost(edge: f64, high: f64, inwards: impl Fn(f64) -> f64) -> f64 {
    // Two parts with a bend between them, and steps that get shorter towards the top
    const STEPS: u32 = 20_000;
    let part = |k: u32| {
        let at = |x: f64| (high * x * x, 2.0 * high * x);
        let (t, wide) = at((f64::from(k) + 0.5) / f64::from(STEPS));
        (section(edge, 0.0) - section(edge, inwards(t))) * wide / f64::from(STEPS)
    };
    (0..STEPS).map(part).sum()
}

#[test]
fn the_rim_of_a_round_bar_with_flat_sides() {
    for edge in [0.5, 0.7, 1.0, 1.5, 2.0, 2.5, 3.0, 3.5, 4.0] {
        let mut part = bar(edge);
        let rim = part.edges(|p| (p.z - 30.0).abs() < 1e-6);
        assert_eq!(rim.len(), 8);
        for radius in [0.3f64, 2.0] {
            let done = part.round(rim.clone(), radius);
            let wanted = lost(edge, radius, |t| radius - (radius * radius - (radius - t).powi(2)).sqrt());
            let got = part.volume() - done.volume();
            assert!((got - wanted).abs() < 2e-4, "edges of {edge}, rim of {radius}: {got} and {wanted}");
            assert_eq!(done.topology.faces.len(), 18, "edges of {edge}, rim of {radius}");
            // No crumbs where the arcs meet, also where the ball is as large as the arc and touches the top in a point
            let shortest = done.topology.edges.iter().map(|edge| edge.length).fold(f64::MAX, f64::min);
            assert!(shortest > 0.01, "edges of {edge}, rim of {radius}: an edge of {shortest} mm");
        }
    }
}

#[test]
fn the_same_rim_with_a_bevel() {
    for edge in [2.0, 2.5, 4.0] {
        let mut part = bar(edge);
        let rim = part.edges(|p| (p.z - 30.0).abs() < 1e-6);
        let done = part.bevel(rim, 1.0);
        let wanted = lost(edge, 1.0, |t| 1.0 - t);
        let got = part.volume() - done.volume();
        assert!((got - wanted).abs() < 2e-4, "edges of {edge}: {got} and {wanted}");
    }
}

/// A prism with seven corners, whose rounding once ended as `Broken`. What goes is the length of the rim times what the
/// ball leaves along a straight edge, less what two neighbours would take twice in each corner.
#[test]
fn a_rim_with_seven_corners() {
    let corners = [(-1.0, -11.0), (11.0, -10.0), (14.0, 2.0), (1.0, 12.0), (-9.0, 10.0), (-23.0, 7.0), (-7.0, -10.0)];
    let (high, radius) = (10.144685735595164, 3.7707918923700063f64);
    let mut part = Part::prism(&[polygon(&corners)], 0.0, high);
    let edges = part.edges(|p| p.z > 10.0);
    let done = part.round(edges, radius);
    let side = |k: usize| {
        let (a, b) = (corners[k % 7], corners[(k + 1) % 7]);
        (b.0 - a.0, b.1 - a.1)
    };
    let mut wanted = 0.0;
    for k in 0..7 {
        let (a, b) = (side(k), side(k + 1));
        let bend: f64 = (a.0 * b.1 - a.1 * b.0).atan2(a.0 * b.0 + a.1 * b.1);
        wanted += a.0.hypot(a.1) * radius.powi(2) * (1.0 - PI / 4.0)
            - (bend / 2.0).tan() * radius.powi(3) * (5.0 / 3.0 - PI / 2.0);
    }
    let got = part.volume() - done.volume();
    assert!((got - wanted).abs() < 1e-5, "{got} and {wanted}");
    assert_eq!(done.topology.faces.len(), 9 + 7);
}

/// Whole rims of prisms with random corners and radii. Where every side is long enough for the ball, the volume is that
/// of the formula; elsewhere the kernel may refuse, but what it makes has to be sound.
#[test]
fn whole_rims_with_random_corners() {
    let mut seed = 12345u64;
    let mut next = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed >> 11) as f64 / (1u64 << 53) as f64
    };
    let mut made = 0;
    while made < 300 {
        let mut angles: Vec<f64> = (0..3 + (next() * 7.0) as u32).map(|_| next() * 2.0 * PI).collect();
        angles.sort_by(f64::total_cmp);
        let (a, b) = (8.0 + 20.0 * next(), 8.0 + 20.0 * next());
        let mut corners: Vec<(f64, f64)> =
            angles.iter().map(|t| ((a * t.cos()).round(), (b * t.sin()).round())).collect();
        corners.dedup();
        let count = corners.len();
        let side = |k: usize| {
            let (p, q) = (corners[k % count], corners[(k + 1) % count]);
            (q.0 - p.0, q.1 - p.1)
        };
        let turn = |k: usize| {
            let (p, q) = (side(k + count - 1), side(k));
            (p.0 * q.1 - p.1 * q.0, p.0 * q.0 + p.1 * q.1)
        };
        if count < 3 || corners[0] == corners[count - 1] || (0..count).any(|k| turn(k).0 <= 1e-9) {
            continue;
        }
        let (radius, high) = (0.3 + 4.0 * next(), 5.0 + 10.0 * next());
        let half = |k: usize| (turn(k).0.atan2(turn(k).1) / 2.0).tan();
        let (mut wanted, mut room) = (0.0, f64::MAX);
        for k in 0..count {
            let long = side(k).0.hypot(side(k).1);
            wanted += long * radius.powi(2) * (1.0 - PI / 4.0) - half(k) * radius.powi(3) * (5.0 / 3.0 - PI / 2.0);
            room = room.min(long - radius * (half(k) + half((k + 1) % count)));
        }
        let mut part = Part::prism(&[polygon(&corners)], 0.0, high);
        let rim = part.edges(|p| p.z == high);
        match part.try_round(rim, radius) {
            Ok(done) if room > 0.0 => {
                let got = part.volume() - done.volume();
                assert!((got - wanted).abs() < 1e-4, "{corners:?} {high} {radius}: {got} and {wanted}");
                made += 1;
            }
            Err(error) if room > 0.01 => panic!("{corners:?} {high} {radius}: {error}"),
            _ => {}
        }
    }
}
