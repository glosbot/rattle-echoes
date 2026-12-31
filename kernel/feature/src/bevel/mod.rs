// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Which way a step of bevels goes.
//!
//! `edges::bevel` cuts with one tool for each edge: that is for lines and circles beside faces that look the same all
//! along them, with every kind of corner. `edges::along` moves the two ends of the bevel along a chain of edges of any
//! shape and gives the faces beside it new borders; its chains end at any faces, but no two of them meet. `edges::tubes`
//! makes tools of them, for chains that do meet. A step whose edges do not all go the first way is divided into groups
//! that do not touch each other, and each group goes its own way.

use super::edges::{self, Chain};
use crate::{Bevel, BevelCorner, BevelSize};
use body::{Body, Shapes, Topology};
use geom::{Curve, Segment};
use num::{Error, Fault, Result};

pub(super) fn bevel(
    shapes: &mut Shapes,
    body: &Body,
    topology: &Topology,
    bevels: &[Bevel],
    corner: BevelCorner,
) -> Result<Body> {
    check(topology, bevels)?;
    // Whatever fails leaves nothing behind
    let mut own = shapes.clone();
    let first = match edges::bevel(&mut own, body, topology, bevels, corner) {
        Err(error) if error.fault == Fault::Missing => error,
        Err(error) => return Err(error),
        Ok(done) => {
            *shapes = own;
            return Ok(done);
        }
    };
    let (mut tools, mut chains, mut knots) = (Vec::new(), Vec::new(), Vec::new());
    let groups = groups(topology, bevels);
    let alone = groups.len() == 1;
    for group in groups {
        let mut trial = shapes.clone();
        match if alone { Err(first.clone()) } else { edges::bevel(&mut trial, body, topology, &group, corner) } {
            Ok(_) => tools.extend(group),
            Err(error) if error.fault == Fault::Missing => match chained(shapes, topology, &group)? {
                (found, false) => chains.extend(found),
                (found, true) => knots.extend(found),
            },
            Err(error) => return Err(error),
        }
    }
    // First all tools, on the body as it is. The other groups lie elsewhere, and their edges are found again
    own = shapes.clone();
    let mut done: Option<(Body, Topology)> = None;
    if !tools.is_empty() {
        let result = edges::bevel(&mut own, body, topology, &tools, corner)?;
        let after = body::topology(&own, &result)?;
        done = Some((result, after));
    }
    for (mut chains, meet) in [(chains, false), (knots, true)] {
        if chains.is_empty() {
            continue;
        }
        if let Some((_, after)) = &done {
            for chain in &mut chains {
                moved_on((shapes, topology), (&own, after), chain)?;
            }
        }
        let (body, topology) = done.as_ref().map_or((body, topology), |(body, topology)| (body, topology));
        let tubes = |own: &mut Shapes| edges::tubes(own, body, topology, &chains, corner);
        let result = if meet {
            // For lines and circles the first way knows better what is missing
            let bent = |edge: &u32| {
                !matches!(topology.edges[*edge as usize].curve.curve, Curve::Line { .. } | Curve::Circle { .. })
            };
            let simple = !chains.iter().flat_map(|chain| &chain.edges).any(bent);
            tubes(&mut own).map_err(|error| match error.fault {
                Fault::Missing if simple => first.clone(),
                _ => error,
            })?
        } else {
            let mut trial = own.clone();
            match edges::along(&mut trial, body, topology, &chains) {
                Ok(result) => {
                    own = trial;
                    result
                }
                // Before an edge that goes on without a bevel only the tools end
                Err(error) if matches!(error.fault, Fault::Missing | Fault::Broken) => {
                    tubes(&mut own).map_err(|_| error)?
                }
                Err(error) => return Err(error),
            }
        };
        let after = body::topology(&own, &result)?;
        done = Some((result, after));
    }
    let (result, _) = done.ok_or_else(|| Error::broken("a step without bevels"))?;
    *shapes = own;
    Ok(result)
}

fn check(topology: &Topology, bevels: &[Bevel]) -> Result<()> {
    let edges: Vec<u32> = bevels.iter().flat_map(|bevel| &bevel.edges).copied().collect();
    if edges.is_empty() {
        return Err(Error::argument("a bevel needs an edge"));
    }
    for (place, edge) in edges.iter().enumerate() {
        if *edge as usize >= topology.edges.len() {
            let count = topology.edges.len();
            return Err(Error::argument(format!("the body has {count} edges and none with the number {edge}")));
        }
        if edges[..place].contains(edge) {
            return Err(Error::argument(format!("edge {edge} is there twice")));
        }
    }
    for bevel in bevels {
        let sound = |distance: f64| distance.is_finite() && distance > edges::SAME;
        let good = match bevel.size {
            BevelSize::Equal(distance) => sound(distance),
            BevelSize::Two { first, second, .. } => sound(first) && sound(second),
            BevelSize::Angle { first, angle, .. } => sound(first) && angle > 0.0 && angle < std::f64::consts::PI,
        };
        if !good {
            return Err(Error::refused(format!("a bevel of the size {:?} has no size", bevel.size)));
        }
    }
    Ok(())
}

/// The bevels in groups whose edges share no corner.
fn groups(topology: &Topology, bevels: &[Bevel]) -> Vec<Vec<Bevel>> {
    let mut left: Vec<(usize, u32)> = bevels
        .iter()
        .enumerate()
        .flat_map(|(number, bevel)| bevel.edges.iter().map(move |edge| (number, *edge)))
        .collect();
    let corners = |edge: u32| topology.edges[edge as usize].corners.into_iter().flatten();
    let mut groups = Vec::new();
    while !left.is_empty() {
        let mut group = vec![left.remove(0)];
        let mut next = 0;
        while next < group.len() {
            let own: Vec<u32> = corners(group[next].1).collect();
            next += 1;
            let (meet, others) =
                left.into_iter().partition(|(_, edge)| corners(*edge).any(|corner| own.contains(&corner)));
            left = others;
            group.extend::<Vec<_>>(meet);
        }
        let of = |number: usize| {
            let edges = bevels[number].edges.iter().copied().filter(|edge| group.contains(&(number, *edge)));
            Bevel { edges: edges.collect(), size: bevels[number].size }
        };
        groups.push((0..bevels.len()).map(of).filter(|bevel| !bevel.edges.is_empty()).collect());
    }
    groups
}

