// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Corners of three roundings with different radii.
//!
//! No ball touches three faces there with each of its radii. So the largest rounding is made first. An arc around it then
//! joins the other two edges, and a ball of their radius rolls along line, arc and line. This is what somebody gets who
//! makes the two roundings one after the other. It is chosen; not compared with Fusion.
//!
//! Where the two smaller radii are different, too, the ball keeps the one of each edge as far as that edge goes, and
//! grows evenly with the angle on the arc between them (`seam`).
//!
//! A step with such corners is divided in two: the edges that do not have to wait, and then the others, with the arcs.
//! The second step may have such a corner again. If one of them fails, the whole step does.

use super::corner::{Corners, End};
use super::round::{self, round};
use super::seam::{self, Found, Grown};
use super::site::Site;
use super::{SAME, missing};
use crate::{Radius, Rounding};
use body::{Body, Shapes, Topology};
use num::{Error, Result};
use std::collections::BTreeSet;

/// The edges of a step with their radii.
struct Step<'a> {
    topology: &'a Topology,
    sites: &'a [Site],
    radii: &'a [f64],
}

/// A corner with different radii: the largest one, and the two that wait for it.
struct Tip {
    corner: u32,
    waiting: [usize; 2],
}

/// An edge of the second step with the radius at each of its corners.
struct Edge {
    edge: u32,
    corners: [u32; 2],
    radii: [f64; 2],
}

/// Is there a corner of three roundings with different radii?
pub(super) fn needed(radii: &[f64], corners: &Corners) -> bool {
    corners.tips.iter().any(|ends| ends.iter().any(|end| radii[end.0] != radii[ends[0].0]))
}

/// The same for roundings of a step. What cannot be made does not count.
pub(super) fn chosen(shapes: &Shapes, topology: &Topology, roundings: &[Rounding]) -> bool {
    corners(shapes, topology, roundings).is_some_and(|(radii, corners)| needed(&radii, &corners))
}

/// The radius of each edge of a step and how the edges meet. `None` if a radius changes or an edge cannot be rounded.
pub(super) fn corners(shapes: &Shapes, topology: &Topology, roundings: &[Rounding]) -> Option<(Vec<f64>, Corners)> {
    let (mut sites, mut radii) = (Vec::new(), Vec::new());
    for rounding in roundings {
        let Radius::Constant(radius) = rounding.radius else { return None };
        for edge in &rounding.edges {
            sites.push(Site::new(shapes, topology, *edge).ok()?);
            radii.push(radius);
        }
    }
    let corners = Corners::new(&mut shapes.clone(), topology, &sites).ok()?;
    Some((radii, corners))
}

/// Makes a step with such corners as two steps.
pub(super) fn round_in_turn(
    shapes: &mut Shapes,
    body: &Body,
    topology: &Topology,
    (sites, radii): (&[Site], &[f64]),
    corners: &Corners,
) -> Result<Body> {
    let step = Step { topology, sites, radii };
    let tips = step.tips(corners)?;
    let waiting = step.waiting(&tips);
    let first = (0..sites.len()).filter(|number| !waiting.contains(number));
    let first: Vec<Rounding> = first.map(|number| rounding(sites[number].edge, radii[number])).collect();
    if first.is_empty() {
        return Err(missing("corners of three roundings with different radii that all wait for each other"));
    }
    let mut own = shapes.clone();
    let middle = round(&mut own, body, topology, &first, round::Tip::Ball, &mut Found::default())?;
    let after = body::topology(&own, &middle)?;
    let mut second = Vec::new();
    let mut pieces = vec![Vec::new(); sites.len()];
    for number in (0..sites.len()).filter(|number| waiting.contains(number)) {
        pieces[number] = step.found_again(&after, number)?;
        second.extend(pieces[number].iter().map(|edge| rounding(*edge, radii[number])));
    }
    let (mut growing, mut later) = (Vec::new(), false);
    for tip in &tips {
        // One that waits itself is made later
        let largest = corners_at(sites, tip.corner).find(|number| !tip.waiting.contains(number));
        if largest.is_some_and(|number| waiting.contains(&number)) {
            later = true;
            continue;
        }
        let (arc, corners) =
            step.arc(&after, tip.corner, tip.waiting, tip.waiting.map(|number| &pieces[number][..]))?;
        let ends = tip.waiting.map(|number| radii[number]);
        if ends[0] == ends[1] {
            second.push(rounding(arc, ends[0]));
        } else {
            growing.push(Edge { edge: arc, corners, radii: ends });
        }
    }
    let result = if growing.is_empty() {
        round(&mut own, &middle, &after, &second, round::Tip::Ball, &mut Found::default())?
    } else if later {
        return Err(missing("corners of three different radii of which one waits for another"));
    } else {
        let grown = chains(&after, &mut second, growing);
        seam::round(&mut own, &middle, &after, &second, &grown, &mut Found::default())?
    };
    *shapes = own;
    Ok(result)
}

