// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Close a border with a surface.

mod clamping_knobs;
mod gas_bottle;
mod mirror_hole;
mod petal_roof;
mod tent;

use crate::Example;
use echoes_kernel::{
    Body, Edge, Error, Result, Shapes, Vec3,
    curve::{Ends, Segment, Way},
    file::faces::Piece,
    surface::{self, SplineSurface, Surface, offset, patches::Filled, stitch, stitch_pieces},
    topology,
};
use std::sync::Arc;

pub(super) const ABOUT: &str = "Closes an open border with a surface: flat, bent, or going on smoothly from the faces \
                                around it, and also through points and curves that lie inside.";

pub(super) const EXAMPLES: &[Example] =
    &[mirror_hole::EXAMPLE, clamping_knobs::EXAMPLE, tent::EXAMPLE, petal_roof::EXAMPLE, gas_bottle::EXAMPLE];

/// A patch reaches a little beyond its border. This cuts it off there. Its front looks to where `front` points.
fn cut_off(shapes: &mut Shapes, patch: Filled, border: &[Segment], front: Vec3) -> Result<Body> {
    // Seen from the front of its surface, a face lies on the left of its border.
    let middle = border.iter().fold(Vec3::ZERO, |sum, side| sum + side.start_point()) / border.len() as f64;
    let around = border.iter().fold(Vec3::ZERO, |sum, side| {
        let half = side.curve.point((side.start + side.end) / 2.0);
        let (from, to) = (side.start_point() - middle, side.end_point() - middle);
        sum + from.cross(half - middle) + (half - middle).cross(to)
    });
    let surface = Surface::Spline(Arc::new(patch.surface));
    let foot = surface.nearest(middle);
    let normal = surface.normal(foot.u, foot.v).ok_or_else(|| Error::broken("a patch without a normal"))?;
    let turned = |border: &[Segment]| border.iter().rev().map(Segment::reversed).collect::<Vec<_>>();
    let chain = if normal.dot(around) > 0.0 { border.to_vec() } else { turned(border) };
    let made = stitch_pieces(shapes, &[Piece { surface, borders: vec![chain] }], 1e-3, false)?;
    let sheet = made.bodies.into_iter().next().ok_or_else(|| Error::broken("a patch without a face"))?;
    if normal.dot(front) > 0.0 { Ok(sheet) } else { surface::reverse(&sheet) }
}

/// A solid from a free-form sheet: from a distance `low` to a distance `high` to the side of its front, below 0 behind it.
/// Two sheets beside the first one and narrow walls between their borders are sewn together. `surface::thicken` is made
/// for this, but it does not come to an end on many open spline sheets; see `made/faults/thicken.md`.
pub(in crate::surfaces) fn between(shapes: &mut Shapes, sheet: &Body, low: f64, high: f64) -> Result<Body> {
    let own = topology(shapes, sheet)?;
    let faces: Vec<u32> = (0..own.faces.len() as u32).collect();
    let skins = [offset(shapes, sheet, &own, &faces, low)?, offset(shapes, sheet, &own, &faces, high)?];
    let borders = [topology(shapes, &skins[0])?, topology(shapes, &skins[1])?];
    let is_free = |edge: &&Edge| edge.faces.len() == 1;
    let mut all = skins.to_vec();
    for edge in own.edges.iter().filter(is_free) {
        let curve = &edge.curve;
        let place = |share: f64| curve.curve.point(curve.start + (curve.end - curve.start) * share);
        // The border of a skin that belongs to this edge has the same small distance from it everywhere.
        let foot = |other: &Edge, p: Vec3| other.curve.curve.point(other.curve.nearest(p));
        let far = |other: &Edge| {
            let to = |k: u32| (foot(other, place(f64::from(k) / 4.0)) - place(f64::from(k) / 4.0)).length();
            (0..=4).map(to).fold(0.0, f64::max)
        };
        let mut pair = Vec::new();
        for border in &borders {
            let beside = border.edges.iter().filter(is_free).min_by(|a, b| far(a).total_cmp(&far(b)));
            pair.push(beside.ok_or_else(|| Error::broken("a sheet without a border"))?);
        }
        // The nearest places on both: the line between them stands square on all three sheets. As many as are needed to
        // follow the borders.
        let closed = edge.corners.is_none();
        let ends = if closed { Ends::Ring } else { Ends::Open };
        let mut steps = 48;
        let rim = loop {
            let share = |i: usize| i as f64 / steps as f64;
            let count = steps + usize::from(!closed);
            let feet = |share: f64| pair.iter().map(move |edge| (edge, share)).map(|(edge, s)| foot(edge, place(s)));
            let places: Vec<Vec3> = (0..count).flat_map(|i| feet(share(i)).collect::<Vec<_>>()).collect();
            let ways = [Way::even(count, 0.0, 1.0, ends), Way::even(2, 0.0, 1.0, Ends::Open)];
            let rim = SplineSurface::through_grid(&places, &ways[0], &ways[1]).map_err(Error::refused)?;
            let off = |i: usize| {
                let between = share(i) + 0.5 / steps as f64;
                let p: Vec<Vec3> = feet(between).collect();
                (rim.point(between, 0.0) - p[0]).length().max((rim.point(between, 1.0) - p[1]).length())
            };
            if steps >= 768 || (0..steps).map(off).fold(0.0, f64::max) < 1e-5 {
                break rim;
            }
            steps *= 2;
        };
        all.extend(stitch_pieces(shapes, &[Piece::whole(rim)?], 1e-6, false)?.bodies);
    }
    let made = stitch(shapes, &all.iter().collect::<Vec<_>>(), 1e-3, true)?;
    match &made.bodies[..] {
        [one] if one.solid => Ok(one.clone()),
        _ => Err(Error::broken("a plate that does not close")),
    }
}

/// The same with one skin in the sheet itself: `thickness` to its front or, below 0, behind it.
pub(in crate::surfaces) fn plate(shapes: &mut Shapes, sheet: &Body, thickness: f64) -> Result<Body> {
    between(shapes, sheet, thickness.min(0.0), thickness.max(0.0))
}

/// What the volume of `between` has to be, from areas alone. The area of a parallel sheet is a polynomial of degree 2 in its
/// distance (Steiner's formula), so Simpson's rule with both skins and the sheet in the middle is exact.
pub(in crate::surfaces) fn volume_between(shapes: &mut Shapes, sheet: &Body, low: f64, high: f64) -> Result<f64> {
    let own = topology(shapes, sheet)?;
    let faces: Vec<u32> = (0..own.faces.len() as u32).collect();
    let mut sum = 0.0;
    for (distance, weight) in [(low, 1.0), ((low + high) / 2.0, 4.0), (high, 1.0)] {
        let beside = offset(shapes, sheet, &own, &faces, distance)?;
        sum += weight * echoes_kernel::measure(shapes, &beside)?.area;
    }
    Ok(sum * (high - low) / 6.0)
}
