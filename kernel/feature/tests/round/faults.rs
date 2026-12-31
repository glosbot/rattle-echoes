// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Faults of `delete_face` and `replace_face` where roundings run into each other, each with the smallest input that showed
//! it.

use crate::parts::{Part, circle, close, polygon, prism, rounded, v};
use body::{Shapes, cut, join};
use feature::{BevelSize, Target, delete_face, replace_face};
use geom::{Curve, Frame, Surface};
use std::f64::consts::PI;

/// A block with a round boss on it, and a bore through both where asked for.
fn block_with_boss(low: (f64, f64), high: (f64, f64), z: f64, boss: f64, bore: Option<f64>, bevel: f64) -> Part {
    let mut shapes = Shapes::default();
    let border = polygon(&[(low.0, low.1), (high.0, low.1), (high.0, high.1), (low.0, high.1)]);
    let block = prism(&mut shapes, &[border], 0.0, z);
    let block = if bevel > 0.0 {
        let mut part = Part::new(shapes, block);
        let upright = part.edges(|p| (p.z - z / 2.0).abs() < 1.0);
        let made = part.try_bevel(upright, BevelSize::Equal(bevel)).expect("bevels");
        shapes = made.shapes;
        made.body
    } else {
        block
    };
    let pin = prism(&mut shapes, &[circle(0.0, -14.0, boss)], z - 1.0, z + 10.0);
    let mut body = join(&shapes, &[&block, &pin]).expect("one body");
    if let Some(bore) = bore {
        let drill = prism(&mut shapes, &[circle(0.0, -14.0, bore)], -5.0, z + 20.0);
        body = cut(&shapes, &body, &[&drill]).expect("a bore");
    }
    Part::new(shapes, body)
}

/// Rounds the straight edges at the bottom and the top of the block and the foot of the boss, and takes the roundings
/// away again.
fn round_and_back(part: &mut Part, z: f64, radius: f64) {
    let edges = part.edges(|p| {
        let foot = (p.x.hypot(p.y + 14.0) - 5.5) > 1e-6 && (p.z - z).abs() < 1e-6;
        let below = p.z.abs() < 1e-6 && p.x.hypot(p.y + 14.0) > 5.5;
        foot || below
    });
    let mut round = part.round(edges, radius);
    let known: Vec<_> =
        part.topology.faces.iter().map(|face| part.shapes.surfaces[face.surface as usize].clone()).collect();
    let new = |face: &body::Face| {
        let own = &round.shapes.surfaces[face.surface as usize];
        !known.iter().any(|old| old.same(own).is_some())
    };
    let faces: Vec<u32> = (0..).zip(&round.topology.faces).filter(|(_, face)| new(face)).map(|(n, _)| n).collect();
    let sharp = delete_face(&mut round.shapes, &round.body, &round.topology, &faces);
    let sharp = Part::new(round.shapes, sharp.expect("the body without its roundings"));
    close(sharp.volume(), part.volume());
    assert_eq!(sharp.topology.faces.len(), part.topology.faces.len());
    assert_eq!(sharp.topology.edges.len(), part.topology.edges.len());
}

#[test]
fn roundings_that_run_into_each_other() {
    round_and_back(&mut block_with_boss((-18.0, -34.0), (18.0, 30.0), 24.0, 14.0, Some(5.0), 0.0), 24.0, 2.5);
}

#[test]
fn the_same_with_bevelled_edges() {
    round_and_back(&mut block_with_boss((-18.0, -34.0), (18.0, 30.0), 24.0, 14.0, Some(5.0), 6.0), 24.0, 2.5);
}

#[test]
fn roundings_that_only_touch() {
    round_and_back(&mut block_with_boss((-18.0, -39.0), (18.0, 11.0), 10.0, 13.0, None, 0.0), 10.0, 2.5);
}

#[test]
fn roundings_that_stay_apart() {
    round_and_back(&mut block_with_boss((-18.0, -34.0), (18.0, 30.0), 24.0, 8.0, Some(5.0), 0.0), 24.0, 2.5);
}

/// A plate whose flat bottom becomes a part of a cylinder of 50 along x at z = -50.
fn hollow_plate(corner: f64, holes: bool) {
    let mut borders = vec![rounded(96.0, 66.0, corner)];
    let places = [(32.0, 20.0), (-32.0, 20.0), (-32.0, -20.0), (32.0, -20.0)];
    if holes {
        borders.extend(places.map(|(x, y)| crate::parts::hole(circle(x, y, 5.5))));
    }
    let mut part = Part::prism(&borders, 0.0, 10.0);
    let bottom = crate::rules::face(&part, 0.0, 0.0, 0.0);
    let frame = Frame { origin: v(0.0, 0.0, -50.0), x: v(0.0, 1.0, 0.0), y: v(0.0, 0.0, 1.0), z: v(1.0, 0.0, 0.0) };
    let surface = Surface::Cylinder { frame, radius: 50.0 };
    let body = replace_face(&mut part.shapes, &part.body, &part.topology, &[bottom], Target::Surface(&surface));
    let made = Part::new(part.shapes.clone(), body.expect("a hollow plate"));
    // The part of the area at each y, times the height of the plate there
    let count = 400_000;
    let step = 66.0 / f64::from(count);
    let mut wanted = 0.0;
    for k in 0..count {
        let y = -33.0 + (f64::from(k) + 0.5) * step;
        let beyond = (y.abs() - (33.0 - corner)).max(0.0);
        let mut wide = 96.0 - 2.0 * (corner - (corner * corner - beyond * beyond).sqrt());
        if holes && (y.abs() - 20.0).abs() < 5.5 {
            wide -= 4.0 * (5.5f64.powi(2) - (y.abs() - 20.0).powi(2)).sqrt();
        }
        wanted += wide * (10.0 + 50.0 - (2500.0 - y * y).sqrt()) * step;
    }
    assert!((made.volume() - wanted).abs() < 0.02, "{} and by hand {wanted}", made.volume());
    assert_eq!(made.topology.faces.len(), part.topology.faces.len());
}

