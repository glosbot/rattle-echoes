// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Chains of lines and circles that are outer edges in one part and inner ones in another, and what is refused of them.
//! Volumes are worked out by hand. `mixed` has the chains that need the rolling ball.

use crate::parts::*;
use num::Fault;
use std::f64::consts::PI;

/// A plate whose upper edge at x = 0 is rounded with 3 mm, and a block joined to it that hangs over that edge. The foot
/// of the block runs on the top, over the rounding and down the side to z = 4. There an outer edge goes on below the
/// block. All are lines and circles.
fn hanging_block() -> Part {
    let mut plate = Part::prism(&[polygon(&[(-20.0, -15.0), (0.0, -15.0), (0.0, 15.0), (-20.0, 15.0)])], 0.0, 10.0);
    let rim = plate.edges(|p| p.z == 10.0 && p.x == 0.0);
    let mut plate = plate.round(rim, 3.0);
    let block = polygon(&[(-20.0, -8.0), (10.0, -8.0), (10.0, 0.0), (-20.0, 0.0)]);
    let block = prism(&mut plate.shapes, &[block], 4.0, 16.0);
    Part::new(plate.shapes.clone(), body::join(&plate.shapes, &[&plate.body, &block]).expect("one body"))
}

/// The three edges of the foot, and the outer one below the block.
fn foot_and_edge(part: &Part) -> [Vec<u32>; 2] {
    let foot = part.edges(|p| p.y.abs() < 1e-9 && p.x < 1e-9 && p.x > -19.9 && p.z > 4.0 && p.z < 10.0 + 1e-9);
    let edge = part.edges(|p| p.y.abs() < 1e-9 && p.x > 0.0 && p.z == 4.0);
    assert_eq!((foot.len(), edge.len()), (3, 1));
    [foot, edge]
}

/// The hollow corner of a rounding with radius r, and the distance of its middle from the edge.
fn section(r: f64) -> (f64, f64) {
    ((1.0 - PI / 4.0) * r * r, r * (10.0 - 3.0 * PI) / (12.0 - 3.0 * PI))
}

#[test]
fn foot_and_edge_of_a_hanging_block() {
    for r in [0.5, 1.0, 1.5] {
        let mut part = hanging_block();
        let [foot, edge] = foot_and_edge(&part);
        let (area, middle) = section(r);
        let adds = 20.0 * area + PI / 2.0 * (3.0 + middle) * area;
        let takes = 10.0 * area;
        let before = part.volume();
        let inner = part.round(foot.clone(), r);
        close(inner.volume() - before, adds);
        assert_eq!(inner.round_faces(), [12, 4, 0, 1]);
        let outer = part.round(edge.clone(), r);
        close(before - outer.volume(), takes);
        assert_eq!(outer.round_faces(), [12, 3, 0, 0]);
        // Together, in any order of the edges
        let mut edges = [edge, foot].concat();
        for _ in 0..2 {
            let both = part.round(edges.clone(), r);
            both.lies_on_its_surfaces();
            close(both.volume() - before, adds - takes);
            assert_eq!(both.round_faces(), [14, 5, 0, 1]);
            edges.reverse();
        }
    }
}

#[track_caller]
fn is_missing(part: &mut Part, edges: Vec<u32>, words: &[&str]) {
    let error = part.try_round(edges, 1.0).err().expect("an error");
    assert_eq!(error.fault, Fault::Missing, "{error}");
    let text = error.to_string();
    for word in words {
        assert!(text.contains(word), "{word}: {text}");
    }
}

#[test]
fn a_third_edge_at_the_corner_is_missing() {
    let mut part = hanging_block();
    let third = part.edges(|p| p.x.abs() < 1e-9 && p.z == 4.0 && p.y < 0.0 && p.y > -8.0);
    assert_eq!(third.len(), 1);
    let [foot, edge] = foot_and_edge(&part);
    let words = ["at (0.0000, 0.0000, 4.0000)", "3 edges and 3 faces", "case a", "a third edge"];
    is_missing(&mut part, [foot, edge, third].concat(), &words);
}

/// The underside of the block is as high as the plate, so it only touches the rounded rim. The two edges are one line.
#[test]
fn a_gap_without_an_angle_is_missing() {
    let mut plate = Part::prism(&[polygon(&[(-20.0, -15.0), (0.0, -15.0), (0.0, 15.0), (-20.0, 15.0)])], 0.0, 10.0);
    let rim = plate.edges(|p| p.z == 10.0 && p.x == 0.0);
    let mut plate = plate.round(rim, 3.0);
    let block = polygon(&[(-20.0, -8.0), (10.0, -8.0), (10.0, 0.0), (-20.0, 0.0)]);
    let block = prism(&mut plate.shapes, &[block], 10.0, 16.0);
    let mut part =
        Part::new(plate.shapes.clone(), body::join(&plate.shapes, &[&plate.body, &block]).expect("one body"));
    let line = part.edges(|p| p.y.abs() < 1e-9 && (p.z - 10.0).abs() < 1e-9);
    assert_eq!(line.len(), 2);
    let words = ["at (-3.0000, 0.0000, 10.0000)", "4 edges and 4 faces", "case b with a gap", "angle of 0"];
    is_missing(&mut part, line, &words);
}

/// A tunnel lies so near to an edge that the rounding of the edge cuts it open. The edges of the tunnel get material
/// first, and then the outer edge loses some: nothing of the new material may stay in the air.
#[test]
fn what_inner_edges_get_can_be_cut_off_again() {
    let (large, small) = (6.0, 0.3);
    let tunnel = hole(polygon(&[(8.0, 8.0), (9.0, 8.0), (9.0, 9.0), (8.0, 9.0)]));
    let mut part = Part::prism(&[rectangle(20.0, 20.0), tunnel], 0.0, 30.0);
    let outer = part.edges(|p| p.x == 10.0 && p.y == 10.0);
    let inner = part.edges(|p| p.z == 15.0 && p.x > 7.0 && p.x < 9.5 && p.y > 7.0 && p.y < 9.5);
    assert_eq!((outer.len(), inner.len()), (1, 4));
    // What is left of the tunnel lies within the circle of the large radius around (4, 4).
    let open = |x: f64| {
        let near = small - (x - 8.0).min(9.0 - x).min(small);
        let bend = small - (small * small - near * near).sqrt();
        let circle = 4.0 + (large * large - (x - 4.0).powi(2)).sqrt();
        ((9.0 - bend).min(circle) - 8.0 - bend).max(0.0)
    };
    let left = 400.0 - section(large).0 - sum(8.0, 9.0, open);
    for turned in [false, true] {
        let mut steps = vec![(outer.clone(), large), (inner.clone(), small)];
        if turned {
            steps.reverse();
        }
        let done = part.round_all(&steps).expect("a rounding");
        done.lies_on_its_surfaces();
        assert!((done.volume() - 30.0 * left).abs() < 1e-3, "{} and by hand {}", done.volume(), 30.0 * left);
    }
}
