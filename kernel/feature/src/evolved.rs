// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Frames and mouldings: a cross-section carried around a flat outline.

use crate::checks::finite;
use crate::outline::{SAME, closed, joined};
use crate::sweep::{PathCorners, Sweep, Ways, sweep_by};
use body::{Body, Shapes};
use geom::{Frame, Segment};
use num::{Error, Matrix, Result, Vec3};
use sketch::Border;

/// Places of each curve by which the sense of an outline is found.
const PLACES: usize = 32;

/// A cross-section carried around a flat outline, as OpenCascade's `BRepOffsetAPI_MakeEvolved` does it.
#[derive(Clone, Debug, PartialEq)]
pub struct Evolved<'a> {
    /// The plane of the outline, in the coordinates of the component. Its z is "up" for the section.
    pub place: Frame,
    /// One outline in that plane, closed or open: lines, arcs, circles, ellipses and splines in walking order.
    pub outline: &'a Border,
    /// The borders of one area, the outer one counter-clockwise and holes clockwise. Its x leads away from the outline,
    /// to the outside of a closed one and to the right of the walking direction of an open one; negative x leads inwards.
    /// Its y leads along the z of `place`. The point (0, 0) rides on the outline.
    pub section: &'a [Border],
    /// What happens in the corners of the outline: cut (the walls meet) or rounded (the section turns around the
    /// corner on the side on which it would leave a gap).
    pub corners: PathCorners,
}

/// The frame around the outline. A closed outline gives a ring whichever way round it is given; an open one gives flat
/// ends. On each side the walls of two curves that meet in a corner go on straight ahead until they cross, on the
/// inner side they end where they cross.
///
/// Refused: a section or an outline that crosses or touches itself, an outline that leaves its plane, a section that
/// reaches further inwards than the outline has room for (the frame would run through or touch itself, also where two
/// sides of a narrow place lie far apart along the outline), and what `sweep` refuses. What `sweep` misses is missing
/// here too.
pub fn evolved(shapes: &mut Shapes, step: &Evolved) -> Result<Body> {
    if step.corners == PathCorners::Carried {
        return Err(Error::refused("a frame turns in every corner: corners are cut or rounded"));
    }
    if step.section.is_empty() {
        return Err(Error::refused("a frame needs a cross-section"));
    }
    let (border, round) = outline(step.outline)?;
    let place = &step.place;
    let space = Matrix { x: place.x, y: place.y, z: place.z, origin: place.origin };
    let mut path = border.iter().map(|(_, piece)| piece.moved(&space)).collect::<Option<Vec<Segment>>>();
    // The outside of a closed outline is to the right when it runs counter-clockwise
    if round && area(&border) < 0.0 {
        path = path.map(|path| path.iter().rev().map(Segment::reversed).collect());
    }
    let path = path.ok_or_else(|| Error::argument("the axes of the plane of the outline do not fit"))?;
    let first = path.first().ok_or_else(|| Error::refused("the outline has no curves"))?;
    let tangent = first.curve.tangent(first.start);
    let way = tangent.and_then(|way| if first.end < first.start { -way } else { way }.unit());
    let way = way.ok_or_else(|| Error::refused("the outline has no direction at its start"))?;
    let out = way.cross(place.z);
    let start = Frame::new(first.start_point(), out.cross(place.z), out);
    let start =
        start.ok_or_else(|| Error::refused("a start of a frame without a plane: the outline has no length there"))?;
    let sweep = Sweep {
        place: start,
        borders: step.section,
        path: &path,
        keeps_direction: false,
        twist: 0.0,
        scale: 1.0,
        solid: true,
    };
    sweep_by(shapes, &sweep, &Ways { corners: step.corners, ..Ways::default() })
}

/// The outline without small gaps, and whether it is closed. Refused when it crosses itself or leaves its plane.
fn outline(given: &Border) -> Result<(Border, bool)> {
    let (Some((_, first)), Some((_, last))) = (given.first(), given.last()) else {
        return Err(Error::refused("the outline has no curves"));
    };
    for (_, piece) in given {
        for t in [piece.start, (piece.start + piece.end) / 2.0, piece.end] {
            let p = piece.curve.point(t);
            if !finite(p) || p.z.abs() > SAME {
                return Err(Error::refused("the outline has to lie in its plane"));
            }
        }
    }
    let round = (first.start_point() - last.end_point()).length() <= area2d::OPEN;
    let borders = std::slice::from_ref(given);
    let mut borders = if round { closed(borders)? } else { joined(borders)? };
    let border = borders.pop().ok_or_else(|| Error::broken("an outline got lost"))?;
    Ok((border, round))
}

/// The area inside a closed outline, positive when it runs counter-clockwise.
fn area(border: &Border) -> f64 {
    let points: Vec<Vec3> = border
        .iter()
        .flat_map(|(_, piece)| {
            let along = move |i: usize| piece.start + (piece.end - piece.start) * i as f64 / PLACES as f64;
            (0..PLACES).map(move |i| piece.curve.point(along(i)))
        })
        .collect();
    let base = points.first().copied().unwrap_or(Vec3::ZERO);
    let turns = (0..points.len()).map(|i| (points[i] - base).cross(points[(i + 1) % points.len()] - base).z);
    turns.sum::<f64>() / 2.0
}
