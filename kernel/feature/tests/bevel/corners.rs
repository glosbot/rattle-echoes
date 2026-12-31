// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Corners of three bevels, and steps between bevels of different sizes.

use crate::clean;
use crate::parts::*;
use body::{Body, Shapes};
use feature::{Bevel, BevelCorner, BevelSize, chamfer, chamfer_with};
use num::Result;
use sketch::Border;

const TOP: f64 = 10.0;

fn with(part: &mut Part, edges: Vec<u32>, d: f64, corner: BevelCorner) -> Result<Part> {
    let bevel = Bevel { edges, size: BevelSize::Equal(d) };
    let body: Body = chamfer_with(&mut part.shapes, &part.body, &part.topology, &[bevel], corner)?;
    Ok(Part::new(Shapes::clone(&part.shapes), body))
}

/// The upper half of a ring, seen along its axis.
fn half_ring(outer: f64, bore: f64) -> Border {
    let turn = std::f64::consts::PI;
    outline(vec![
        arc(0.0, 0.0, outer, 0.0, turn),
        line(v(-outer, 0.0, 0.0), v(-bore, 0.0, 0.0)),
        arc(0.0, 0.0, bore, turn, 0.0),
        line(v(bore, 0.0, 0.0), v(outer, 0.0, 0.0)),
    ])
}

#[test]
fn all_edges_of_a_box_with_each_corner() {
    let d: f64 = 2.0;
    let length = 4.0 * (20.0 + 30.0 + TOP);
    // What is left of the cube at a corner. The patch takes a 90th of the block over the three mitre edges: with the
    // tip of the cube as origin, the mitre is at (d/2, d/2, d/2) and the edges lead from there to (d, d, 0) and the like.
    let block = (d / 2.0).powi(3) * 4.0;
    let left = [d.powi(3) / 6.0, d.powi(3) / 4.0, d.powi(3) / 4.0 - block / 90.0];
    for (corner, left, faces) in
        [(BevelCorner::Tip, left[0], 26), (BevelCorner::Mitre, left[1], 18), (BevelCorner::Soft, left[2], 26)]
    {
        let mut part = Part::prism(&[rectangle(20.0, 30.0)], 0.0, TOP);
        let done = with(&mut part, (0..12).collect(), d, corner).unwrap();
        close(done.volume(), 6000.0 - (length - 24.0 * d) * d * d / 2.0 - 8.0 * (d.powi(3) - left));
        assert_eq!(done.topology.faces.len(), faces, "{corner:?}");
        clean(&done);
    }
}

#[test]
fn half_a_cylinder() {
    let (radius, d) = (12.0, 1.5);
    let mut part = Part::prism(&[half(radius)], 0.0, TOP);
    // The straight edges between the flat and the round wall
    let edges = part.edges(|p| p.y.abs() < 1e-9 && p.z == TOP / 2.0);
    assert_eq!(edges.len(), 2);
    let done = part.bevel(edges, d);
    let turn = 2.0 * (d / 2.0 / radius).asin();
    let section = d * d * (turn / 2.0).cos() / 2.0 + radius * radius * (turn - turn.sin()) / 2.0;
    let half = std::f64::consts::PI * radius * radius / 2.0;
    close(done.volume(), TOP * (half - 2.0 * section));
    clean(&done);
    let all = (0..part.topology.edges.len() as u32).collect::<Vec<_>>();
    let tip = with(&mut part, all.clone(), d, BevelCorner::Tip).unwrap();
    let mitre = with(&mut part, all, d, BevelCorner::Mitre).unwrap();
    assert_eq!((tip.topology.faces.len(), mitre.topology.faces.len()), (4 + 6 + 4, 4 + 6));
    clean(&tip);
}

/// A half ring, the cap of a bearing: at its bore the wall bends towards the bevels.
#[test]
fn half_a_ring() {
    let (outer, bore, d) = (22.0, 11.0, 1.5);
    let mut part = Part::prism(&[half_ring(outer, bore)], 0.0, 24.0);
    let all = (0..part.topology.edges.len() as u32).collect::<Vec<_>>();
    assert_eq!(all.len(), 12);
    let tip = with(&mut part, all.clone(), d, BevelCorner::Tip).unwrap();
    assert_eq!((tip.topology.faces.len(), tip.topology.edges.len()), (6 + 12 + 8, 48));
    clean(&tip);
    let mitre = with(&mut part, all, d, BevelCorner::Mitre).unwrap();
    assert_eq!((mitre.topology.faces.len(), mitre.topology.edges.len()), (6 + 12, 48));
    clean(&mitre);
}

#[test]
fn lines_and_arcs_of_different_sizes() {
    let mut part = Part::prism(&[rounded(20.0, 30.0, 4.0)], 0.0, TOP);
    let edges = part.edges(|p| p.z == TOP);
    let round = |edge: &u32| part.topology.edges[*edge as usize].length < 7.0;
    let (arcs, lines): (Vec<u32>, Vec<u32>) = edges.into_iter().partition(round);
    assert_eq!((arcs.len(), lines.len()), (4, 4));
    let bevels =
        [Bevel { edges: lines, size: BevelSize::Equal(2.0) }, Bevel { edges: arcs, size: BevelSize::Equal(1.0) }];
    let whole = part.volume();
    let body = chamfer(&mut part.shapes, &part.body, &part.topology, &bevels).unwrap();
    let done = Part::new(part.shapes.clone(), body);
    // Lines of 12 and 22 mm; around the axis of an arc the middle of the triangle lies a third of 1 mm inside
    let arcs = std::f64::consts::TAU * (4.0 - 1.0 / 3.0) * 0.5;
    close(whole - done.volume(), 2.0 * (12.0 + 22.0) * 2.0 + arcs);
    assert_eq!(done.topology.faces.len(), 10 + 8 + 8);
    clean(&done);
}
