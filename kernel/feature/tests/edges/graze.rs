// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A thin rod that comes out of a round bar at a small angle. Around its highest line, the edge between the two turns more
//! tightly than their facets are fine.

use crate::parts::*;
use body::Shapes;
use geom::Frame;
use num::Vec3;
use std::f64::consts::{PI, TAU};

const BAR: f64 = 1.5;
const ROD: f64 = 0.1;

/// The bar stands along z. The rod runs along x, with its highest line this far under the side of the bar at x = 0.
fn grazed(under: f64) -> Part {
    let mut shapes = Shapes::default();
    let bar = prism(&mut shapes, &[circle(0.0, 0.0, BAR)], -1.0, 1.0);
    let along = Frame::new(v(0.0, BAR - under - ROD, 0.0), Vec3::X, v(0.0, 0.8, 0.6)).expect("a frame");
    let rod = placed(&mut shapes, along, &[circle(0.0, 0.0, ROD)], -1.2, 1.2);
    Part::new(shapes.clone(), body::join(&shapes, &[&bar, &rod]).expect("a body"))
}

#[test]
fn the_rim_of_a_bar_with_a_rod_that_comes_out_at_a_small_angle() {
    const RADIUS: f64 = 0.2;
    // The rounding takes a square less a quarter of a circle, turned around the axis of the bar
    let square = (BAR * BAR - (BAR - RADIUS).powi(2)) / 2.0 * RADIUS;
    let quarter = PI * RADIUS * RADIUS / 4.0 * (BAR - RADIUS + 4.0 * RADIUS / (3.0 * PI));
    for under in [0.02, 0.01, 0.006, 0.004, 0.003, 0.0025] {
        let mut part = grazed(under);
        assert_eq!((part.topology.faces.len(), part.topology.edges.len()), (7, 6), "{under} mm under the side");
        let rim = part.edges(|p| p.z == 1.0);
        let done = part.round(rim, RADIUS);
        assert_eq!((done.topology.faces.len(), done.topology.edges.len()), (8, 7), "{under} mm under the side");
        let taken = part.volume() - done.volume();
        assert!((taken - TAU * (square - quarter)).abs() < 1e-8, "{under}: {taken}");
    }
}
