// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Solids from faces in any order.

use crate::*;
use body::faces::Piece;
use body::partition::from_heap;
use feature::sphere;

/// The exact faces of a body, each with its borders.
pub fn pieces(shapes: &Shapes, body: &Body) -> Vec<Piece> {
    let parts = topology(shapes, body).unwrap();
    let edge = |&(edge, against): &(u32, bool)| {
        let curve = &parts.edges[edge as usize].curve;
        if against { curve.reversed() } else { curve.clone() }
    };
    parts
        .faces
        .iter()
        .map(|face| {
            let mut borders: Vec<Vec<Segment>> =
                face.loops.iter().map(|l| l.edges.iter().map(edge).collect()).collect();
            // Against the normal of the surface, not of the body
            if face.reversed {
                borders = borders.iter().map(|b| b.iter().rev().map(Segment::reversed).collect()).collect();
            }
            Piece { surface: shapes.surfaces[face.surface as usize].clone(), borders }
        })
        .collect()
}

fn made(bodies: &[&Body], shapes: &Shapes) -> num::Result<(Shapes, Vec<Body>)> {
    let mut heap: Vec<Piece> = bodies.iter().flat_map(|body| pieces(shapes, body)).collect();
    // In no order
    heap.sort_by_key(|piece| {
        (piece.borders.len(), piece.borders.iter().flatten().count(), format!("{:?}", piece.surface).len())
    });
    let mut fresh = Shapes::default();
    let solids = from_heap(&mut fresh, &heap, 1e-5)?;
    Ok((fresh, solids))
}

#[test]
fn shells_beside_and_inside_each_other() {
    let mut shapes = Shapes::default();
    let large = block(&mut shapes, [0.0; 3], [20.0; 3]);
    let hollow = block(&mut shapes, [2.0; 3], [10.0; 3]);
    let inner = sphere(&mut shapes, Vec3::new(7.0, 7.0, 7.0), 2.0).unwrap();
    let beside = block(&mut shapes, [30.0, 0.0, 0.0], [4.0; 3]);
    let ball = 32.0 / 3.0 * PI;
    let (own, solids) = made(&[&hollow, &beside, &inner, &large], &shapes).unwrap();
    same(&solids.iter().map(|b| volume(&own, b)).collect::<Vec<_>>(), &[7000.0, 64.0, ball]);
    let crossing = block(&mut shapes, [10.0; 3], [20.0; 3]);
    assert!(made(&[&large, &crossing], &shapes).is_err());
    // Without its last face
    let mut heap = pieces(&shapes, &large);
    heap.pop();
    assert!(from_heap(&mut Shapes::default(), &heap, 1e-5).is_err());
    assert!(from_heap(&mut Shapes::default(), &[], 1e-5).is_err());
}