#[test]
fn a_flat_face_by_a_cylinder_below_round_corners() {
    for corner in [6.0, 12.0, 16.0, 20.0] {
        hollow_plate(corner, false);
    }
}

#[test]
fn the_same_with_holes() {
    for corner in [6.0, 12.0, 16.0, 20.0] {
        hollow_plate(corner, true);
    }
}

/// A star with five lobes, each blunt with three facets, a round hub on it and a bore through both, bevelled and rounded:
/// the knob of the catalog, which was refused at some sizes of its roundings between others that worked.
fn knob(round: f64) {
    let (half, tip, end, thick) = (16.0, 52.0, 10.0, 20.0);
    let turn = 2.0 * PI / 5.0;
    let mut corners = Vec::new();
    for lobe in 0..5 {
        let angle = -PI / 2.0 + turn * f64::from(lobe);
        let (sin, cos) = angle.sin_cos();
        for (out, side) in [(tip - end, -half), (tip, -half / 2.0), (tip, half / 2.0), (tip - end, half)] {
            corners.push((out * cos - side * sin, out * sin + side * cos));
        }
        let root = half / (turn / 2.0).sin();
        let (sin, cos) = (angle + turn / 2.0).sin_cos();
        corners.push((root * cos, root * sin));
    }
    let mut shapes = Shapes::default();
    let star = prism(&mut shapes, &[polygon(&corners)], 0.0, thick);
    let hub = prism(&mut shapes, &[circle(0.0, 0.0, 16.0)], thick - 1.0, thick + 16.0);
    let solid = join(&shapes, &[&star, &hub]).expect("one body");
    let drill = prism(&mut shapes, &[circle(0.0, 0.0, 7.0)], -1.0, thick + 17.0);
    let mut plain = Part::new(shapes.clone(), cut(&shapes, &solid, &[&drill]).expect("a bore"));
    let straight = |edge: &body::Edge| matches!(edge.curve.curve, Curve::Line { .. });
    let ends = |edge: &body::Edge| [edge.curve.start_point(), edge.curve.end_point()];
    let ring = |edge: &body::Edge, z: f64| {
        !straight(edge) && ends(edge).iter().all(|p| (p.z - z).abs() < 1e-6 && (p.x.hypot(p.y) - 16.0).abs() < 1e-6)
    };
    let choose = |part: &Part, wanted: &dyn Fn(&body::Edge) -> bool| -> Vec<u32> {
        (0..).zip(&part.topology.edges).filter(|(_, edge)| wanted(edge)).map(|(number, _)| number).collect()
    };
    let upright = |edge: &body::Edge| straight(edge) && (ends(edge)[0].z - ends(edge)[1].z).abs() > 1.0;
    let edges = choose(&plain, &|edge| upright(edge) || ring(edge, thick + 16.0));
    let mut bevelled = plain.bevel(edges, 4.0);
    let level = |edge: &body::Edge, z: f64| ends(edge).iter().all(|p| (p.z - z).abs() < 1e-6);
    let edges = choose(&bevelled, &|edge| {
        straight(edge) && !upright(edge) && (level(edge, 0.0) || level(edge, thick)) || ring(edge, thick)
    });
    let mut full = bevelled.round(edges, round);
    let new = |full: &Part, before: &Part| -> Vec<u32> {
        let old = |face: &body::Face| {
            let own = &full.shapes.surfaces[face.surface as usize];
            before.topology.faces.iter().any(|f| before.shapes.surfaces[f.surface as usize].same(own).is_some())
        };
        (0..).zip(&full.topology.faces).filter(|(_, face)| !old(face)).map(|(number, _)| number).collect()
    };
    let faces = new(&full, &bevelled);
    let sharp = delete_face(&mut full.shapes, &full.body, &full.topology, &faces).expect("without its roundings");
    let mut sharp = Part::new(full.shapes, sharp);
    close(sharp.volume(), bevelled.volume());
    let faces = new(&sharp, &plain);
    let last = delete_face(&mut sharp.shapes, &sharp.body, &sharp.topology, &faces).expect("without its bevels");
    close(Part::new(sharp.shapes, last).volume(), plain.volume());
}

#[test]
fn a_knob_with_any_size_of_its_roundings() {
    let mut wrong = Vec::new();
    for round in [1.17, 1.33, 1.501, 1.67, 1.8, 1.82, 1.85, 2.0, 2.5, 3.0] {
        let done = std::panic::catch_unwind(|| knob(round));
        if done.is_err() {
            wrong.push(round);
        }
    }
    assert!(wrong.is_empty(), "wrong at {wrong:?}");
}
