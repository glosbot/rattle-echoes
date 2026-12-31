// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Edges that are chosen by a rule.

use crate::chamfer::edges::Sights;
use body::{Shapes, Topology};
use num::{Error, Result};

/// Which edges of a body are meant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rule<'a> {
    /// All around a face and around its holes, by its number in the topology.
    Face(u32),
    /// Where a face of the first group meets one of the second.
    Between(&'a [u32], &'a [u32]),
    /// Those with material inside and air around them.
    Outer,
    /// Those with air inside and material around them.
    Inner,
    /// Outer and inner ones.
    All,
}

/// The numbers of the edges that a rule means, in rising order. Edges at which two faces go on into each other are left
/// out, because there is nothing to round.
///
/// An edge that is an outer one in one part and an inner one in another counts by its middle. The list may be empty: a
/// block has no inner edges.
///
/// Refused: a face that the body does not have, a group without a face, a face in both groups, and for `Outer` and `Inner`
/// a surface body, because a free border has no second face.
pub fn edges_by_rule(shapes: &Shapes, topology: &Topology, rule: &Rule) -> Result<Vec<u32>> {
    match rule {
        Rule::Face(face) => known(topology, &[*face])?,
        Rule::Between(one, other) => {
            known(topology, one)?;
            known(topology, other)?;
            if let Some(face) = one.iter().find(|face| other.contains(face)) {
                return Err(Error::argument(format!("face {face} is in both groups")));
            }
        }
        Rule::Outer | Rule::Inner | Rule::All => {}
    }
    let mut sights = Sights::new(shapes, topology);
    let mut found = Vec::new();
    for (number, edge) in (0..).zip(&topology.edges) {
        let beside = |faces: &[u32]| edge.faces.iter().any(|face| faces.contains(face));
        let asked = match rule {
            Rule::Face(face) => beside(&[*face]),
            Rule::Between(one, other) => beside(one) && beside(other),
            Rule::Outer | Rule::Inner | Rule::All => true,
        };
        if !asked || edge.faces.len() == 2 && edge.faces[0] == edge.faces[1] {
            continue;
        }
        let curve = &edge.curve;
        let mut look = |share: f64| sights.at(number, curve.start + (curve.end - curve.start) * share);
        let middle = look(0.5)?;
        let wanted = match rule {
            Rule::Outer => middle.outer(),
            Rule::Inner => !middle.outer(),
            _ => true,
        };
        if wanted && !(middle.smooth() && look(0.0)?.smooth() && look(1.0)?.smooth()) {
            found.push(number);
        }
    }
    Ok(found)
}

/// Checks the names of faces.
pub(super) fn known(topology: &Topology, faces: &[u32]) -> Result<()> {
    if faces.is_empty() {
        return Err(Error::argument("a group without a face"));
    }
    let count = topology.faces.len();
    match faces.iter().find(|face| **face as usize >= count) {
        Some(face) => Err(Error::argument(format!("the body has {count} faces and none with the number {face}"))),
        None => Ok(()),
    }
}
