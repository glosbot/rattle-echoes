// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! From the edges of a border in any order to closed chains, and from faces to shells.

use crate::exact::{Body, Loop, Side};
use std::collections::BTreeMap;

/// An edge as a face uses it.
#[derive(Clone, Copy, Debug)]
pub struct Use {
    /// The edge and the direction in which the border walks it.
    pub side: Side,
    /// Where the walk begins and ends in u and v, when the file says it.
    pub at: Option<[[f64; 2]; 2]>,
}

/// The corners between which a side runs.
pub fn ends(body: &Body, side: Side) -> [u32; 2] {
    let edge = &body.edges[side.edge as usize];
    if side.forward { [edge.start, edge.end] } else { [edge.end, edge.start] }
}

/// The chains in which sides follow each other. They stay as they are when each begins where the one before ends;
/// otherwise each goes on with one that begins there, and where several do, with the one whose u and v fit best. The
/// error is the number of an edge behind which nothing goes on.
pub fn chains(body: &Body, uses: &[Use]) -> Result<Vec<Vec<Side>>, u32> {
    let follows = |a: &Use, b: &Use| ends(body, a.side)[1] == ends(body, b.side)[0];
    if (0..uses.len()).all(|i| follows(&uses[i], &uses[(i + 1) % uses.len()])) {
        return Ok(if uses.is_empty() { Vec::new() } else { vec![uses.iter().map(|one| one.side).collect()] });
    }
    let away = |a: &Use, b: &Use| match (a.at, b.at) {
        (Some([_, p]), Some([q, _])) => (p[0] - q[0]).hypot(p[1] - q[1]),
        _ => 0.0,
    };
    let mut from: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
    for (i, one) in uses.iter().enumerate() {
        from.entry(ends(body, one.side)[0]).or_default().push(i);
    }
    let mut used = vec![false; uses.len()];
    let mut result = Vec::new();
    for first in 0..uses.len() {
        if used[first] {
            continue;
        }
        used[first] = true;
        let (mut chain, mut last) = (vec![uses[first].side], first);
        loop {
            let here = ends(body, uses[last].side)[1];
            let open = || from.get(&here).into_iter().flatten().copied().filter(|&i| !used[i]);
            let next = open().min_by(|&a, &b| {
                // In the order of the file where nothing tells them apart
                let order = |i: usize| (i + uses.len() - last) % uses.len();
                let gap = |i: usize| away(&uses[last], &uses[i]);
                gap(a).total_cmp(&gap(b)).then(order(a).cmp(&order(b)))
            });
            let closes = here == ends(body, uses[first].side)[0];
            match next {
                Some(next) if !closes || away(&uses[last], &uses[next]) < away(&uses[last], &uses[first]) => {
                    used[next] = true;
                    chain.push(uses[next].side);
                    last = next;
                }
                _ if closes => break,
                _ => return Err(uses[last].side.edge),
            }
        }
        result.push(chain);
    }
    Ok(result)
}

/// How many more walks go forwards than back along each edge of some faces.
pub fn balance(body: &Body, faces: &[u32]) -> BTreeMap<u32, i32> {
    let mut result = BTreeMap::new();
    for &face in faces {
        for border in &body.faces[face as usize].loops {
            let Loop::Edges(sides) = border else { continue };
            for side in sides {
                *result.entry(side.edge).or_insert(0) += if side.forward { 1 } else { -1 };
            }
        }
    }
    result
}

/// The largest distance between a corner and the end of an edge there, in millimetres.
pub fn gap(body: &Body) -> f64 {
    let far = |edge: &crate::exact::Edge| {
        let corners = [edge.start, edge.end].map(|corner| body.corners[corner as usize]);
        (edge.curve.start_point() - corners[0]).length().max((edge.curve.end_point() - corners[1]).length())
    };
    body.edges.iter().map(far).fold(0.0, f64::max)
}

/// Walks a border the other way.
pub fn turn(border: &mut Loop) {
    if let Loop::Edges(sides) = border {
        sides.reverse();
        sides.iter_mut().for_each(|side| side.forward = !side.forward);
    }
}
