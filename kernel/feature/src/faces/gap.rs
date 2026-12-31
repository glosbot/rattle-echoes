// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Closes the gap that faces leave behind when they are taken away: the faces around it go on until they meet.
//!
//! Around a gap lie faces, and between each and the next an edge ends there. Where two such edges and the face between them
//! meet, that face is closed, and its two neighbours go on along a new edge. After enough of these steps three faces are
//! left that meet in a corner, or two along one edge. Which face closes first is not known, so several orders are tried,
//! the one with the shortest way first. A `cap` is a face that stays in the gap with another surface: the edges may
//! also end in it.

use super::parts::{Parts, Side, alike, apart, open};
use geom::Surface;
use num::{Error, Result, Vec3};
use std::collections::{BTreeMap, BTreeSet};

/// So many ways to close a gap are worked out.
const WAYS: usize = 24;

/// An edge that ends at the gap.
#[derive(Clone, Copy, Debug)]
struct Open {
    edge: usize,
    /// The end of the edge is at the gap, otherwise its start.
    end: bool,
}

/// What lies around one border of a gap, in the order in which the faces that are gone walked it.
#[derive(Clone, Debug)]
pub(crate) struct Ring {
    faces: Vec<usize>,
    /// For each face a place on its border with the gap.
    near: Vec<Vec3>,
    /// The edge between each face and the next; none if there is only one face.
    open: Vec<Open>,
    /// The edges between the gap and the faces.
    pub gone: Vec<Side>,
    middle: Vec3,
    /// Edges that get another curve.
    touched: BTreeSet<usize>,
}

impl Ring {
    /// Takes edges and faces with these numbers out.
    fn drop(&mut self, open: &[usize], faces: &[usize]) {
        let keep = |gone: &[usize], i: usize| !gone.contains(&i);
        self.open = (0..self.open.len()).filter(|i| keep(open, *i)).map(|i| self.open[i]).collect();
        self.near = (0..self.near.len()).filter(|i| keep(faces, *i)).map(|i| self.near[i]).collect();
        self.faces = (0..self.faces.len()).filter(|i| keep(faces, *i)).map(|i| self.faces[i]).collect();
    }
}

/// The faces of `own` in groups that hang together over edges.
pub(crate) fn groups(parts: &Parts, own: &BTreeSet<usize>) -> Vec<BTreeSet<usize>> {
    let owners = parts.owners();
    let mut waiting = own.clone();
    let mut result = Vec::new();
    while let Some(first) = waiting.pop_first() {
        let (mut group, mut next) = (BTreeSet::from([first]), vec![first]);
        while let Some(face) = next.pop() {
            for side in parts.faces[face].iter().flat_map(|face| face.loops.iter().flatten()) {
                if let Some((other, _, _)) = owners.get(&side.back())
                    && waiting.remove(other)
                {
                    group.insert(*other);
                    next.push(*other);
                }
            }
        }
        result.push(group);
    }
    result
}

/// The borders of a group of faces.
pub(crate) fn rings(parts: &Parts, group: &BTreeSet<usize>) -> Result<Vec<Ring>> {
    let owners = parts.owners();
    let find = |side: Side| owners.get(&side).copied().ok_or_else(|| Error::broken("an edge with one face"));
    let step = |side: Side, by: usize| -> Result<Side> {
        let (face, l, i) = find(side)?;
        let border = &parts.face(face)?.loops[l];
        Ok(border[(i + by) % border.len()])
    };
    let before = |side: Side| -> Result<Side> {
        let (face, l, _) = find(side)?;
        step(side, parts.face(face)?.loops[l].len() - 1)
    };
    let mut waiting: BTreeSet<Side> = BTreeSet::new();
    for face in group {
        for side in parts.face(*face)?.loops.iter().flatten() {
            if !group.contains(&find(side.back())?.0) {
                waiting.insert(*side);
            }
        }
    }
    let mut result = Vec::new();
    while let Some(first) = waiting.first().copied() {
        let mut ring = Ring {
            faces: vec![find(first.back())?.0],
            near: vec![parts.edges[first.edge].near],
            open: Vec::new(),
            gone: Vec::new(),
            middle: Vec3::ZERO,
            touched: BTreeSet::new(),
        };
        let mut side = first;
        loop {
            if !waiting.remove(&side) {
                return Err(Error::missing("a gap that touches itself in a corner", "feature"));
            }
            ring.gone.push(side);
            // Around the corner through the faces that go
            let mut next = step(side, 1)?;
            while group.contains(&find(next.back())?.0) {
                next = step(next.back(), 1)?;
            }
            // And through those that stay
            let mut outside = side.back();
            loop {
                let arriving = before(outside)?;
                if arriving == next.back() {
                    break;
                }
                let other = find(arriving.back())?.0;
                if group.contains(&other) {
                    return Err(Error::missing("a gap that touches itself in a corner", "feature"));
                }
                ring.open.push(Open { edge: arriving.edge, end: arriving.forward });
                ring.faces.push(other);
                ring.near.push(parts.edges[next.edge].near);
                outside = arriving.back();
            }
            side = next;
            if side == first {
                break;
            }
        }
        if ring.faces.len() > 1 {
            // The first face comes again at the end
            ring.faces.pop();
            ring.near.pop();
        }
        let sum = ring.gone.iter().fold(Vec3::ZERO, |sum, side| sum + parts.corners[parts.from(*side)]);
        ring.middle = sum / ring.gone.len() as f64;
        result.push(ring);
    }
    Ok(result)
}

