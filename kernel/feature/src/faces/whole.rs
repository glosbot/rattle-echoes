// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Faces that reach other parts of the body when they move: what lies between their old and their new place is joined to
//! the body or cut from it.

use super::gap;
use super::parts::{Edge, Part, Parts, Side, place};
use super::tweak::{Change, Changes, Way, tweak};
use body::{Body, Shapes, Topology, cut, join, measure, pieces, topology};
use geom::Surface;
use num::{Error, Result, Vec3};
use std::collections::{BTreeMap, BTreeSet};

/// The body after one face has gone out or in, also past other faces: the way of the face is added or taken away.
pub(super) fn swept(shapes: &mut Shapes, body: &Body, parts: &Parts, face: usize, change: &Changes) -> Result<Body> {
    let moved = tweak(parts, change)?;
    let old = parts.face(face)?;
    let (Surface::Plane { frame: from }, Surface::Plane { frame: to }) = (&old.surface, &moved.face(face)?.surface)
    else {
        return Err(Error::refused(format!("face {face} would cross the body, and only a flat one can go through it")));
    };
    let normal = if old.flipped { -from.z } else { from.z };
    let heights: Vec<f64> = old
        .loops
        .iter()
        .flatten()
        .map(|side| (moved.corners[parts.from(*side)] - parts.corners[parts.from(*side)]).dot(normal))
        .collect();
    let (out, inwards) = (heights.iter().all(|h| *h > 1e-6), heights.iter().all(|h| *h < -1e-6));
    if !out && !inwards {
        return Err(Error::refused(format!("face {face} would cross its old place and other faces")));
    }
    let owners = parts.owners();
    // Corners and edges twice: as they were, and as they are now
    let (corners, edges) = (parts.corners.len(), parts.edges.len());
    let mut own = parts.clone();
    own.corners.extend(&moved.corners);
    for edge in moved.edges.iter().take(edges) {
        own.edges.push(Edge { start: edge.start + corners, end: edge.end + corners, ..edge.clone() });
    }
    if moved.edges.len() != edges {
        return Err(Error::missing("a face that goes through the body beside a closed free edge", "feature"));
    }
    own.faces.clear();
    let shifted = |side: Side| Side { edge: side.edge + edges, ..side };
    let turned = |loops: &[Vec<Side>]| -> Vec<Vec<Side>> {
        loops.iter().map(|border| border.iter().rev().map(|side| side.back()).collect()).collect()
    };
    // For a way outwards the new face looks as before, and the old one the other way
    let outer: Vec<Vec<Side>> = old.loops.iter().map(|b| b.iter().map(|side| shifted(*side)).collect()).collect();
    let (upper, lower) = if out { (outer, turned(&old.loops)) } else { (turned(&outer), old.loops.clone()) };
    let flipped = |same: bool| if from.z.dot(to.z) > 0.0 { old.flipped == same } else { old.flipped != same };
    own.faces.push(Some(Part { surface: moved.face(face)?.surface.clone(), flipped: flipped(out), loops: upper }));
    own.faces.push(Some(Part { surface: old.surface.clone(), flipped: old.flipped != out, loops: lower }));
    let mut posts: BTreeMap<usize, usize> = BTreeMap::new();
    for border in &old.loops {
        for (i, side) in border.iter().enumerate() {
            let (neighbour, ..) = owners[&side.back()];
            let beside = parts.face(neighbour)?;
            let (a, b) = (parts.from(*side), parts.to(*side));
            let loops = if a == b {
                vec![vec![*side], vec![shifted(side.back())]]
            } else {
                // The edge beside the wall at each corner
                let mut walls = Vec::new();
                for corner in [a, b] {
                    if let Some(edge) = posts.get(&corner) {
                        walls.push(*edge);
                        continue;
                    }
                    let other = border[if corner == a { i + border.len() - 1 } else { i + 1 } % border.len()];
                    let next = owners[&other.back()].0;
                    let ends = [parts.corners[corner], moved.corners[corner]];
                    let near = (ends[0] + ends[1]) * 0.5;
                    let (one, two) = (&beside.surface, &parts.face(next)?.surface);
                    let ways = parts.room.ways(one, two, ends[0], ends[1], false, near);
                    let way = ways.into_iter().find(|way| way.len() == 1).and_then(|mut way| way.pop());
                    let edge = own.edge(corner, corner + corners, near);
                    own.edges[edge].curve = Some(way.ok_or_else(|| super::parts::apart([neighbour, next], near))?);
                    posts.insert(corner, edge);
                    walls.push(edge);
                }
                let up = |edge: usize, forward: bool| Side { edge, forward };
                vec![vec![*side, up(walls[1], true), shifted(side.back()), up(walls[0], false)]]
            };
            let loops = if out { loops } else { turned(&loops) };
            own.faces.push(Some(Part { surface: beside.surface.clone(), flipped: beside.flipped == out, loops }));
        }
    }
    own.changed = (0..own.faces.len()).collect();
    own.skins = vec![((0..own.faces.len()).collect(), true)];
    let mut table = shapes.clone();
    let between = own.body(&mut table)?;
    let result = if out { join(&table, &[body, &between])? } else { cut(&table, body, &[&between])? };
    differs(&table, body, &result, face)?;
    *shapes = table;
    Ok(result)
}

