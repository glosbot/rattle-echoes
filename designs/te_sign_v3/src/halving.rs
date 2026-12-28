// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A layer cut in two on the seam, so that each piece fits on a sheet of plywood.

use crate::board::is_sound;
use crate::body::split_by_seam;
use crate::plane::Point;
use crate::stack::Span;
use cad::python::round;
use cad::*;

/// How a layer is cut.
#[derive(Clone, Copy, Debug)]
pub struct Halving<'a> {
    /// The name of the layer, for a message.
    pub layer: &'a str,
    /// The names of half A, which has the lower left corner of the sign, and of half B.
    pub names: [&'a str; 2],
    /// The start of the names of the steps.
    pub tag: &'a str,
    /// Why there could be more or fewer than two pieces, for the message.
    pub hint: &'a str,
}

impl Halving<'_> {
    /// Cuts the body. Half A is the one that reaches farthest to the left, as with the outlines of the halves.
    #[track_caller]
    pub fn cut(&self, component: &Component, body: &BRepBody, seam: &[Point], span: Span) -> Result<[BRepBody; 2]> {
        let mut pieces = Vec::new();
        for piece in split_by_seam(component, body, seam, span, self.tag)? {
            if piece.is_solid()? && piece.volume()? > 1e-6 {
                pieces.push(piece);
            }
        }
        let mut placed = Vec::new();
        for piece in pieces {
            let corner = piece.bounding_box()?;
            let left_below = (round(corner.min_point()?.x()?, 6), round(corner.min_point()?.y()?, 6));
            placed.push((left_below, piece));
        }
        placed.sort_by(|((x, y), _), ((other_x, other_y), _)| x.total_cmp(other_x).then(y.total_cmp(other_y)));
        let pieces: Vec<BRepBody> = placed.into_iter().map(|(_, piece)| piece).collect();
        let halves: [BRepBody; 2] = pieces.try_into().map_err(|pieces: Vec<BRepBody>| {
            let (layer, count, hint) = (self.layer, pieces.len(), self.hint);
            Stop::runtime(format!("{layer} seam split produced {count} solid lump(s), expected exactly 2 ({hint})"))
        })?;
        for (body, name) in halves.iter().zip(self.names) {
            body.set_name(name)?;
        }
        for body in &halves {
            if !is_sound(body)? {
                return Err(Stop::runtime(format!("{} invalid or non-solid after seam split", body.name()?)));
            }
        }
        Ok(halves)
    }
}
