// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A ring that parts into two branches: lofts that run into a revolved band with the same section, so that for a while
//! three skins are less than their facets are fine apart, and in two planes the same.

use crate::shapes::*;
use body::{Body, Shapes, Topology, intersect, join, measure, rough, topology};
use feature::{Axis, Revolve, revolve};
use geom::Frame;
use num::Vec3;
use sketch::Border;
use std::f64::consts::TAU;

/// The middle of the band runs at this distance around the axis.
const RADIUS: f64 = 12.0;
/// Half the angle over which the band is open.
const OPEN: f64 = 0.5;
/// So far the branches go into the band, as an angle.
const INTO: f64 = 0.03;

/// The section of the ring at an angle, so much higher or lower.
fn section(angle: f64, height: f64) -> (Frame, Vec<Border>) {
    let out = v(angle.cos(), angle.sin());
    let place = Frame::new(out * RADIUS + Vec3::Z * height, out.cross(Vec3::Z), out).expect("a frame");
    (place, vec![closed_spline(&ellipse_points(0.45, 0.6, 0.0, 24))])
}

fn band(shapes: &mut Shapes) -> Body {
    let (place, borders) = section(OPEN, 0.0);
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    let step = Revolve { place, borders: &borders, axis, start: 0.0, end: TAU - 2.0 * OPEN, solid: true };
    revolve(shapes, &step).expect("a band")
}

/// One of the two branches, which goes up or down by `height`.
fn branch(shapes: &mut Shapes, height: f64) -> Body {
    let mut sections = vec![section(-OPEN - INTO, 0.0)];
    for i in 0..=12 {
        let part = i as f64 / 12.0;
        sections.push(section(OPEN * (2.0 * part - 1.0), height * (1.0 - (TAU * part).cos()) / 2.0));
    }
    sections.push(section(OPEN + INTO, 0.0));
    solid(shapes, &sections)
}

/// Whether all corners lie in the planes where the band or the branches end: only there one skin can go over into another
/// one at a corner. No edge is shorter than the way between two of these planes.
fn is_clean(found: &Topology) -> bool {
    let is_at_end = |p: &Vec3| {
        let angle = p.y.atan2(p.x).abs();
        (angle - OPEN).abs().min((angle - OPEN - INTO).abs()) < 1e-7
    };
    found.corners.iter().all(is_at_end) && found.edges.iter().all(|edge| edge.length > 0.9 * INTO * RADIUS)
}

/// The volume of two bodies in one, less than that of both by what they have in common.
fn is_whole(shapes: &Shapes, parts: [&Body; 2], whole: &Body) -> bool {
    let size = |body: &Body| measure(shapes, body).expect("a size").volume;
    let common = intersect(shapes, parts[0], parts[1]).expect("a common part");
    (size(whole) + size(&common) - size(parts[0]) - size(parts[1])).abs() < 1e-6
}

#[test]
fn a_ring_that_parts_into_two_branches() {
    let mut shapes = Shapes::default();
    let band = band(&mut shapes);
    let [up, down] = [1.5, -1.5].map(|height| branch(&mut shapes, height));

    let ring = join(&shapes, &[&band, &up]).expect("a ring");
    let found = topology(&shapes, &ring).expect("faces");
    // At each end of the branch the skins of both cross in two lines between two planes
    assert_eq!([found.faces.len(), found.edges.len(), found.corners.len()], [2, 8, 8]);
    assert!(is_clean(&found) && is_whole(&shapes, [&band, &up], &ring));
    assert_eq!(rough(&shapes, &[&band, &up], &ring), None);

    let whole = join(&shapes, &[&ring, &down]).expect("a ring");
    let found = topology(&shapes, &whole).expect("faces");
    // The band, the middle of each branch, and between the planes a piece of each at both ends
    assert_eq!([found.faces.len(), found.edges.len(), found.corners.len()], [7, 16, 10]);
    assert!(is_clean(&found));
    assert_eq!(rough(&shapes, &[&ring, &down], &whole), None);
}
