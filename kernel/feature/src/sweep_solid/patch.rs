// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A piece of a face of the body, and the solid that it sweeps on one stretch.

use super::motion::Motion;
use body::faces::{Piece, sew};
use body::{Body, Shapes};
use geom::{Segment, Surface};
use num::{Error, Result, Vec3};

/// Borders closer than this become one edge, in mm.
pub(super) const SEWN: f64 = 1e-6;

/// One piece of a border.
#[derive(Clone)]
pub(super) struct Side {
    /// As the border walks it.
    pub piece: Segment,
    /// The whole edge it comes from: what two faces share is the same here.
    pub whole: Segment,
}

impl Side {
    pub fn new(piece: Segment) -> Side {
        Side { whole: piece.clone(), piece }
    }
}

/// A part of a face. Its borders are closed; seen against the normal of the surface it lies on their left.
pub(super) struct Patch {
    pub surface: Surface,
    pub borders: Vec<Vec<Side>>,
}

/// The solid that a patch sweeps. The patch has to go forwards everywhere on the stretch, or backwards everywhere.
pub(super) fn swept(shapes: &mut Shapes, patch: &Patch, motion: &Motion) -> Result<Body> {
    let matrix = motion.matrix()?;
    let lost = || Error::broken("a shape does not follow its body");
    let mut start = Vec::new();
    let mut end = Vec::new();
    let mut pieces = Vec::new();
    for border in &patch.borders {
        start.push(border.iter().map(|side| side.piece.clone()).collect::<Vec<_>>());
        let moved = border.iter().map(|side| side.piece.moved(&matrix).ok_or_else(lost));
        end.push(moved.collect::<Result<Vec<_>>>()?);
        for side in border {
            pieces.extend(wall(side, motion, &matrix)?);
        }
    }
    pieces.push(Piece { surface: patch.surface.clone(), borders: start });
    pieces.push(Piece { surface: patch.surface.moved(&matrix).ok_or_else(lost)?, borders: end });
    Ok(sew(shapes, &pieces, SEWN)?.body)
}

/// What one piece of a border leaves behind.
pub(super) fn wall(side: &Side, motion: &Motion, matrix: &num::Matrix) -> Result<Option<Piece>> {
    let Some(surface) = motion.surface(&side.whole)? else { return Ok(None) };
    let lost = || Error::broken("a shape does not follow its body");
    // Walked as the whole edge is, whoever asks: the two faces beside an edge get the same wall with the same facets
    let ahead = (side.piece.end - side.piece.start) * (side.whole.end - side.whole.start) > 0.0
        || side.piece.curve != side.whole.curve;
    let first = if ahead { side.piece.clone() } else { side.piece.reversed() };
    let second = first.moved(matrix).ok_or_else(lost)?;
    let (a, b) = (first.start_point(), first.end_point());
    let closed = (a - b).length() <= SEWN;

    // Which way round the surface sees the way from the first curve to the second
    let mut turn = 0.0;
    for share in [0.5, 0.25, 0.75, 0.125] {
        let t = first.start + (first.end - first.start) * share;
        let p = first.curve.point(t);
        let along = first.curve.derivatives(t)[1] * (first.end - first.start).signum();
        let (there, way) = motion.halfway(p);
        let foot = surface.nearest(there);
        let normal = surface.normal(foot.u, foot.v);
        let found = normal.map(|normal| normal.dot(along.cross(way)));
        if let Some(found) = found.filter(|found| found.abs() > 1e-9) {
            turn = found;
            break;
        }
    }
    if turn == 0.0 {
        return Err(Error::missing("a wall on which the body slides along its own border", "feature"));
    }
    let mut borders = if closed {
        vec![vec![first], vec![second.reversed()]]
    } else {
        let mut chain = vec![first];
        chain.extend(motion.track(b));
        chain.push(second.reversed());
        chain.extend(motion.track(a).map(|track| track.reversed()));
        vec![chain]
    };
    if turn < 0.0 {
        for chain in &mut borders {
            *chain = chain.iter().rev().map(Segment::reversed).collect();
        }
    }
    Ok(Some(Piece { surface, borders }))
}

/// The point of a segment at a share of its way from the start.
pub(super) fn along(piece: &Segment, share: f64) -> Vec3 {
    piece.curve.point(piece.start + (piece.end - piece.start) * share)
}
