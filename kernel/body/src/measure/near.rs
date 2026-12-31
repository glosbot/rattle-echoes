// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Which faces of one body come near which faces of another, as OpenCascade's ShapeProximity tells, with the exact
//! smallest distance of each pair.

use super::apart::{Thing, apart, back};
use super::check::corners;
use super::clash::BOTH;
use super::place_in::{Placed, Proto};
use super::{Bounds, Gap, SAME, Tree};
use crate::{Body, Shapes};
use num::{Error, Matrix, Result};

/// A face of one body and a face of another that are near each other.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FaceGap {
    /// The numbers of the two faces, as `topology` of each body counts them.
    pub faces: [usize; 2],
    /// Their smallest distance, at most `reach`, and the two places, in the coordinates to which the matrices lead. 0
    /// where the faces cross or touch.
    pub gap: Gap,
}

/// Every pair of a face of the first and a face of the second body that are `reach` mm or less apart, in the order of
/// their numbers. The matrices put the bodies where they stand; they move, turn and mirror. Solids and surface bodies
/// are taken alike: it is about faces, so a face of one that lies deep inside of the other is not listed.
///
/// The distance is that of [`apart`] between the two faces. A pair is missed only where its exact distance is within
/// 1e-6 mm of `reach`. Refused for empty bodies and matrices that change sizes; an `Argument` for a `reach` that is
/// negative or no number.
pub fn faces_within(shapes: &Shapes, one: (&Body, Matrix), two: (&Body, Matrix), reach: f64) -> Result<Vec<FaceGap>> {
    if !(reach >= 0.0 && reach.is_finite()) {
        return Err(Error::argument(format!("a reach of {reach} mm: it is a number from 0 on")));
    }
    let (mut protos, placed) = Placed::all(shapes, &[one, two], false)?;
    let wide = reach + BOTH + SAME;
    let [a, b] = [&placed[0], &placed[1]];
    if a.bounds.square_to(&b.bounds) > wide * wide {
        return Ok(Vec::new());
    }
    for k in [a, b] {
        Proto::finish(&mut protos, k.proto)?;
    }
    let sides = [Faces::new(&protos, a)?, Faces::new(&protos, b)?];
    let place = b.place.then(&back(&a.place));
    let mut found = Vec::new();
    for (i, first) in sides[0].boxes.iter().enumerate() {
        let mut tree = None;
        for (j, second) in sides[1].boxes.iter().enumerate() {
            if first.square_to(second) > wide * wide {
                continue;
            }
            let tree = tree.get_or_insert_with(|| sides[0].tree(i));
            if tree.gap(&sides[1].tree(j)).distance > wide {
                continue;
            }
            let faces = [sides[0].face(i)?, sides[1].face(j)?];
            let gap = apart(&faces[0], &faces[1], &place)?;
            if gap.distance <= reach {
                let gap = Gap { points: gap.points.map(|p| a.place.point(p)), ..gap };
                found.push(FaceGap { faces: [i, j], gap });
            }
        }
    }
    Ok(found)
}

/// The faces of one placed body, with their boxes where the body stands.
struct Faces<'a> {
    proto: &'a Proto<'a>,
    placed: &'a Placed,
    boxes: Vec<Bounds>,
}

impl<'a> Faces<'a> {
    fn new(protos: &'a [Proto<'a>], placed: &'a Placed) -> Result<Faces<'a>> {
        let proto = &protos[placed.proto];
        let topology =
            proto.topology.as_ref().ok_or_else(|| Error::broken("the faces of a body are not worked out"))?;
        let mesh = &proto.body.mesh;
        let around = |face: &crate::Face| {
            let mut bounds = Bounds::NOTHING;
            for &t in &face.triangles {
                corners(mesh, t as usize).iter().for_each(|&p| bounds.add(placed.place.point(p)));
            }
            bounds
        };
        let boxes = topology.faces.iter().map(around).collect();
        Ok(Faces { proto, placed, boxes })
    }

    fn tree(&self, face: usize) -> Tree {
        let mesh = &self.proto.body.mesh;
        let numbers = self.proto.topology.iter().flat_map(|t| &t.faces[face].triangles);
        let triangles: Vec<_> =
            numbers.map(|&t| corners(mesh, t as usize).map(|p| self.placed.place.point(p))).collect();
        Tree::build(&triangles, false, Vec::new())
    }

    fn face(&self, face: usize) -> Result<Thing<'_>> {
        let topology = self.proto.topology.as_ref();
        let topology = topology.ok_or_else(|| Error::broken("the faces of a body are not worked out"))?;
        Ok(Thing::Face { shapes: &self.proto.shapes, mesh: &self.proto.body.mesh, topology, face })
    }
}