/// All ways that were found to close the borders of a group of faces, without its faces, or with `cap` as the only one of
/// them that stays. The second value says why others failed.
pub(crate) fn close(parts: &Parts, group: &BTreeSet<usize>, cap: Option<usize>) -> Result<(Vec<Parts>, Option<Error>)> {
    let rings = rings(parts, group)?;
    let mut bare = parts.clone();
    for face in group {
        if Some(*face) == cap {
            bare.face_mut(*face)?.loops.clear();
        } else {
            bare.faces[*face] = None;
        }
    }
    for ring in &rings {
        for face in ring.faces.iter().collect::<BTreeSet<_>>() {
            let gone: BTreeSet<Side> = ring.gone.iter().map(|side| side.back()).collect();
            for border in &mut bare.face_mut(*face)?.loops {
                border.retain(|side| !gone.contains(side));
            }
        }
    }
    let mut found = vec![(bare, BTreeMap::new(), BTreeSet::new())];
    let mut why = None;
    let last = rings.len().saturating_sub(1);
    for (number, ring) in rings.into_iter().enumerate() {
        let mut next = Vec::new();
        for (parts, renamed, touched) in found {
            let mut own = ring.clone();
            own.touched = touched;
            for face in &mut own.faces {
                while let Some(new) = renamed.get(face) {
                    *face = *new;
                }
            }
            let is_last = number == last;
            let mut search = Search { cap, is_last, found: Vec::new(), why: None, steps: 40 * WAYS };
            search.go(parts, own, renamed);
            next.append(&mut search.found);
            why = why.or(search.why);
        }
        next.truncate(WAYS);
        found = next;
    }
    let found = found.into_iter().map(|(parts, ..)| parts).collect();
    Ok((found, why))
}

/// Faces that became a part of another one.
type Renamed = BTreeMap<usize, usize>;

struct Search {
    cap: Option<usize>,
    /// Behind the other rings of the gap. Before that a face at several rings is still open.
    is_last: bool,
    /// With the edges that need a curve.
    found: Vec<(Parts, Renamed, BTreeSet<usize>)>,
    why: Option<Error>,
    steps: usize,
}

