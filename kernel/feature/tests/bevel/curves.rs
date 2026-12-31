// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Bevels along ellipses and splines. A rim of the length L around an upright prism loses b·(L·a/2 - π·a²/3), and that of
//! a hole b·(L·a/2 + π·a²/3), with a on top and b on the wall (Pappus, with the bends of the outline cancelling out).

use crate::clean;
use crate::parts::*;
use feature::BevelSize;
use geom::{Curve, Frame, Segment, Spline};
use sketch::Border;
use std::f64::consts::{PI, TAU};

const TOP: f64 = 10.0;

fn ellipse(major: f64, minor: f64) -> Border {
    outline(vec![Segment { curve: Curve::Ellipse { frame: Frame::WORLD, major, minor }, start: 0.0, end: TAU }])
}

fn length(curve: impl Fn(f64) -> f64) -> f64 {
    sum(0.0, TAU, curve)
}

fn around(major: f64, minor: f64) -> f64 {
    length(|t| (major * t.sin()).hypot(minor * t.cos()))
}

/// A closed curve that bends both ways.
fn bean() -> Border {
    let points: Vec<_> = (0..24)
        .map(|i| {
            let t = TAU * f64::from(i) / 24.0;
            let r = 12.0 + 3.0 * (2.0 * t).cos() + 2.0 * t.cos();
            v(r * t.cos(), r * t.sin(), 0.0)
        })
        .collect();
    let curve = Spline::through_closed(&points).unwrap();
    let (start, end) = curve.domain();
    outline(vec![Segment { curve: Curve::Spline(curve.into()), start, end }])
}

fn rim(length: f64, a: f64, b: f64) -> f64 {
    b * (length * a / 2.0 - PI * a * a / 3.0)
}

#[test]
fn around_an_ellipse() {
    let mut part = Part::prism(&[ellipse(15.0, 9.0)], 0.0, TOP);
    let edges = part.edges(|p| (p.z - TOP).abs() < 1e-9);
    assert_eq!(edges.len(), 1);
    let done = part.bevel(edges, 1.5);
    close(part.volume() - done.volume(), rim(around(15.0, 9.0), 1.5, 1.5));
    clean(&done);
    assert_eq!(done.topology.faces.len(), 4);
}

#[test]
fn around_a_hole_with_two_distances_and_an_angle() {
    let mut part = Part::prism(&[rectangle(50.0, 40.0), hole(ellipse(15.0, 9.0))], 0.0, TOP);
    let edges = part.edges(|p| p.z == TOP && p.x.abs() < 16.0 && p.y.abs() < 16.0);
    assert_eq!(edges.len(), 1);
    let whole = part.volume();
    let top_first = part.topology.faces[part.topology.edges[edges[0] as usize].faces[0] as usize].centre.z > TOP - 1e-6;
    let taken = |a: f64, b: f64| b * (around(15.0, 9.0) * a / 2.0 + PI * a * a / 3.0);
    let done = part.try_bevel(edges.clone(), BevelSize::Two { first: 2.0, second: 1.0, flipped: !top_first }).unwrap();
    close(whole - done.volume(), taken(2.0, 1.0));
    let steep = BevelSize::Angle { first: 1.5, angle: PI / 3.0, flipped: !top_first };
    let done = part.try_bevel(edges, steep).unwrap();
    close(whole - done.volume(), taken(1.5, 1.5 * (PI / 3.0).tan()));
}

#[test]
fn around_a_bean() {
    let mut part = Part::prism(&[bean()], 0.0, TOP);
    let edges = part.edges(|p| (p.z - TOP).abs() < 1e-9);
    let length = part.topology.edges[edges[0] as usize].length;
    let whole = part.volume();
    let done = part.bevel(edges, 1.0);
    close(whole - done.volume(), rim(length, 1.0, 1.0));
    clean(&done);
}
