// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Solids from a heap of faces that belong to several shells.

use super::{Partition, broken};
use crate::faces::{Piece, sew};
use crate::{Body, Shapes};
use geom::Segment;
use num::{Error, Result, Vec3};

/// Solids from pieces of surfaces in any order, facing either way: the pieces whose borders lie beside each other within
/// `limit` make closed shells, a shell inside another one is a cavity, and one inside a cavity is a solid again. The
/// largest solid comes first. For each piece the rules of `faces::sew` count.
///
/// Refused: what `sew` refuses for one of the shells, such as an open one or an edge with more than two faces; shells
/// that cross, that are there twice, or that touch in a face.
pub fn from_heap(shapes: &mut Shapes, pieces: &[Piece], limit: f64) -> Result<Vec<Body>> {
    if pieces.is_empty() || !(limit > 0.0 && limit.is_finite()) {
        return Err(Error::refused("from_faces: there are no faces, or the limit is not above 0 mm"));
    }
    let mut group = crate::solid::meet::Groups::new(pieces.len());
    let marks: Vec<Vec<[Vec3; 2]>> =
        pieces.iter().map(|piece| piece.borders.iter().flatten().map(mark).collect()).collect();
    for (i, own) in marks.iter().enumerate() {
        for (j, other) in marks.iter().enumerate().take(i) {
            if group.of(i as u32) != group.of(j as u32) && beside(&pieces[i], own, &pieces[j], other, limit) {
                group.join(i as u32, j as u32);
            }
        }
    }
    let mut heaps: Vec<(u32, Vec<Piece>)> = Vec::new();
    for (i, piece) in pieces.iter().enumerate() {
        let own = group.of(i as u32);
        match heaps.iter_mut().find(|heap| heap.0 == own) {
            Some(heap) => heap.1.push(piece.clone()),
            None => heaps.push((own, vec![piece.clone()])),
        }
    }
    let mut shells = Vec::with_capacity(heaps.len());
    for (_, heap) in &heaps {
        shells.push(sew(shapes, heap, limit)?.body);
    }
    if shells.len() == 1 {
        return Ok(shells);
    }
    let parts = Partition::new(shapes, &shells.iter().collect::<Vec<_>>())?;
    let rooms = parts.rooms();
    // Shells that do not cross have one room each, just inside of them
    if rooms.len() != shells.len() || parts.pieces().iter().any(|piece| piece.shared.len() > 1) {
        return Err(Error::refused("from_faces: two shells cross each other, touch in a face or are the same"));
    }
    if rooms.iter().any(|room| room.inside.is_empty()) {
        return Err(broken("a room between shells lies in none of them".to_string()));
    }
    let mut solids: Vec<u32> = (0..rooms.len() as u32).filter(|&i| rooms[i as usize].inside.len() % 2 == 1).collect();
    solids.sort_by(|&a, &b| rooms[b as usize].volume.total_cmp(&rooms[a as usize].volume).then(a.cmp(&b)));
    parts.solids(shapes, &solids.into_iter().map(|room| vec![room]).collect::<Vec<_>>())
}

/// A point of a border away from its ends, and one of its ends.
fn mark(curve: &Segment) -> [Vec3; 2] {
    let at = |part: f64| curve.curve.point(curve.start + (curve.end - curve.start) * part);
    [at(0.4), at(0.0)]
}

/// Whether a border of one piece runs along one of the other.
fn beside(one: &Piece, marks: &[[Vec3; 2]], two: &Piece, others: &[[Vec3; 2]], limit: f64) -> bool {
    let on = |marks: &[[Vec3; 2]], piece: &Piece| {
        marks.iter().any(|places| {
            piece
                .borders
                .iter()
                .flatten()
                .any(|curve| places.iter().all(|&p| (curve.curve.point(curve.nearest(p)) - p).length() <= limit))
        })
    };
    // Of two curves of which one is longer, only the shorter one lies on the other
    on(marks, two) || on(others, one)
}
