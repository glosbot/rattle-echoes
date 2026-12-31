// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Slight bends beside short sides.
//!
//! At a corner a tool ends in the wall around it. The flatter the corner, the further from it the plane of this wall
//! crosses the line in which a bevel or rounding ends on the face above. Where that is further than an edge is long, the
//! wall is no end: at a corner that goes inwards nothing would be left of the tool, and at one that goes outwards it
//! would run on through the corner after the next. There two equal tools end in the plane that halves the corner, in
//! which they cross each other. In Fusion's files equal roundings meet in the same ellipse at corners of both kinds, at
//! the outer ones also beside sides much shorter than the radius.

use super::corner::{Corners, End, Joint, Stop, mitre};
use super::cut::Cut;
use super::ends::meets;
use super::path::Path;
use super::{SAME, SLIGHT};
use body::{Shapes, Topology};
use geom::{Frame, Surface};

/// Lets the tools at such corners end there, and returns their edges.
pub(crate) fn halve(shapes: &Shapes, topology: &Topology, cuts: &[Cut], corners: &mut Corners) -> Vec<usize> {
    let step = Step { shapes, topology, cuts };
    let walls = corners.stops.clone();
    let mut inwards = Vec::new();
    corners.pairs.retain(|ends| match step.joint(*ends, &walls, true) {
        Some(joint) => {
            inwards.push(joint);
            false
        }
        None => true,
    });
    let mut outwards: Vec<Joint> = corners.open.iter().filter_map(|ends| step.joint(*ends, &walls, false)).collect();
    for joint in inwards.iter().chain(&outwards) {
        joint.ends.into_iter().for_each(|(number, end)| corners.stops[number][end] = joint.stop);
    }
    // A side between two corners that go outwards can be too short for that. Its neighbours meet above it then, and
    // nothing is wrong with tools that run on over it.
    let lasts = |stops: &[[Stop; 2]], joint: &Joint| joint.ends.iter().all(|(number, _)| step.lasts(stops, *number));
    while let Some(place) = outwards.iter().position(|joint| !lasts(&corners.stops, joint)) {
        for (number, end) in outwards.remove(place).ends {
            corners.stops[number][end] = walls[number][end];
        }
    }
    inwards.extend(outwards);
    let edges = inwards.iter().flat_map(|joint| joint.ends.map(|(number, _)| number)).collect();
    corners.joints.extend(inwards);
    for joint in &corners.joints {
        for (k, (number, end)) in joint.ends.into_iter().enumerate() {
            if let Some(plane) = step.further(joint, k) {
                corners.stops[number][end] = Stop::Mitre(plane);
            }
        }
    }
    edges
}

struct Step<'a> {
    shapes: &'a Shapes,
    topology: &'a Topology,
    cuts: &'a [Cut],
}

impl Step<'_> {
    /// The mitre of two edges, if their corner is as flat as that and their cross-sections meet in it.
    fn joint(&self, ends: [End; 2], walls: &[[Stop; 2]], inwards: bool) -> Option<Joint> {
        let [one, other] = ends.map(|(number, end)| (&self.cuts[number].site, end));
        if [one, other].iter().any(|(site, _)| (0..2).any(|side| !site.flat(self.shapes, self.topology, side))) {
            return None;
        }
        let shared = one.0.faces.iter().position(|face| other.0.faces.contains(face))?;
        let crossed = other.0.faces[shared] != one.0.faces[shared];

        let (number, end) = ends[0];
        let contact = self.cuts[number].contact[shared];
        let wall = self.plane(walls[number][end])?;
        let off =
            meets(&one.0.path, contact, &wall, one.0.ends[end]).map_or(f64::MAX, |at| (at - one.0.ends[end]).abs());
        let short = [one, other].map(|(site, _)| site.ends[1] - site.ends[0]);
        // Half, because the wall at the other end can take as much.
        let slight = one.0.away(one.1).cross(other.0.away(other.1)).length() < SLIGHT;
        if off < short[0].min(short[1]) / 2.0 && !(slight && inwards) {
            return None;
        }

        let plane = mitre([one, other])?;
        let place = |k: usize, side: usize| {
            let (number, end) = ends[k];
            let (site, q) = (&self.cuts[number].site, self.cuts[number].contact[side]);
            meets(&site.path, q, &plane, site.ends[end]).map(|at| site.path.point(at, q))
        };
        let together = |side: usize| {
            let (one, other) = (place(0, side)?, place(1, if crossed { 1 - side } else { side })?);
            Some((one - other).length() < SAME)
        };
        let equal = (0..2).all(|side| together(side) == Some(true));
        equal.then_some(Joint { ends, crossed, stop: Stop::Mitre(plane) })
    }

    /// Where a tool can end behind the plane of a mitre at a corner that goes outwards. There the other tool takes away all that it
    /// covers, so nothing changes; but `body` divides two equal ends in one plane differently where the roundings cross
    /// the walls at a flat angle, and a skin would stay between them. `None` if the corner is so slight that the tools
    /// would hardly leave each other.
    fn further(&self, joint: &Joint, k: usize) -> Option<Frame> {
        const LEAVES: f64 = 0.005;
        let Stop::Mitre(plane) = joint.stop else { return None };
        let [one, other] = [k, 1 - k].map(|k| (&self.cuts[joint.ends[k].0].site, joint.ends[k].1));
        let [away, back] = [one, other].map(|(site, end)| site.away(end));
        let short = [one, other].iter().map(|(site, _)| site.ends[1] - site.ends[0]).fold(f64::MAX, f64::min);
        let lines = [one, other].iter().all(|(site, _)| matches!(site.path, Path::Line(_)));
        let way = if one.0.outer { 1.0 } else { -1.0 };
        let far = (short / 4.0).min(1.0);
        // The edge goes on into the air of the other one's faces, or into the material at an inner edge.
        let on = one.0.path.point(one.0.ends[one.1], one.0.at) - away * far;
        let (_, on) = other.0.path.place(on);
        let covered = other.0.out.iter().all(|out| (on - other.0.at).dot(*out) * way > -1e-9);
        if !covered || !lines {
            return None;
        }
        (away.cross(back).length() * far > LEAVES).then(|| Frame { origin: plane.origin - away * far, ..plane })
    }

    /// Is something left of an edge's tool between its ends?
    fn lasts(&self, stops: &[[Stop; 2]], number: usize) -> bool {
        let Cut { site, contact, .. } = &self.cuts[number];
        contact.iter().all(|q| {
            let [low, high] = [0, 1].map(|end| {
                let plane = self.plane(stops[number][end]);
                plane.and_then(|plane| meets(&site.path, *q, &plane, site.ends[end])).unwrap_or(site.ends[end])
            });
            high - low > SAME
        })
    }

    fn plane(&self, stop: Stop) -> Option<Frame> {
        match stop {
            Stop::Mitre(plane) => Some(plane),
            Stop::Face(face) => match &self.shapes.surfaces[self.topology.faces[face as usize].surface as usize] {
                Surface::Plane { frame } => Some(*frame),
                _ => None,
            },
            _ => None,
        }
    }
}
