// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What happens to a body when an edge vanishes while its faces move: the two faces at its ends meet.
//!
//! The same events drive the straight skeleton of a polygon (Aichholzer and Aurenhammer, 1996); here the faces of a body
//! take the place of the sides.

use super::motion::Motion;
use super::net::{Edge, Net, ONE, Side};
use super::step::{Moment, Stop, step};
use crate::checks::missing;
use geom::{Curve, Segment};
use num::{Error, Result, Vec3};

/// So many events are more than any body has.
const MOST: usize = 500;

/// The largest turn of a wall between two looks, in radians: 3 degrees.
const TURN: f64 = 0.0523;

/// So near to the moment of an event it is found.
const MOMENT: f64 = 1e-13;

/// So many corners of four faces are divided at the same time.
const DIVIDED: usize = 12;

/// Moves the faces of a body to where they shall be.
pub(super) fn run(motion: &Motion, net: Net) -> Result<Moment> {
    let steps = if motion.is_slow() { 2.0 } else { (motion.turn() / TURN).ceil().clamp(2.0, 60.0) };
    let mut now = Moment { part: 0.0, net, surfaces: motion.surfaces(0.0)? };
    let mut events = 0;
    while now.part < 1.0 {
        let next = if now.part + 1.5 / steps > 1.0 { 1.0 } else { now.part + 1.0 / steps };
        let stop = match attempt(motion, &now, next, 0) {
            Ok((moment, turned)) if turned.is_empty() => {
                now = moment;
                // It may have come to the very moment of an event
                if now.part < 1.0 {
                    vanish(&mut now.net)?;
                }
                continue;
            }
            Ok(_) => None,
            Err(stop) if stop.may_be_later() => Some(stop),
            Err(stop) => return Err(stop.error()),
        };
        // The last moment before something vanishes
        let mut late = next;
        while late - now.part > MOMENT {
            let middle = (now.part + late) / 2.0;
            if middle <= now.part || middle >= late {
                break;
            }
            match attempt(motion, &now, middle, 0) {
                Ok((moment, turned)) if turned.is_empty() => {
                    now = moment;
                    if now.net.edges.iter().any(|edge| is_short(&now.net, edge)) {
                        break;
                    }
                }
                Ok(_) => late = middle,
                Err(stop) if stop.may_be_later() => late = middle,
                Err(stop) => return Err(stop.error()),
            }
        }
        events += 1;
        if events > MOST || !vanish(&mut now.net)? {
            return Err(stop.map_or_else(|| missing("a slant with which an edge turns around"), Stop::error));
        }
    }
    // Something may vanish exactly at the end
    if vanish(&mut now.net)? {
        now = attempt(motion, &now, 1.0, 0).map_err(Stop::error)?.0;
    }
    Ok(now)
}

/// A step, for which corners of four faces that part are divided.
fn attempt(
    motion: &Motion,
    from: &Moment,
    part: f64,
    divided: usize,
) -> std::result::Result<(Moment, Vec<usize>), Stop> {
    match step(motion, from, part) {
        Err(Stop::Lost { corner: Some(corner) }) if divided < DIVIDED => {
            for way in 0..2 {
                let mut other = from.clone();
                if !divide(&mut other.net, corner, way) {
                    break;
                }
                if let Ok((moment, turned)) = attempt(motion, &other, part, divided + 1) {
                    return Ok((moment, turned));
                }
            }
            Err(Stop::Lost { corner: Some(corner) })
        }
        Ok((moment, turned)) => {
            let grown = |edge: usize| from.net.edges[edge].young && !moment.net.edges[edge].young;
            for edge in (0..moment.net.edges.len()).filter(|edge| moment.net.edges[*edge].there) {
                if grown(edge) && !turned.contains(&edge) && !is_sound(&moment, edge) {
                    return Err(Stop::Lost { corner: None });
                }
            }
            Ok((moment, turned))
        }
        other => other,
    }
}

