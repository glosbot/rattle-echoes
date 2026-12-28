// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

use crate::parts::*;
use feature::{tangent_chain, tangent_run};
use std::f64::consts::TAU;

#[test]
fn a_chain_runs_around_rounded_corners_and_stops_at_sharp_ones() {
    let part = Part::prism(&[rounded(20.0, 30.0, 3.0)], 0.0, 10.0);
    let top = part.edges(|p| p.z == 10.0);
    let mut chain = tangent_chain(&part.shapes, &part.topology, &top[..1]).unwrap();
    assert_eq!(chain[0], top[0]);
    chain.sort_unstable();
    assert_eq!(chain, top);
    // Upright, a flat side goes on into a round one, but the edge between them does not go on.
    let upright = part.edges(|p| p.z == 5.0);
    assert_eq!(tangent_chain(&part.shapes, &part.topology, &upright[..1]).unwrap(), upright[..1]);

    let part = Part::prism(&[rectangle(20.0, 30.0)], 0.0, 10.0);
    assert_eq!(tangent_chain(&part.shapes, &part.topology, &[3, 1, 3]).unwrap(), [3, 1]);
}

/// Do two edges have a common corner?
fn meet(part: &Part, one: u32, other: u32) -> bool {
    let corners = |edge: u32| part.topology.edges[edge as usize].corners.into_iter().flatten();
    corners(one).any(|corner| corners(other).any(|same| same == corner))
}

#[test]
fn a_closed_run_goes_once_around_and_has_its_edge_in_the_second_place() {
    let part = Part::prism(&[rounded(20.0, 30.0, 3.0)], 0.0, 10.0);
    for edge in part.edges(|p| p.z == 10.0) {
        let run = tangent_run(&part.shapes, &part.topology, edge).unwrap();
        assert_eq!((run.len(), run[1]), (8, edge));
        assert!((0..8).all(|i| meet(&part, run[i], run[(i + 1) % 8])), "{run:?}");
        let mut chain = tangent_chain(&part.shapes, &part.topology, &[edge]).unwrap();
        let mut same = run;
        (chain.sort_unstable(), same.sort_unstable());
        assert_eq!(same, chain);
    }
}

/// One corner of the plate stays sharp, so the run begins and ends there, whichever edge it is asked from.
#[test]
fn an_open_run_goes_from_end_to_end() {
    let quarter = TAU / 4.0;
    let border = outline(vec![
        line(v(0.0, 0.0, 0.0), v(17.0, 0.0, 0.0)),
        arc(17.0, 3.0, 3.0, 3.0 * quarter, 4.0 * quarter),
        line(v(20.0, 3.0, 0.0), v(20.0, 27.0, 0.0)),
        arc(17.0, 27.0, 3.0, 0.0, quarter),
        line(v(17.0, 30.0, 0.0), v(3.0, 30.0, 0.0)),
        arc(3.0, 27.0, 3.0, quarter, 2.0 * quarter),
        line(v(0.0, 27.0, 0.0), v(0.0, 0.0, 0.0)),
    ]);
    let part = Part::prism(&[border], 0.0, 10.0);
    let top = part.edges(|p| p.z == 10.0);
    assert_eq!(top.len(), 7);
    let runs: Vec<Vec<u32>> =
        top.iter().map(|edge| tangent_run(&part.shapes, &part.topology, *edge).unwrap()).collect();
    for run in &runs {
        assert!(run.len() == 7 && run.windows(2).all(|pair| meet(&part, pair[0], pair[1])), "{run:?}");
        assert!(*run == runs[0] || run.iter().rev().eq(&runs[0]), "{run:?} {:?}", runs[0]);
    }
    let upright = part.edges(|p| p.z == 5.0);
    assert_eq!(tangent_run(&part.shapes, &part.topology, upright[0]).unwrap(), upright[..1]);
    assert!(tangent_run(&part.shapes, &part.topology, 99).is_err());
}