/// The body without the floor of a recess, whose walls go on through everything behind it.
pub(super) fn through(shapes: &mut Shapes, body: &Body, parts: &Parts, face: usize) -> Result<Body> {
    let floor = parts.face(face)?;
    let Surface::Plane { frame } = &floor.surface else {
        return Err(Error::refused(format!("face {face} is not flat")));
    };
    let normal = if floor.flipped { -frame.z } else { frame.z };
    let owners = parts.owners();
    for side in floor.loops.iter().flatten() {
        let Some(curve) = &parts.edges[side.edge].curve else { continue };
        let t = (curve.start + curve.end) * 0.5;
        let way = curve.curve.derivatives(t)[1]
            * if side.forward { curve.end - curve.start } else { curve.start - curve.end };
        let wall = owners.get(&side.back()).and_then(|(wall, ..)| parts.outwards(*wall, curve.curve.point(t)));
        // The wall looks across the floor: the material goes on behind it
        if wall.is_none_or(|wall| wall.dot(normal.cross(way)) <= 0.0) {
            return Err(Error::refused(format!("face {face} is not the floor of a recess")));
        }
    }
    let deep = body.mesh.points.iter().map(|p| (frame.origin - *p).dot(normal)).fold(0.0, f64::max);
    let by = -1.1 * deep - 1.0;
    let surface = Surface::Plane { frame: geom::Frame { origin: frame.origin + normal * by, ..*frame } };
    let mut parts = parts.clone();
    parts.room = parts.room.wider(-by);
    let change = Changes::from([(face, Change { surface, way: Way::Out(by), turned: false })]);
    swept(shapes, body, &parts, face, &change)
}