/// Whether a new edge cuts the corner of the faces beside it: it turns to the same side as the corner did, and no more.
fn is_sound(moment: &Moment, edge: usize) -> bool {
    let Moment { net, surfaces, .. } = moment;
    let heads = |side: Side, end: bool| {
        let curve = &net.edges[side.edge].curve;
        let t = if end == side.forward { curve.end } else { curve.start };
        let way = curve.curve.tangent(t)?;
        Some(if (curve.end >= curve.start) == side.forward { way } else { -way })
    };
    let long = |side: Side| net.edges[side.edge].curve.length() > ONE;
    [true, false].into_iter().all(|forward| {
        let side = Side { edge, forward };
        let face = net.edges[edge].faces[usize::from(!forward)];
        let (Some(before), Some(after)) = (net.next(face, side, -1), net.next(face, side, 1)) else { return false };
        if !(long(before) && long(after) && long(side)) || before.edge == after.edge {
            return true;
        }
        let Some(corner) = net.start(side) else { return false };
        let foot = surfaces[face].nearest(net.corners[corner]);
        let Some(normal) = surfaces[face].normal(foot.u, foot.v) else { return true };
        let normal = if net.faces[face].flipped { -normal } else { normal };
        let (Some(a), Some(b), Some(c), Some(d)) =
            (heads(before, true), heads(side, false), heads(side, true), heads(after, false))
        else {
            return false;
        };
        let turn = |a: Vec3, b: Vec3| a.cross(b).dot(normal).atan2(a.dot(b));
        let (first, second, whole) = (turn(a, b), turn(c, d), turn(a, d));
        // Rounding decides nothing where the new edge goes on straight
        first * whole > -1e-9 && second * whole > -1e-9 && (first + second - whole).abs() < 1.0
    })
}

/// Divides a corner of four faces in two, with a new edge between two that lie across from each other.
fn divide(net: &mut Net, corner: usize, way: usize) -> bool {
    let edges = net.at_corners().swap_remove(corner);
    let mut distinct = edges.clone();
    distinct.dedup();
    if edges.len() != 4 || distinct.len() != 4 {
        return false;
    }
    // Around the corner: each face with the side on which it leaves
    let first = Side { edge: edges[0], forward: net.edges[edges[0]].ends.is_some_and(|ends| ends[0] == corner) };
    let mut around: Vec<(usize, Side)> = Vec::new();
    let mut leaves = first;
    for _ in 0..4 {
        let face = net.edges[leaves.edge].faces[usize::from(!leaves.forward)];
        around.push((face, leaves));
        // The other face of this edge arrives here on it, and leaves on the side behind
        let arrives = Side { forward: !leaves.forward, ..leaves };
        let other = net.edges[leaves.edge].faces[usize::from(!arrives.forward)];
        let Some(next) = net.next(other, arrives, 1) else { return false };
        leaves = next;
    }
    if leaves != first {
        return false;
    }
    around.rotate_left(way);
    let [zero, one, two, three] = around[..] else { return false };
    let mut faces = [zero.0, one.0, two.0, three.0];
    faces.sort_unstable();
    if faces.windows(2).any(|pair| pair[0] == pair[1]) {
        return false;
    }
    // Faces 0, 1 and 2 keep the corner, with the edges between them; 2, 3 and 0 get the new one
    let new = net.corners.len();
    net.corners.push(net.corners[corner]);
    for (_, side) in [two, three] {
        let end = usize::from(!side.forward);
        if let Some(ends) = &mut net.edges[side.edge].ends {
            ends[end] = new;
        }
    }
    let edge = born(net, [two.0, zero.0], [corner, new]);
    insert(net, two.0, two.1, Side { edge, forward: true });
    insert(net, zero.0, zero.1, Side { edge, forward: false });
    true
}

/// A new edge without a length.
fn born(net: &mut Net, faces: [usize; 2], ends: [usize; 2]) -> usize {
    let line = Curve::Line { origin: net.corners[ends[0]], direction: Vec3::X };
    let curve = Segment { curve: line, start: 0.0, end: 0.0 };
    net.edges.push(Edge { faces, ends: Some(ends), curve, there: true, young: true });
    net.edges.len() - 1
}

