// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What needs no new surface: faces taken out of a body, and the front of a surface body turned to the other side.

use super::parts::{keep_borders, subset};
use crate::checks::known;
use body::{Body, Shapes, Topology, pieces};
use num::{Error, Result};
use std::collections::BTreeSet;

/// Takes a body apart: each of the chosen faces becomes a surface body of its own, in the order of `faces`, and after
/// them comes what is left, each part that hangs together by itself. No faces mean all of them. The front of a face
/// stays outside.
///
/// Refused: a face that the body does not have, or one that is named twice.
pub fn unstitch(shapes: &mut Shapes, body: &Body, topology: &Topology, faces: &[u32]) -> Result<Vec<Body>> {
    known(shapes, Some(body), Some(topology))?;
    let all: Vec<u32> = (0..topology.faces.len() as u32).collect();
    let faces = if faces.is_empty() { &all[..] } else { faces };
    let chosen = chosen("unstitch", topology, faces)?;
    let mut result = Vec::with_capacity(faces.len());
    for &face in faces {
        result.push(taken(shapes, body, topology, &BTreeSet::from([face])));
    }
    let rest: BTreeSet<u32> = all.iter().copied().filter(|face| !chosen.contains(face)).collect();
    if !rest.is_empty() {
        result.extend(pieces(&taken(shapes, body, topology, &rest))?);
    }
    Ok(result)
}

/// Takes faces away and leaves the gap open. What is left is a surface body, also of a solid; its front is what was
/// outside. It can be in several pieces, and it is empty when no face is left.
///
/// Refused: a face that the body does not have, or one that is named twice.
pub fn delete_faces(shapes: &mut Shapes, body: &Body, topology: &Topology, faces: &[u32]) -> Result<Body> {
    known(shapes, Some(body), Some(topology))?;
    let chosen = chosen("delete faces", topology, faces)?;
    if chosen.is_empty() {
        return Ok(body.clone());
    }
    let rest = (0..topology.faces.len() as u32).filter(|face| !chosen.contains(face)).collect();
    Ok(taken(shapes, body, topology, &rest))
}

/// The other side becomes the front of a surface body. Nothing else changes.
///
/// Refused for a solid, whose outside is its front.
pub fn reverse(sheet: &Body) -> Result<Body> {
    if sheet.solid {
        return Err(Error::refused("reverse: the front of a solid is its outside and cannot be turned"));
    }
    let mut result = sheet.clone();
    result.mesh.triangles.iter_mut().for_each(|t| t.swap(1, 2));
    Ok(result)
}

fn chosen(what: &str, topology: &Topology, faces: &[u32]) -> Result<BTreeSet<u32>> {
    let mut chosen = BTreeSet::new();
    for &face in faces {
        if face as usize >= topology.faces.len() {
            let count = topology.faces.len();
            return Err(Error::refused(format!("{what}: there is no face {face}, the body has {count}")));
        }
        if !chosen.insert(face) {
            return Err(Error::refused(format!("{what}: face {face} is named twice")));
        }
    }
    Ok(chosen)
}

/// Some faces of a body. The curves of the borders that become free are kept.
fn taken(shapes: &mut Shapes, body: &Body, topology: &Topology, faces: &BTreeSet<u32>) -> Body {
    let mut keep = vec![false; body.mesh.triangles.len()];
    for face in faces {
        topology.faces[*face as usize].triangles.iter().for_each(|t| keep[*t as usize] = true);
    }
    let mut free = Vec::new();
    for edge in &topology.edges {
        let mut own = edge.faces.iter().filter(|face| faces.contains(face));
        if let (Some(face), None) = (own.next(), own.next()) {
            free.push((topology.faces[*face as usize].surface, edge.curve.clone()));
        }
    }
    keep_borders(shapes, &free);
    subset(body, |t| keep[t])
}
