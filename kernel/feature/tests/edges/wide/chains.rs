// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Chains of many short edges that bend a little from one to the next.

use crate::parts::*;
use crate::rounds::takes;
use std::f64::consts::{PI, TAU};
use std::time::Instant;

/// The rim of a prism with n equal sides. Moved inwards by s the outline loses its length times s, and at every corner
/// it gets back the square of s times the tangent of half the bend.
#[test]
fn rims_of_many_sides() {
    const BIG: f64 = 50.0;
    let radius: f64 = 2.0;
    for sides in [60, 240, 350, 357, 360, 361, 720] {
        let n = f64::from(sides);
        let at = |k: i32| (TAU * f64::from(k) / n).sin_cos();
        let points: Vec<(f64, f64)> = (0..sides).map(at).map(|(sin, cos)| (BIG * cos, BIG * sin)).collect();
        let mut part = Part::prism(&[polygon(&points)], 0.0, 10.0);
        let edges = part.edges(|p| p.z == 10.0);
        let start = Instant::now();
        let done = part.round(edges, radius);
        // Measured: 0.2 to 1.8 s; it took half a minute, or had no end, when every edge was cut by itself
        assert!(start.elapsed().as_secs() < 10, "{sides} sides take {:?}", start.elapsed());
        let length = 2.0 * n * BIG * (PI / n).sin();
        let bends = n * (PI / n).tan();
        let wanted = length * radius.powi(2) * (1.0 - PI / 4.0) - bends * radius.powi(3) * (5.0 / 3.0 - PI / 2.0);
        takes(&part, &done, wanted);
        assert_eq!(done.topology.faces.len(), part.topology.faces.len() + sides as usize);
    }
}

/// Edges that bend by half a degree and by a fifth of one, which are only a part of the rim.
#[test]
fn a_few_edges_that_hardly_bend() {
    for (sides, count) in [(720, 3), (2000, 8), (360, 40)] {
        let at = |k: i32| (TAU * f64::from(k) / f64::from(sides)).sin_cos();
        let mut points: Vec<(f64, f64)> = (0..=count).map(at).map(|(sin, cos)| (50.0 * cos, 50.0 * sin)).collect();
        points.extend([(-80.0, 60.0), (-80.0, 0.0)]);
        let mut part = Part::prism(&[polygon(&points)], 0.0, 10.0);
        let edges = part.edges(|p| p.z == 10.0 && (49.9..50.01).contains(&p.x.hypot(p.y)) && p.x > 0.0);
        assert_eq!(edges.len(), count as usize);
        let done = part.round(edges, 2.0);
        assert_eq!(done.topology.faces.len(), part.topology.faces.len() + count as usize);
    }
}