/// Puts a side before another one into the loop of a face.
fn insert(net: &mut Net, face: usize, before: Side, new: Side) {
    for border in &mut net.faces[face].loops {
        if let Some(at) = border.iter().position(|side| *side == before) {
            border.insert(at, new);
            return;
        }
    }
}

/// Takes away what has no length any more. False when nothing has vanished.
fn vanish(net: &mut Net) -> Result<bool> {
    let mut any = false;
    for _ in 0..MOST {
        let short: Vec<bool> = net.edges.iter().map(|edge| is_short(net, edge)).collect();
        if rings(net, &short)? || points(net, &short)? || flips(net, &short)? {
            any = true;
            while lines(net)? || joins(net) {}
        } else {
            return Ok(any);
        }
    }
    Err(Error::broken("faces that lean never come to an end of vanishing"))
}

fn is_short(net: &Net, edge: &Edge) -> bool {
    if !edge.there || edge.young {
        return false;
    }
    match edge.ends {
        Some([a, b]) => a != b && (net.corners[a] - net.corners[b]).length() < ONE && edge.curve.length() < 3.0 * ONE,
        // The circle at the tip of a cone
        None => edge.curve.length() < 10.0 * ONE,
    }
}

/// A face that was inside of one closed edge has become a point: the face around it ends in its tip.
fn rings(net: &mut Net, short: &[bool]) -> Result<bool> {
    let Some(edge) = (0..short.len()).find(|edge| short[*edge] && net.edges[*edge].ends.is_none()) else {
        return Ok(false);
    };
    let faces = net.edges[edge].faces;
    let Some(gone) = faces.into_iter().find(|face| net.faces[*face].loops.len() == 1) else {
        return Err(missing("a slant with which a hole closes"));
    };
    let around = net.across(edge, gone);
    if net.faces[around].loops.len() != 2 {
        return Err(missing("a slant with which a round wall with other holes ends in a tip"));
    }
    net.faces[around].loops.retain(|border| !border.iter().any(|side| side.edge == edge));
    net.faces[gone].there = false;
    net.edges[edge].there = false;
    Ok(true)
}

/// A face all of whose edges are short has become a corner.
fn points(net: &mut Net, short: &[bool]) -> Result<bool> {
    let is_point = |face: &super::net::Face| {
        face.there && !face.loops.is_empty() && face.loops.iter().flatten().all(|side| short[side.edge])
    };
    let Some(gone) = net.faces.iter().position(is_point) else { return Ok(false) };
    if net.faces[gone].loops.len() != 1 {
        return Err(missing("a slant with which a face with a hole vanishes"));
    }
    let sides = std::mem::take(&mut net.faces[gone].loops).swap_remove(0);
    let corners: Vec<usize> = sides.iter().filter_map(|side| net.start(*side)).collect();
    let Some(&one) = corners.first() else { return Err(Error::broken("a face without corners has become one")) };
    for edge in &mut net.edges {
        for end in edge.ends.iter_mut().flatten() {
            if corners.contains(end) {
                *end = one;
            }
        }
    }
    for side in &sides {
        let other = net.across(side.edge, gone);
        net.edges[side.edge].there = false;
        for border in &mut net.faces[other].loops {
            border.retain(|known| known.edge != side.edge);
        }
    }
    net.faces[gone].there = false;
    Ok(true)
}

