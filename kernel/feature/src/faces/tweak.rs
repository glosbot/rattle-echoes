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
pub(super) enum Way {
    /// Out of the body by a distance.
    Out(f64),
    /// To another place.
    Move(Matrix),
    /// To the nearest place on the new surface.
    Onto,
}

/// The new surface of a face.
#[derive(Clone, Debug)]
pub(super) struct Change {
    pub surface: Surface,
    pub way: Way,
    /// The normal of the new surface points the other way than that of the old one.
    pub turned: bool,
}

pub(super) type Changes = BTreeMap<usize, Change>;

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

pub(super) fn tweak(parts: &Parts, changes: &Changes) -> Result<Parts> {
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
        let near = guess(parts, changes, faces, parts.corners[*corner]);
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
            let near = guess(parts, changes, faces, edge.near);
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
