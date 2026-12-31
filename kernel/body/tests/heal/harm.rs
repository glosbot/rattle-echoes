// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Known ways to break a good body.

use body::exact::{Body, Edge, Face, Loop, Side};
use geom::Segment;
use num::{Matrix, Vec3};

fn sides(face: &mut Face) -> impl Iterator<Item = &mut Vec<Side>> {
    face.loops.iter_mut().filter_map(|border| if let Loop::Edges(sides) = border { Some(sides) } else { None })
}

/// Every face gets edges and corners of its own, as after a file that forgot who belongs to whom.
pub fn apart(body: &Body) -> Body {
    let mut result = Body { faces: Vec::new(), edges: Vec::new(), corners: Vec::new(), ..body.clone() };
    for face in &body.faces {
        let mut face = face.clone();
        let mut known: Vec<(u32, u32)> = Vec::new();
        let mut corners: Vec<(u32, u32)> = Vec::new();
        for sides in sides(&mut face) {
            for side in sides {
                if let Some((_, new)) = known.iter().find(|(old, _)| *old == side.edge) {
                    side.edge = *new;
                    continue;
                }
                let edge = &body.edges[side.edge as usize];
                let [start, end] = [edge.start, edge.end].map(|corner| {
                    if let Some((_, new)) = corners.iter().find(|(old, _)| *old == corner) {
                        return *new;
                    }
                    result.corners.push(body.corners[corner as usize]);
                    corners.push((corner, result.corners.len() as u32 - 1));
                    result.corners.len() as u32 - 1
                });
                result.edges.push(Edge { curve: edge.curve.clone(), start, end });
                known.push((side.edge, result.edges.len() as u32 - 1));
                side.edge = result.edges.len() as u32 - 1;
            }
        }
        result.faces.push(face);
    }
    result
}

/// Moves the outlines of one face of a body that was taken `apart`, and not its surface.
pub fn shift(body: &mut Body, face: usize, by: Vec3) {
    let place = Matrix { origin: by, ..Matrix::IDENTITY };
    let mut edges: Vec<u32> = sides(&mut body.faces[face]).flat_map(|sides| sides.iter().map(|s| s.edge)).collect();
    edges.sort_unstable();
    edges.dedup();
    let mut corners = Vec::new();
    for edge in edges {
        let edge = &mut body.edges[edge as usize];
        edge.curve = edge.curve.moved(&place).unwrap();
        corners.extend([edge.start, edge.end]);
    }
    corners.sort_unstable();
    corners.dedup();
    for corner in corners {
        body.corners[corner as usize] = body.corners[corner as usize] + by;
    }
}

/// A new edge.
pub fn edge(body: &mut Body, curve: Segment, start: u32, end: u32) -> u32 {
    body.edges.push(Edge { curve, start, end });
    body.edges.len() as u32 - 1
}

/// The sides of one loop.
pub fn ring(body: &mut Body, face: usize, ring: usize) -> &mut Vec<Side> {
    sides(&mut body.faces[face]).nth(ring).unwrap()
}

/// Lets a loop run the other way.
pub fn turn(sides: &mut Vec<Side>) {
    sides.reverse();
    sides.iter_mut().for_each(|side| side.forward = !side.forward);
}

/// All loops of a face run the other way, and it looks to the other side: the same place, seen from behind.
pub fn turn_face(body: &mut Body, face: usize) {
    body.faces[face].flipped = !body.faces[face].flipped;
    sides(&mut body.faces[face]).for_each(turn);
}

/// Takes a face away.
pub fn lose(body: &mut Body, face: usize) {
    body.faces.remove(face);
    for shell in &mut body.shells {
        shell.faces.retain(|f| *f != face as u32);
        shell.faces.iter_mut().filter(|f| **f > face as u32).for_each(|f| *f -= 1);
    }
}

/// How many sides the loops of a face have.
pub fn rings(body: &Body, face: usize) -> Vec<usize> {
    let count = |border: &Loop| if let Loop::Edges(sides) = border { Some(sides.len()) } else { None };
    body.faces[face].loops.iter().filter_map(count).collect()
}