/// An edge has become a point: the faces at its ends meet in a new edge, and those beside it no longer do.
fn flips(net: &mut Net, short: &[bool]) -> Result<bool> {
    let Some(edge) = (0..short.len()).find(|edge| short[*edge] && net.edges[*edge].ends.is_some()) else {
        return Ok(false);
    };
    let several = || missing("a slant with which several edges vanish in one corner");
    let Some([u, v]) = net.edges[edge].ends else { return Err(several()) };
    let at = net.at_corners();
    if at[u].len() != 3 || at[v].len() != 3 {
        return Err(several());
    }
    let [a, b] = net.edges[edge].faces;
    let (on, back) = (Side { edge, forward: true }, Side { edge, forward: false });
    let around = (net.next(a, on, -1), net.next(a, on, 1), net.next(b, back, -1), net.next(b, back, 1));
    let (Some(to_u), Some(from_v), Some(to_v), Some(from_u)) = around else { return Err(several()) };
    let (c, d) = (net.across(to_u.edge, a), net.across(from_v.edge, a));
    if c == d || [c, d].contains(&a) || [c, d].contains(&b) {
        return Err(missing("a slant with which a face falls apart in two"));
    }
    // Afterwards a, c and d meet in u, and b, c and d in v
    let mut change = |side: Side, corner: usize| {
        if let Some(ends) = &mut net.edges[side.edge].ends {
            ends[usize::from(!side.forward)] = corner;
        }
    };
    change(from_v, u);
    change(from_u, v);
    net.edges[edge].there = false;
    for face in [a, b] {
        for border in &mut net.faces[face].loops {
            border.retain(|side| side.edge != edge);
        }
    }
    let new = born(net, [d, c], [u, v]);
    // c arrives on the edge that b leaves on, and leaves on the one that a arrives on
    insert(net, c, Side { forward: !to_u.forward, ..to_u }, Side { edge: new, forward: false });
    insert(net, d, Side { forward: !to_v.forward, ..to_v }, Side { edge: new, forward: true });
    Ok(true)
}

/// A corner at which only two faces are left is a place on the edge between them: its two edges become one.
fn joins(net: &mut Net) -> bool {
    for (corner, edges) in net.at_corners().into_iter().enumerate() {
        let [mut stays, mut goes] = edges[..] else { continue };
        let pair = |edge: usize| {
            let [a, b] = net.edges[edge].faces;
            [a.min(b), a.max(b)]
        };
        if stays == goes || pair(stays) != pair(goes) {
            continue;
        }
        if net.edges[stays].young {
            (stays, goes) = (goes, stays);
        }
        let Some([a, b]) = net.edges[goes].ends else { continue };
        let far = if a == corner { b } else { a };
        for end in net.edges[stays].ends.iter_mut().flatten().filter(|end| **end == corner) {
            *end = far;
        }
        net.edges[goes].there = false;
        for border in net.faces.iter_mut().flat_map(|face| &mut face.loops) {
            border.retain(|side| side.edge != goes);
        }
        return true;
    }
    false
}

/// A face between two edges with the same ends has become a line: the faces on its sides meet there.
fn lines(net: &mut Net) -> Result<bool> {
    let is_line = |face: &super::net::Face| face.there && face.loops.iter().any(|border| border.len() == 2);
    let straight = |face: &super::net::Face| {
        let bent = |side: &Side| !matches!(net.edges[side.edge].curve.curve, Curve::Line { .. });
        !face.loops.iter().flatten().any(bent)
    };
    let Some(gone) = net.faces.iter().position(|face| is_line(face) && straight(face)) else { return Ok(false) };
    if net.faces[gone].loops.len() != 1 {
        return Err(missing("a slant with which a face with a hole vanishes"));
    }
    let [one, two] = net.faces[gone].loops[0][..] else { return Err(Error::broken("a line with other borders")) };
    let (c, d) = (net.across(one.edge, gone), net.across(two.edge, gone));
    net.faces[gone].there = false;
    net.faces[gone].loops.clear();
    net.edges[two.edge].there = false;
    // The first edge stays, now between c and d; d walks it as the face that is gone did
    net.edges[one.edge].faces[usize::from(!one.forward)] = d;
    for border in &mut net.faces[d].loops {
        for side in border.iter_mut().filter(|side| side.edge == two.edge) {
            *side = one;
        }
    }
    if c == d {
        return Err(missing("a slant with which a face meets itself"));
    }
    Ok(true)
}