impl Search {
    fn go(&mut self, parts: Parts, ring: Ring, renamed: Renamed) {
        if self.found.len() >= WAYS || self.steps == 0 {
            return;
        }
        self.steps -= 1;
        let count = ring.faces.len();
        if ring.open.is_empty() {
            let result = match self.cap {
                Some(cap) => around(parts, &ring, cap),
                None => Ok(parts),
            };
            return self.keep(result, &ring, renamed, false);
        }
        if let Some(cap) = self.cap {
            let mut own = ring.clone();
            let result = capped(parts.clone(), &mut own, cap);
            self.keep(result, &own, renamed.clone(), true);
            if count == 2 {
                return;
            }
        } else if count == 2 {
            let mut own = ring;
            let result = joined(parts, &mut own, 0, 1);
            return self.keep(result, &own, renamed, false);
        }
        match all_in_one(&parts, &ring) {
            Ok(Some(at)) if self.cap.is_none() => {
                let (mut parts, mut own) = (parts, ring);
                let corner = parts.corner(at);
                for i in 0..count {
                    end(&mut parts, &mut own, i, corner);
                }
                return self.keep(Ok(parts), &own, renamed, false);
            }
            Err(error) => {
                self.why.get_or_insert(error);
                return;
            }
            _ => {}
        }
        // The face with the shortest way to its end is closed first
        let mut events: Vec<(f64, usize, Option<Vec3>)> = Vec::new();
        for i in 0..count {
            let (before, after) = ((i + count - 1) % count, (i + 1) % count);
            let Ok([a, b, c]) = surfaces(&parts, [ring.faces[before], ring.faces[i], ring.faces[after]]) else {
                return;
            };
            let ends = [before, i].map(|k| at(&parts, ring.open[k]));
            if ring.faces[before] == ring.faces[after] || a.same(c).is_some() {
                events.push(((ends[0] - ends[1]).length(), i, None));
                continue;
            }
            if count == 3 {
                continue;
            }
            let middle = (ends[0] + ends[1]) * 0.5;
            for place in parts.room.corners(&[a, b, c], middle).into_iter().take(3) {
                events.push(((place - ends[0]).length() + (place - ends[1]).length(), i, Some(place)));
            }
        }
        events.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, i, place) in events {
            let (mut parts, mut own, mut renamed) = (parts.clone(), ring.clone(), renamed.clone());
            let (before, after) = ((i + count - 1) % count, (i + 1) % count);
            let done = match place {
                Some(place) => closed(&mut parts, &mut own, i, place).map(|()| parts),
                None => joined(parts, &mut own, before, i).and_then(|mut parts| {
                    let faces = [own.faces[before], own.faces[after]];
                    merged(&mut parts, &mut own, faces, &mut renamed)?;
                    own.drop(&[before, i], &[i, after]);
                    Ok(parts)
                }),
            };
            let parts = match done {
                Ok(parts) => parts,
                Err(error) => {
                    self.why.get_or_insert(error);
                    continue;
                }
            };
            self.go(parts, own, renamed);
        }
    }

    /// Behind the last ring, gives the touched edges their curves and the faces their loops.
    fn keep(&mut self, parts: Result<Parts>, ring: &Ring, renamed: Renamed, turns: bool) {
        let result = parts.and_then(|mut parts| {
            if self.is_last {
                finish(&mut parts, &ring.touched, turns)?;
            }
            Ok(parts)
        });
        match result {
            Ok(parts) => self.found.push((parts, renamed, ring.touched.clone())),
            Err(error) => {
                self.why.get_or_insert(error);
            }
        }
    }
}

/// Curves for all edges in `touched`, and loops for all faces beside them and those that changed.
pub(crate) fn finish(parts: &mut Parts, touched: &BTreeSet<usize>, turns: bool) -> Result<()> {
    for number in parts.changed.clone() {
        if let Some(Some(face)) = parts.faces.get_mut(number) {
            face.loops.retain(|border| !border.is_empty());
            parts.chain(number)?;
        }
    }
    let owners = parts.owners();
    for edge in touched {
        let faces = [true, false].map(|forward| owners.get(&Side { edge: *edge, forward }).map(|owner| owner.0));
        // An edge that became a part of another one has no faces
        if let [Some(a), Some(b)] = faces {
            parts.follow(*edge, [a, b], turns)?;
        }
    }
    Ok(())
}

fn surfaces(parts: &Parts, faces: [usize; 3]) -> Result<[&Surface; 3]> {
    Ok([&parts.face(faces[0])?.surface, &parts.face(faces[1])?.surface, &parts.face(faces[2])?.surface])
}

/// Where an edge ends at the gap.
fn at(parts: &Parts, open: Open) -> Vec3 {
    let edge = &parts.edges[open.edge];
    parts.corners[if open.end { edge.end } else { edge.start }]
}

/// Lets the i-th edge end in a corner.
fn end(parts: &mut Parts, ring: &mut Ring, i: usize, corner: usize) {
    let Open { edge, end } = ring.open[i];
    let edge = &mut parts.edges[edge];
    *(if end { &mut edge.end } else { &mut edge.start }) = corner;
    ring.touched.insert(ring.open[i].edge);
}

/// The place where all faces around the gap meet. For three it has to be there.
fn all_in_one(parts: &Parts, ring: &Ring) -> Result<Option<Vec3>> {
    let mut all = Vec::new();
    for face in &ring.faces {
        all.push(&parts.face(*face)?.surface);
    }
    let same = (1..all.len()).any(|i| all[..i].iter().any(|other| other.same(all[i]).is_some()));
    let place = if same { None } else { parts.room.corners(&all, ring.middle).first().copied() };
    if place.is_none() && all.len() == 3 {
        return Err(Error::refused(format!(
            "faces {}, {} and {} do not meet in a corner near {}",
            ring.faces[0],
            ring.faces[1],
            ring.faces[2],
            super::parts::place(ring.middle)
        )));
    }
    Ok(place)
}

/// Closes the i-th face at a place: the edges on both sides end there, and a new one between its neighbours begins.
fn closed(parts: &mut Parts, ring: &mut Ring, i: usize, at: Vec3) -> Result<()> {
    let count = ring.faces.len();
    let (before, after) = ((i + count - 1) % count, (i + 1) % count);
    let corner = parts.corner(at);
    end(parts, ring, before, corner);
    end(parts, ring, i, corner);
    let free = parts.corner(at);
    let edge = parts.edge(corner, free, ring.middle);
    parts.face_mut(ring.faces[before])?.loops.push(vec![Side { edge, forward: true }]);
    parts.face_mut(ring.faces[after])?.loops.push(vec![Side { edge, forward: false }]);
    ring.touched.insert(edge);
    ring.open[before] = Open { edge, end: true };
    ring.open.remove(i);
    ring.faces.remove(i);
    ring.near.remove(i);
    Ok(())
}

