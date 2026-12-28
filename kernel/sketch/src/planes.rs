// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The planes beside the plane of a sketch in which its curves lie.

use crate::plane::{TOUCH, flat, place_on, seen_from};
use geom::{Frame, Segment};
use num::Vec3;

/// Every plane in which a curve bends or two curves meet at an end, in the order of the curves, without the plane z = 0.
/// Its frame looks to the side of +z of the sketch, or of +x when it stands upright, or of +y when that is no side either.
pub(crate) fn planes(curves: &[(u32, Segment)]) -> Vec<Frame> {
    let mut planes = Vec::new();
    for (_, one) in curves.iter().filter(|(_, curve)| flat(curve).is_none()) {
        // A curve meets itself too: one that bends has a plane of its own.
        for (_, other) in curves.iter().filter(|(_, other)| meet(one, other)) {
            let has = |plane: &Frame| [one, other].iter().all(|curve| flat(&seen_from(plane, curve)).is_some());
            if !planes.iter().any(has) {
                planes.extend(plane_through(&[one, other].map(|curve| curve.to_spline().points).concat()).filter(has));
            }
        }
    }
    planes
}

fn meet(one: &Segment, other: &Segment) -> bool {
    let ends = |curve: &Segment| [curve.start_point(), curve.end_point()];
    ends(one).iter().any(|&a| ends(other).iter().any(|&b| (a - b).length() <= TOUCH))
}

/// `None` when the points lie on a line. Points beside the plane are not noticed.
fn plane_through(points: &[Vec3]) -> Option<Frame> {
    let first = *points.first()?;
    let longest = |ways: &mut dyn Iterator<Item = Vec3>| ways.max_by(|a, b| a.length().total_cmp(&b.length()));
    let along = longest(&mut points.iter().map(|&p| p - first))?.unit()?;
    let out = longest(&mut points.iter().map(|&p| along.cross(p - first)))?;
    if out.length() <= TOUCH {
        return None;
    }
    let out = out.unit()?;
    let side = [out.z, out.x, out.y].into_iter().find(|part| part.abs() > UPRIGHT)?;
    place_on(first, out * side.signum()).ok()
}

/// A plane is upright when the z of its normal, which has length 1, is no more than this. It only has to be more than what
/// rounding leaves.
const UPRIGHT: f64 = 1e-9;
