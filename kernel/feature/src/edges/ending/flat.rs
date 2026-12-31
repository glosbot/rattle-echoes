// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Flat ends, square to the edge.

use super::super::corner::{Corners, Joint, Stop};
use super::super::cut::Cut;
use super::super::site::Site;
use super::super::{SAME, smooth, unequal};
use crate::Rounding;
use body::{Shapes, Topology};
use geom::{Frame, Surface};
use num::{Error, Result};

/// Does one of these roundings end flat because its edge goes on without one, or with another radius?
pub(crate) fn ends_flat(shapes: &Shapes, topology: &Topology, roundings: &[Rounding]) -> bool {
    let Some((radii, corners)) = unequal::corners(shapes, topology, roundings) else { return false };
    let differ = |joint: &Joint| {
        let [one, other] = joint.ends.map(|(number, _)| radii[number]);
        joint.stop == Stop::Square && (one - other).abs() > SAME
    };
    corners.stops.iter().flatten().any(|stop| matches!(stop, Stop::Flat(_))) || corners.joints.iter().any(differ)
}

/// A real flat face across the end of an edge, square to it.
pub(crate) fn across(shapes: &mut Shapes, site: &Site, end: usize) -> Result<Stop> {
    let frame = Frame::around(site.path.point(site.ends[end], site.at), site.away(end));
    let frame = frame.ok_or_else(|| Error::broken("an edge has no direction"))?;
    Ok(Stop::Flat(shapes.number(Surface::Plane { frame })))
}

/// Edges that go on into each other with bevels or roundings of different sizes. Each of them ends flat where they
/// meet, and what one takes away more than the other leaves a flat step. Returns whether there is such a place.
///
/// Chosen: Fusion and OpenCascade let the radius pass from one to the other over a length that they choose themselves.
/// Whoever wants that says so with `Radius::Along`.
pub(crate) fn steps(shapes: &mut Shapes, cuts: &[Cut], corners: &mut Corners) -> Result<bool> {
    let mut found = false;
    let mut left = Vec::new();
    for joint in std::mem::take(&mut corners.joints) {
        let [one, other] = joint.ends.map(|(number, _)| &cuts[number]);
        let place = |k: usize, side: usize| {
            let (number, end) = joint.ends[k];
            let cut = &cuts[number];
            cut.site.path.point(cut.site.ends[end], cut.contact[side])
        };
        let differs = |side: usize| {
            let across = if joint.crossed { 1 - side } else { side };
            (place(0, side) - place(1, across)).length() > SAME
        };
        // A step between sizes, not between an arc and a line that meet at a slight angle.
        let sizes = (0..2).any(|side| {
            let across = if joint.crossed { 1 - side } else { side };
            (one.reach[side] - other.reach[across]).abs() > SAME
        });
        let bent = {
            let away = joint.ends.map(|(number, end)| cuts[number].site.away(end));
            (away[0] + away[1]).length() > 1e-6
        };
        let differ = sizes && (0..2).any(differs) || !smooth::alike(one, other);
        if joint.stop == Stop::Square && !bent && differ {
            for (number, end) in joint.ends {
                corners.stops[number][end] = across(shapes, &cuts[number].site, end)?;
            }
            found = true;
        } else {
            left.push(joint);
        }
    }
    corners.joints = left;
    Ok(found)
}
