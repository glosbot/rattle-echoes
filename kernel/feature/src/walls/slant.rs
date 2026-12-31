// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Free borders that come to a sharp fold at a slant.
//!
//! The border of each face goes along the normals of that face. Where two such borders end at a fold and do not stand
//! square to it, or not mirrored to each other, they come to the new fold at different places. Every face then keeps its
//! own border and ends in the line in which the two moved faces cross. As far as both reach, that line is the fold; the
//! piece beyond that belongs to the longer face alone, and is a free border of it. So the two hang together without a
//! gap, and nothing is added that the moved faces do not have.

use super::SAME;
use super::corner::Corner;
use super::edge::Meeting;
use super::face::Face;
use body::{Edge, Topology};
use num::{Error, Result, Vec3};

/// The end of a fold at which one face goes on farther than the other.
pub(super) struct Step {
    pub corner: u32,
    /// The number of the fold.
    fold: u32,
    /// The face that goes on.
    long: usize,
    /// Where the border of the shorter face comes to the fold, and that of the longer one.
    pub places: [Vec3; 2],
}

/// All such ends.
pub(super) fn steps(topology: &Topology, faces: &[Face], meetings: &[Meeting]) -> Result<Vec<Step>> {
    let mut result = Vec::new();
    if topology.edges.iter().all(|edge| edge.faces.len() > 1) {
        return Ok(result);
    }
    for (number, place) in (0u32..).zip(&topology.corners) {
        let ends: Vec<(usize, &Edge, usize)> = topology
            .edges
            .iter()
            .enumerate()
            .filter_map(|(i, edge)| Some((i, edge, edge.corners?.iter().position(|end| *end == number)?)))
            .collect();
        let borders: Vec<&(usize, &Edge, usize)> = ends.iter().filter(|(_, edge, _)| edge.faces.len() == 1).collect();
        let folds: Vec<&(usize, &Edge, usize)> = ends.iter().filter(|(_, edge, _)| edge.faces.len() == 2).collect();
        let ([one, two], [fold]) = (&borders[..], &folds[..]) else { continue };
        let [a, b] = [one, two].map(|(_, edge, _)| edge.faces[0] as usize);
        if meetings[fold.0].smooth || a == b || faces[a].out == 0.0 && faces[b].out == 0.0 {
            continue;
        }
        let corner = Corner::new(number, *place, topology, meetings);
        let end = |(border, _, end): &(usize, &Edge, usize), other: usize| {
            corner.along((*border, *end == 1), &faces[other], meetings)
        };
        let places = [end(one, b)?, end(two, a)?];
        if (places[0] - places[1]).length() <= SAME {
            continue;
        }
        let rail = meetings[fold.0].rail;
        let from = if fold.2 == 1 { rail.curve.end } else { rail.curve.start };
        let lost = || Error::broken("a moved border has no place along its fold");
        let far = |place: Vec3| rail.beside(place, from).ok_or_else(lost);
        let turn = (rail.curve.end - rail.curve.start) * if fold.2 == 1 { 1.0 } else { -1.0 };
        let first = (far(places[1])? - far(places[0])?) * turn > 0.0;
        let (long, places) = if first { (b, places) } else { (a, [places[1], places[0]]) };
        result.push(Step { corner: number, fold: fold.0 as u32, long, places });
    }
    Ok(result)
}

/// Puts the piece of the longer face into its border: a new corner at its far end, where the border of that face comes,
/// and a new edge between the two. The old corner is the end of the fold.
pub(super) fn add<'a>(
    topology: &mut Topology,
    old: &'a Topology,
    faces: &'a [Face<'a>],
    meetings: &mut Vec<Meeting<'a>>,
    steps: &[Step],
) -> Result<()> {
    for step in steps {
        let fold = &old.edges[step.fold as usize];
        let is_end = topology.edges[step.fold as usize].corners.is_some_and(|ends| ends[1] == step.corner);
        topology.corners.push(step.places[1]);
        let (near, far) = (step.corner, topology.corners.len() as u32 - 1);
        // It runs as the fold does
        let corners = Some(if is_end { [near, far] } else { [far, near] });
        let number = topology.edges.len() as u32;
        topology.edges.push(Edge { curve: fold.curve.clone(), faces: vec![step.long as u32], corners, length: 0.0 });
        meetings.push(Meeting::new(fold, faces, false)?);
        for border in &mut topology.faces[step.long].loops {
            let count = border.edges.len();
            for i in 0..count {
                let ((one, _), (two, _)) = (border.edges[i], border.edges[(i + 1) % count]);
                // Out along the fold, on along the piece, and back along the border of the face; or the other way round
                let (edge, backwards) = if one == step.fold && !border.edges[i].1 == is_end {
                    (two, !is_end)
                } else if two == step.fold && border.edges[(i + 1) % count].1 == is_end {
                    (one, is_end)
                } else {
                    continue;
                };
                let ends = topology.edges[edge as usize].corners.iter_mut().flatten();
                ends.filter(|corner| **corner == near).for_each(|corner| *corner = far);
                border.edges.insert(i + 1, (number, backwards));
                break;
            }
        }
    }
    Ok(())
}
