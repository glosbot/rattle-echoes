// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

use super::agree;
use super::site::Sights;
use body::{Shapes, Topology};
use num::{Error, Result, Vec3};

/// The edges with everything that goes on from them without a corner, each once: first the given ones, then what
/// follows them.
pub(crate) fn chain(shapes: &Shapes, topology: &Topology, edges: &[u32]) -> Result<Vec<u32>> {
    Ok(walk(shapes, topology, edges)?.into_iter().map(|(edge, _)| edge).collect())
}

/// The chain of one edge in the order in which its edges hang together. An open one begins at the end that lies beyond
/// the start of the edge. A closed one begins with the neighbour there, and the edge is the second.
pub(crate) fn run(shapes: &Shapes, topology: &Topology, edge: u32) -> Result<Vec<u32>> {
    let found = walk(shapes, topology, &[edge])?;
    let beyond = |end| found.iter().filter(move |(_, from)| *from == end).map(|(edge, _)| *edge);
    let mut run: Vec<u32> = beyond(Some(0)).rev().collect();
    let before = run.len();
    run.push(edge);
    run.extend(beyond(Some(1)));
    if let [first, _, .., last] = run[..] {
        let corners = topology.edges[first as usize].corners.into_iter().flatten();
        let mut sights = Sights::new(shapes, topology);
        let meets = corners.map(|corner| goes_on(&mut sights, topology, last, first, corner));
        let meets = meets.collect::<Result<Vec<_>>>()?;
        if meets.contains(&true) {
            let count = run.len();
            run.rotate_left((before + count - 1) % count);
        }
    }
    Ok(run)
}

/// The chain of `edges`. With each edge that was found: at which end of a given one the way to it began.
fn walk(shapes: &Shapes, topology: &Topology, edges: &[u32]) -> Result<Vec<(u32, Option<usize>)>> {
    let mut at_corner: Vec<Vec<u32>> = vec![Vec::new(); topology.corners.len()];
    for (number, edge) in topology.edges.iter().enumerate() {
        for corner in edge.corners.into_iter().flatten() {
            if at_corner[corner as usize].last() != Some(&(number as u32)) {
                at_corner[corner as usize].push(number as u32);
            }
        }
    }
    let mut taken = vec![false; topology.edges.len()];
    let mut found = Vec::new();
    for edge in edges {
        let Some(known) = taken.get_mut(*edge as usize) else {
            return Err(Error::argument(format!("the body has {} edges and none with the number {edge}", taken.len())));
        };
        if !*known {
            *known = true;
            found.push((*edge, None));
        }
    }
    let mut sights = Sights::new(shapes, topology);
    let mut next = 0;
    while next < found.len() {
        let (edge, from) = found[next];
        next += 1;
        for (end, corner) in topology.edges[edge as usize].corners.into_iter().flatten().enumerate() {
            for other in &at_corner[corner as usize] {
                if !taken[*other as usize] && goes_on(&mut sights, topology, edge, *other, corner)? {
                    taken[*other as usize] = true;
                    found.push((*other, from.or(Some(end))));
                }
            }
        }
    }
    Ok(found)
}

/// Do two edges have the same direction at a common corner, and the same two sides?
fn goes_on(sights: &mut Sights, topology: &Topology, one: u32, other: u32, corner: u32) -> Result<bool> {
    let away = |edge: u32| -> Option<(Vec3, f64)> {
        let known = &topology.edges[edge as usize];
        let end = known.corners?.iter().position(|c| *c == corner)?;
        let at = [known.curve.start, known.curve.end][end];
        let along = known.curve.curve.tangent(at)?;
        Some((if (known.curve.end < known.curve.start) == (end == 0) { -along } else { along }, at))
    };
    let (Some((here, at)), Some((there, other_at))) = (away(one), away(other)) else {
        return Ok(false);
    };
    if !agree(here, -there) {
        return Ok(false);
    }
    if [one, other].iter().any(|edge| topology.edges[*edge as usize].faces.len() != 2) {
        return Ok(true);
    }
    let sides = sights.at(one, at)?.out;
    let others = sights.at(other, other_at)?.out;
    let same = |a: usize, b: usize| agree(sides[0], others[a]) && agree(sides[1], others[b]);
    Ok(same(0, 1) || same(1, 0))
}