/// The edges of a group in chains, each with one size, and whether two chains meet.
fn chained(shapes: &Shapes, topology: &Topology, group: &[Bevel]) -> Result<(Vec<Chain>, bool)> {
    let mut knot = false;
    let size = |edge: u32| group.iter().find(|bevel| bevel.edges.contains(&edge)).map(|bevel| bevel.size);
    let mut left: Vec<u32> = group.iter().flat_map(|bevel| &bevel.edges).copied().collect();
    let mut chains: Vec<Chain> = Vec::new();
    while let Some(edge) = left.first().copied() {
        let run = edges::run(shapes, topology, edge)?;
        let own = |other: &u32| left.contains(other) && size(*other) == size(edge);
        // A closed run begins anywhere
        let count = run.len();
        let place = run.iter().position(|other| *other == edge).unwrap_or(0);
        let closed =
            count > 1 && meet(topology, run[0], run[count - 1]) && (count > 2 || twice(topology, run[0], run[1]));
        let mut from = place;
        let before = |at: usize| if at > 0 { Some(at - 1) } else { closed.then_some(count - 1) };
        while let Some(at) = before(from).filter(|at| own(&run[*at]) && *at != place) {
            from = at;
        }
        let mut edges = vec![run[from]];
        while edges.len() < count {
            let at = from + edges.len();
            match run.get(if closed { at % count } else { at }).filter(|other| own(other)) {
                Some(other) => edges.push(*other),
                None => break,
            }
        }
        left.retain(|other| !edges.contains(other));
        let size = size(edge).ok_or_else(|| Error::broken("an edge without a bevel"))?;
        let flipped = matches!(size, BevelSize::Two { flipped: true, .. } | BevelSize::Angle { flipped: true, .. });
        let Some(face) = topology.edges[edge as usize].faces.get(usize::from(flipped)) else {
            return Err(Error::refused("a free border of a surface body has no second face to bevel or round"));
        };
        let chain = Chain { edges, size, first: (edge, *face) };
        let ends = |chain: &Chain| -> Vec<u32> {
            chain.edges.iter().flat_map(|edge| topology.edges[*edge as usize].corners.into_iter().flatten()).collect()
        };
        let own = ends(&chain);
        knot |= chains.iter().any(|other| ends(other).iter().any(|corner| own.contains(corner)));
        chains.push(chain);
    }
    Ok((chains, knot))
}

fn meet(topology: &Topology, one: u32, other: u32) -> bool {
    let ends = |edge: u32| topology.edges[edge as usize].corners.into_iter().flatten();
    ends(one).any(|corner| ends(other).any(|own| own == corner))
}

/// Do two edges meet at both of their ends?
fn twice(topology: &Topology, one: u32, other: u32) -> bool {
    let ends = |edge: u32| topology.edges[edge as usize].corners.into_iter().flatten();
    ends(one).all(|corner| ends(other).any(|own| own == corner))
}

/// The edge of the body after a step that is the same as one before it.
fn again(before: &Topology, after: &Topology, edge: u32) -> Result<u32> {
    let places =
        |curve: &Segment| [0.0, 0.5, 1.0].map(|part| curve.curve.point(curve.start + (curve.end - curve.start) * part));
    let known = places(&before.edges[edge as usize].curve);
    let near = |a: num::Vec3, b: num::Vec3| (a - b).length() < edges::SAME;
    let same = |curve: &Segment| {
        let [from, middle, to] = places(curve);
        near(middle, known[1])
            && (near(from, known[0]) && near(to, known[2]) || near(from, known[2]) && near(to, known[0]))
    };
    let found = after.edges.iter().position(|edge| same(&edge.curve));
    let found = found
        .ok_or_else(|| Error::missing("bevels along curves that reach other bevels of the same step", "feature"))?;
    Ok(found as u32)
}

/// Finds the edges of a chain again after a step.
fn moved_on(
    (shapes, topology): (&Shapes, &Topology),
    (own, after): (&Shapes, &Topology),
    chain: &mut Chain,
) -> Result<()> {
    let (first, face) = chain.first;
    let edge = again(topology, after, first)?;
    chain.first = (edge, same_face((shapes, topology, first, face), (own, after, edge))?);
    for edge in &mut chain.edges {
        *edge = again(topology, after, *edge)?;
    }
    Ok(())
}

/// The face beside an edge that is the same as one before the step. The two faces of an edge may have changed places.
fn same_face(
    (shapes, topology, edge, face): (&Shapes, &Topology, u32, u32),
    (own, after, now): (&Shapes, &Topology, u32),
) -> Result<u32> {
    let place = |topology: &Topology, edge: u32, part: f64| {
        let curve = &topology.edges[edge as usize].curve;
        curve.start + (curve.end - curve.start) * part
    };
    let side = usize::from(topology.edges[edge as usize].faces[0] != face);
    let out = edges::Sight::new(shapes, topology, edge, place(topology, edge, 0.5))?.out[side];
    let found = edges::Sight::new(own, after, now, place(after, now, 0.5))?.out;
    Ok(after.edges[now as usize].faces[usize::from(found[1].dot(out) > found[0].dot(out))])
}
