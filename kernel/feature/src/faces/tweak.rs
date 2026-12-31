// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Gives faces other surfaces while everything keeps its neighbours: corners and edges move to where the surfaces meet now.

use super::curves::CLOSE;
use super::gap::finish;
use super::parts::{Parts, middle, place};
use geom::Surface;
use num::{Error, Matrix, Result, Vec3};
use std::collections::{BTreeMap, BTreeSet};

/// Where a point of a face goes, about.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Way {
    /// Out of the body by a distance.
    Out(f64),
    /// To another place.
    Move(Matrix),
    /// To the nearest place on the new surface.
    Onto,
}

/// The new surface of a face.
#[derive(Clone, Debug)]
pub(crate) struct Change {
    pub surface: Surface,
    pub way: Way,
    /// The normal of the new surface points the other way than that of the old one.
    pub turned: bool,
}

pub(crate) type Changes = BTreeMap<usize, Change>;

/// Where a point goes that belongs to these faces.
fn guess(parts: &Parts, changes: &Changes, faces: &BTreeSet<usize>, p: Vec3) -> Vec3 {
    let mut steps: Vec<Vec3> = Vec::new();
    for face in faces {
        let Some(change) = changes.get(face) else { continue };
        let to = match change.way {
            Way::Out(by) => p + parts.outwards(*face, p).unwrap_or(Vec3::ZERO) * by,
            Way::Move(matrix) => matrix.point(p),
            Way::Onto => {
                let mut foot = change.surface.nearest(p);
                if foot.distance.abs() > 1e-3 {
                    // On the axis of a round surface all its places are equally near: the one in front of the face counts
                    foot = change.surface.nearest(p + parts.outwards(*face, p).unwrap_or(Vec3::ZERO) * 1e-4);
                }
                change.surface.point(foot.u, foot.v)
            }
        };
        if !steps.iter().any(|step| (*step - (to - p)).length() <= CLOSE) {
            steps.push(to - p);
        }
    }
    // Each step counts as far as those before do not lead there already
    steps
        .iter()
        .fold((p, Vec3::ZERO), |(at, sum), step| {
            let more = match sum.unit() {
                Some(way) => *step - way * way.dot(*step),
                None => *step,
            };
            (at + more, sum + more)
        })
        .0
}

/// Where a point goes that belongs to faces that change and to others that stay, when it stays on those: with the shortest
/// steps along them to the new surfaces. Straight to a new surface it could come nearer to another part of the line where
/// both surfaces meet. `None` where nothing stays, and where the steps lead nowhere.
fn slid(parts: &Parts, changes: &Changes, faces: &BTreeSet<usize>, p: Vec3) -> Option<Vec3> {
    /// So many steps at most, and so near is there.
    const STEPS: usize = 40;
    const THERE: f64 = 1e-10;
    let (new, old): (Vec<usize>, Vec<usize>) = faces.iter().partition(|face| changes.contains_key(face));
    if old.is_empty() || new.iter().any(|face| changes[face].way != Way::Onto) {
        return None;
    }
    let mut at = p;
    for step in 0..STEPS {
        // Directions square to each other, and how far to go along each
        let mut ways: Vec<(Vec3, f64)> = Vec::new();
        let mut off: f64 = 0.0;
        for face in new.iter().chain(&old) {
            let surface = match changes.get(face) {
                Some(change) => &change.surface,
                None => &parts.faces.get(*face)?.as_ref()?.surface,
            };
            // On the axis of a round surface all its places are equally near: the one in front of the face counts
            let from = if step == 0 { at + parts.outwards(*face, at)? * 1e-6 } else { at };
            let foot = surface.nearest(from);
            let normal = surface.normal(foot.u, foot.v)?;
            let far = (surface.point(foot.u, foot.v) - at).dot(normal);
            off = off.max(far.abs());
            let (mut way, mut far) = (normal, far);
            for (known, length) in &ways {
                let share = normal.dot(*known);
                way = way - *known * share;
                far -= length * share;
            }
            let length = way.length();
            // Two faces that go on into each other ask for the same
            if length > 1e-4 {
                ways.push((way * (1.0 / length), far / length));
            }
        }
        if off <= THERE {
            return Some(at);
        }
        at = ways.iter().fold(at, |at, (way, far)| at + *way * *far);
    }
    None
}

pub(crate) fn tweak(parts: &Parts, changes: &Changes) -> Result<Parts> {
    let mut own = parts.clone();
    for (number, change) in changes {
        let face = own.face_mut(*number)?;
        face.surface = change.surface.clone();
        face.flipped ^= change.turned;
    }
    let mut at_corner: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();
    let mut at_edge: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();
    for (number, face) in parts.faces.iter().enumerate() {
        for side in face.iter().flat_map(|face| face.loops.iter().flatten()) {
            at_corner.entry(parts.from(*side)).or_default().insert(number);
            at_corner.entry(parts.to(*side)).or_default().insert(number);
            at_edge.entry(side.edge).or_default().insert(number);
        }
    }
    let touches = |faces: &BTreeSet<usize>| faces.iter().any(|face| changes.contains_key(face));
    let mut moved = BTreeSet::new();
    for (corner, faces) in at_corner.iter().filter(|(_, faces)| touches(faces)) {
        let from = parts.corners[*corner];
        let near = slid(parts, changes, faces, from).unwrap_or_else(|| guess(parts, changes, faces, from));
        let mut surfaces = Vec::new();
        for face in faces {
            surfaces.push(&own.face(*face)?.surface);
        }
        let there = surfaces.iter().all(|surface| surface.nearest(near).distance.abs() <= 1e-9);
        let found = if there { Some(near) } else { own.room.corners(&surfaces, near).first().copied() };
        let found = found.ok_or_else(|| {
            let names: Vec<String> = faces.iter().map(usize::to_string).collect();
            Error::refused(format!("faces {} do not meet any more near {}", names.join(", "), place(near)))
        })?;
        own.corners[*corner] = found;
        moved.insert(*corner);
    }
    let mut touched = BTreeSet::new();
    for (number, faces) in &at_edge {
        let edge = &parts.edges[*number];
        if touches(faces) {
            let ways: Vec<Option<&Way>> =
                faces.iter().map(|face| changes.get(face).map(|change| &change.way)).collect();
            let near = slid(parts, changes, faces, edge.near);
            let near = near.unwrap_or_else(|| guess(parts, changes, faces, edge.near));
            own.edges[*number].near = near;
            own.edges[*number].stale = true;
            // The curve goes along, so that its direction is still known where only one of the faces moves
            if let Some(Way::Move(matrix)) = ways.iter().flatten().next()
                && let Some(curve) = edge.curve.as_ref().and_then(|curve| curve.moved(matrix))
            {
                own.edges[*number].stale = ways.iter().any(|way| *way != ways[0]);
                own.edges[*number].near = middle(&curve);
                own.edges[*number].curve = Some(curve);
            }
            touched.insert(*number);
        } else if moved.contains(&edge.start) || moved.contains(&edge.end) {
            touched.insert(*number);
        }
    }
    own.changed
        .extend(at_edge.iter().filter(|(edge, _)| touched.contains(edge)).flat_map(|(_, faces)| faces.iter().copied()));
    finish(&mut own, &touched, true)?;
    Ok(own)
}