fn rounding(edge: u32, radius: f64) -> Rounding {
    Rounding { edges: vec![edge], radius: Radius::Constant(radius), smooth: false }
}

/// The chains in which the radius grows, each with everything that goes on from its arcs. That is taken out of the
/// other roundings.
fn chains(after: &Topology, others: &mut Vec<Rounding>, mut growing: Vec<Edge>) -> Vec<Grown> {
    let mut chains = Vec::new();
    while let Some(first) = growing.pop() {
        let mut walks = [Vec::new(), Vec::new()];
        for (end, walk) in walks.iter_mut().enumerate() {
            let mut at = first.corners[end];
            while let Some((edge, radii, next)) = onwards(after, others, &mut growing, at) {
                walk.push((edge, radii));
                at = next;
            }
        }
        let [before, behind] = walks;
        let before = before.into_iter().rev().map(|(edge, [from, to])| (edge, [to, from]));
        let (edges, radii) = before.chain([(first.edge, first.radii)]).chain(behind).unzip();
        chains.push(Grown { edges, radii });
    }
    chains
}

/// Takes out the one edge that goes on from a corner, with its radii in walking order and the corner where it ends.
fn onwards(
    after: &Topology,
    others: &mut Vec<Rounding>,
    growing: &mut Vec<Edge>,
    at: u32,
) -> Option<(u32, [f64; 2], u32)> {
    let ends = |rounding: &Rounding| rounding.edges.first().and_then(|edge| after.edges[*edge as usize].corners);
    let same: Vec<usize> =
        (0..others.len()).filter(|number| ends(&others[*number]).is_some_and(|ends| ends.contains(&at))).collect();
    let grown: Vec<usize> = (0..growing.len()).filter(|number| growing[*number].corners.contains(&at)).collect();
    match (&same[..], &grown[..]) {
        (&[number], &[]) => {
            let [start, end] = ends(&others[number])?;
            let Rounding { edges, radius: Radius::Constant(radius), .. } = others.remove(number) else { return None };
            Some((edges[0], [radius; 2], if start == at { end } else { start }))
        }
        (&[], &[number]) => {
            let Edge { edge, corners: [start, end], radii: [from, to] } = growing.remove(number);
            Some(if start == at { (edge, [from, to], end) } else { (edge, [to, from], start) })
        }
        _ => None,
    }
}

/// The edges of the step that end in a corner.
fn corners_at(sites: &[Site], corner: u32) -> impl Iterator<Item = usize> + '_ {
    let here = move |site: &Site| site.corners.is_some_and(|ends| ends.contains(&corner));
    sites.iter().enumerate().filter(move |(_, site)| here(site)).map(|(number, _)| number)
}