/// The body after the faces of a hole, a pocket or a boss have changed so far that its border meets other borders: the body
/// without it, and then the changed hole cut out of that, or the changed boss joined to it.
pub(super) fn alone(shapes: &mut Shapes, body: &Body, parts: &Parts, changes: &Changes) -> Result<Body> {
    let mut group: BTreeSet<usize> = changes.keys().copied().collect();
    // The end of a pin or the floor of a hole goes with the wall around it
    let owners = parts.owners();
    loop {
        let within = |face: &super::parts::Part| {
            face.loops
                .iter()
                .flatten()
                .all(|side| owners.get(&side.back()).is_some_and(|(other, ..)| group.contains(other)))
        };
        let more =
            (0..parts.faces.len()).filter(|i| !group.contains(i) && parts.faces[*i].as_ref().is_some_and(within));
        let more: Vec<usize> = more.collect();
        if more.is_empty() {
            break;
        }
        group.extend(more);
    }
    let first = *changes.keys().next().ok_or_else(|| Error::argument("no face is named"))?;
    let mut table = shapes.clone();
    let rest = super::ways::closed(&mut table, parts, &group)?;
    let hole = measure(&table, &rest)?.volume > measure(&table, body)?.volume;
    let (large, small) = if hole { (&rest, body) } else { (body, &rest) };
    let thing = cut(&table, large, &[small])?;
    let again = join(&table, &[small, &thing])?;
    let sizes = [measure(&table, large)?.volume, measure(&table, &again)?.volume];
    if (sizes[0] - sizes[1]).abs() > 1e-7 * sizes[0] {
        return Err(Error::refused("only a hole, a pocket or a boss can go beyond the border of its face"));
    }
    let faces = topology(&table, &thing)?;
    let own = Parts::new(&table, &thing, &faces)?;
    let mut inner = Changes::new();
    for (number, change) in changes {
        let surface = &parts.face(*number)?.surface;
        for (k, face) in own.faces.iter().enumerate() {
            let Some(face) = face else { continue };
            if face.surface.same(surface).is_some() {
                let mut change = change.clone();
                // Outside of the hole is inside of the body
                if let Way::Out(by) = &mut change.way
                    && hole
                {
                    *by = -*by;
                }
                inner.insert(k, change);
            }
        }
    }
    let tool = tweak(&own, &inner)?.body(&mut table)?;
    let result = if hole { cut(&table, &rest, &[&tool])? } else { join(&table, &[&rest, &tool])? };
    differs(&table, &rest, &result, first)?;
    if !hole && pieces(&result)?.len() > pieces(body)?.len() {
        return Err(Error::refused(format!("face {first} would lie on a boss that stands beside the body")));
    }
    *shapes = table;
    Ok(result)
}

/// A step that changes nothing has missed the body. A new border that touches another one is refused as well.
fn differs(shapes: &Shapes, old: &Body, new: &Body, face: usize) -> Result<()> {
    if new.mesh.triangles.is_empty() {
        return Err(Error::refused(format!("face {face} would leave nothing of the body")));
    }
    let (a, b) = (measure(shapes, old)?.volume, measure(shapes, new)?.volume);
    if (a - b).abs() <= 1e-9 * a {
        return Err(Error::refused(format!("face {face} would lie outside of the body")));
    }
    let made = topology(shapes, new)?;
    // A border that passes a corner twice touches itself there. Where the old body does so already, it may stay
    let pinched = |all: &Topology| -> Vec<(usize, Vec3)> {
        let of = |(face, own): (usize, &body::Face)| {
            let mut seen = BTreeSet::new();
            let starts = own
                .loops
                .iter()
                .flat_map(|border| &border.edges)
                .filter_map(|&(edge, back)| all.edges[edge as usize].corners.map(|ends| ends[usize::from(back)]));
            let twice: Vec<u32> = starts.filter(|corner| !seen.insert(*corner)).collect();
            twice.into_iter().map(move |corner| (face, all.corners[corner as usize])).collect::<Vec<_>>()
        };
        all.faces.iter().enumerate().flat_map(of).collect()
    };
    let twice = pinched(&made);
    if let Some((_, at)) = twice.first()
        && twice.len() > pinched(&topology(shapes, old)?).len()
    {
        return Err(Error::refused(format!("face {face}: the body would touch itself near {}", place(*at))));
    }
    let mut parts = Parts::new(shapes, new, &made)?;
    parts.changed = (0..parts.faces.len()).collect();
    parts.apart()
}

/// The ways in which one face with a new surface closes the gap that its old one leaves, when edges beside it vanish.
pub(super) fn capped(shapes: &mut Shapes, parts: &Parts, group: &BTreeSet<usize>, cap: usize) -> Result<Body> {
    let (found, why) = gap::close(parts, group, Some(cap))?;
    super::ways::first(shapes, found, why)
}