/// Two edges at the gap are one line: the first goes on to where the second one came from, and the second one is gone.
fn joined(mut parts: Parts, ring: &mut Ring, one: usize, two: usize) -> Result<Parts> {
    let (a, b) = (ring.open[one], ring.open[two]);
    let near = at(&parts, a);
    if a.edge == b.edge {
        // What was left of a closed edge becomes whole again
        let start = parts.edges[a.edge].start;
        parts.edges[a.edge].end = start;
        parts.edges[a.edge].near = near;
    } else {
        let far = if b.end { parts.edges[b.edge].start } else { parts.edges[b.edge].end };
        for forward in [true, false] {
            let side = Side { edge: b.edge, forward };
            let Some((face, l, _)) = parts.owners().get(&side).copied() else { continue };
            parts.face_mut(face)?.loops[l].retain(|own| *own != side);
        }
        let edge = &mut parts.edges[a.edge];
        *(if a.end { &mut edge.end } else { &mut edge.start }) = far;
        (edge.curve, edge.near) = (None, near);
        // The far end of the second edge may be open, too
        for open in &mut ring.open {
            if open.edge == b.edge {
                *open = Open { edge: a.edge, end: a.end };
            }
        }
    }
    ring.touched.insert(a.edge);
    Ok(parts)
}

/// Two faces on one surface become one, now that nothing lies between them.
fn merged(parts: &mut Parts, ring: &mut Ring, [a, b]: [usize; 2], renamed: &mut Renamed) -> Result<()> {
    if a != b {
        if parts.face(a)?.flipped != parts.face(b)?.flipped
            && let (Some(one), Some(two)) = (parts.outwards(a, ring.middle), parts.outwards(b, ring.middle))
            && one.dot(two) < 0.0
        {
            return Err(apart([a, b], ring.middle));
        }
        let mut loops = std::mem::take(&mut parts.face_mut(b)?.loops);
        parts.faces[b] = None;
        parts.face_mut(a)?.loops.append(&mut loops);
        renamed.insert(b, a);
        for face in &mut ring.faces {
            if *face == b {
                *face = a;
            }
        }
    }
    Ok(())
}

/// The new border between the cap and the only face around it.
fn around(mut parts: Parts, ring: &Ring, cap: usize) -> Result<Parts> {
    let face = ring.faces[0];
    let near = ring.near[0];
    let surfaces = [parts.face(cap)?.surface.clone(), parts.face(face)?.surface.clone()];
    let ways = parts.room.ways(&surfaces[0], &surfaces[1], near, near, true, near);
    let way = ways.into_iter().next().and_then(|mut way| way.pop());
    let way = way.ok_or_else(|| apart([cap, face], near))?;
    let corner = parts.corner(way.start_point());
    let edge = parts.edge(corner, corner, near);
    // The same direction as before
    let old = ring.gone[0];
    let same = parts.edges[old.edge].curve.as_ref().is_none_or(|curve| alike(curve, &way, near));
    let forward = same == old.forward;
    parts.edges[edge].curve = Some(way);
    parts.face_mut(cap)?.loops.push(vec![Side { edge, forward }]);
    parts.face_mut(face)?.loops.push(vec![Side { edge, forward: !forward }]);
    Ok(parts)
}

/// Lets all open edges end in the cap, and gives it its border there.
fn capped(mut parts: Parts, ring: &mut Ring, cap: usize) -> Result<Parts> {
    let count = ring.faces.len();
    let mut corners = Vec::new();
    for i in 0..count {
        let faces = [ring.faces[i], ring.faces[(i + 1) % count], cap];
        let from = at(&parts, ring.open[i]);
        let found = parts.room.corners(&surfaces(&parts, faces)?, from).first().copied();
        let place = found.ok_or_else(|| open(cap, from))?;
        corners.push(parts.corner(place));
    }
    for i in 0..count {
        end(&mut parts, ring, i, corners[i]);
        let edge = parts.edge(corners[(i + count - 1) % count], corners[i], ring.near[i]);
        ring.touched.insert(edge);
        parts.face_mut(cap)?.loops.push(vec![Side { edge, forward: true }]);
        parts.face_mut(ring.faces[i])?.loops.push(vec![Side { edge, forward: false }]);
    }
    Ok(parts)
}