impl Step<'_> {
    fn tips(&self, corners: &Corners) -> Result<Vec<Tip>> {
        let mut tips = Vec::new();
        for ends in &corners.tips {
            let mut order: [End; 3] = *ends;
            order.sort_by(|a, b| self.radii[b.0].total_cmp(&self.radii[a.0]));
            let [large, second, small] = order.map(|(number, _)| self.radii[number]);
            if large == small {
                continue;
            }
            if large == second {
                return Err(missing(
                    "a corner of three roundings with different radii of which the two largest are equal",
                ));
            }
            let (number, end) = order[0];
            let corner = self.sites[number].corners.map(|corners| corners[end]);
            let corner = corner.ok_or_else(|| Error::broken("a corner of three roundings has no place"))?;
            tips.push(Tip { corner, waiting: [order[1].0, order[2].0] });
        }
        Ok(tips)
    }

    /// The edges that wait for others: the smaller ones at such corners, and all that meet them at any other corner,
    /// because roundings that meet belong into one step.
    fn waiting(&self, tips: &[Tip]) -> BTreeSet<usize> {
        let mut waiting: BTreeSet<usize> = tips.iter().flat_map(|tip| tip.waiting).collect();
        let mut open: Vec<usize> = waiting.iter().copied().collect();
        while let Some(number) = open.pop() {
            for corner in self.sites[number].corners.into_iter().flatten() {
                if tips.iter().any(|tip| tip.corner == corner) {
                    continue;
                }
                open.extend(corners_at(self.sites, corner).filter(|other| waiting.insert(*other)));
            }
        }
        waiting
    }

    /// What the first step has left of an edge: edges on the same line or circle, between the same surfaces.
    fn found_again(&self, after: &Topology, number: usize) -> Result<Vec<u32>> {
        let known = &self.topology.edges[self.sites[number].edge as usize];
        let surfaces = |topology: &Topology, faces: &[u32]| {
            let mut all: Vec<u32> = faces.iter().map(|face| topology.faces[*face as usize].surface).collect();
            all.sort_unstable();
            all
        };
        let wanted = surfaces(self.topology, &known.faces);
        let lies = |edge: &body::Edge| {
            let curve = &edge.curve;
            [0.25, 0.5, 0.75].into_iter().all(|part| {
                let p = curve.curve.point(curve.start + (curve.end - curve.start) * part);
                (known.curve.curve.point(known.curve.nearest(p)) - p).length() < SAME
            })
        };
        let all = after.edges.iter().enumerate();
        let found = all.filter(|(_, edge)| surfaces(after, &edge.faces) == wanted && lies(edge));
        let found: Vec<u32> = found.map(|(edge, _)| edge as u32).collect();
        if found.is_empty() {
            return Err(missing("a corner of three roundings of which the largest leaves nothing of another edge"));
        }
        Ok(found)
    }

    /// The edge around the largest rounding, from what is left of one edge to what is left of the other, beside this corner
    /// and on the face between the two, with these two corners.
    fn arc(&self, after: &Topology, corner: u32, edges: [usize; 2], pieces: [&[u32]; 2]) -> Result<(u32, [u32; 2])> {
        let [one, other] = edges.map(|number| self.sites[number].faces);
        let shared = one.into_iter().find(|face| other.contains(face));
        let shared = shared.ok_or_else(|| Error::broken("a corner of three edges is open"))?;
        let surface = self.topology.faces[shared as usize].surface;
        let place = self.topology.corners[corner as usize];
        let far = |corner: &u32| (after.corners[*corner as usize] - place).length();
        let ends = pieces.map(|pieces| {
            let corners = pieces.iter().filter_map(|edge| after.edges[*edge as usize].corners).flatten();
            corners.min_by(|a, b| far(a).total_cmp(&far(b)))
        });
        let [Some(from), Some(to)] = ends else { return Err(Error::broken("an edge of a corner is a whole circle")) };
        let joins = |edge: &body::Edge| {
            edge.faces.iter().any(|face| after.faces[*face as usize].surface == surface)
                && edge.corners.is_some_and(|ends| ends == [from, to] || ends == [to, from])
        };
        let all = after.edges.iter().enumerate().map(|(number, edge)| (number as u32, edge));
        let found = all.filter(|(number, edge)| !pieces.concat().contains(number) && joins(edge));
        match found.map(|(number, _)| number).collect::<Vec<u32>>()[..] {
            [arc] => Ok((arc, [from, to])),
            _ => Err(missing("a corner of three roundings whose largest one does not join the other two edges")),
        }
    }
}
