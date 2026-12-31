// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Free borders that do not come square to a sharp edge, or that end in the tip of a cone.
//!
//! Where a sharp edge ends at the free border of a surface body, two borders meet it. Each moves along the normals of its
//! own face, and so each passes through the moved edge at a place of its own. Only when both stand square to the edge, or
//! lean by the same angle, these are one. Otherwise the new corner is the middle between them, on the moved edge, and the
//! two borders go there: what lies between the old way and the new one fades evenly along the border, so a straight border
//! of a flat face stays straight.
//!
//! In the same way two edges between smooth faces can come to a sharp edge from both sides. Beside such an edge its two
//! faces lie so close together that it can go to the shared corner on both of them.

use super::base::Needs;
use super::edge::Meeting;
use super::face::Face;
use super::fit::{self, Trace};
use super::{LOOKS, Rail, SAME, SMOOTH, at, missing};
use body::Topology;
use geom::{Curve, Segment, Surface};
use num::{Error, Result, Vec3};

/// The middle, along a moved edge, between the places where two borders pass through it.
pub(super) fn middle(ridge: &Meeting, near: f64, places: [Vec3; 2]) -> Result<Vec3> {
    let [one, two] = places.map(|place| ridge.rail.beside(place, near));
    let (Some(one), Some(two)) = (one, two) else {
        return Err(Error::broken("a border that does not reach the edge at which it ends"));
    };
    ridge.place((one + two) / 2.0)
}

/// The tip of a cone, when that is where a place lies.
pub(super) fn tip(surface: &Surface, place: Vec3) -> Option<Vec3> {
    let Surface::Cone { frame, radius, half_angle } = surface else { return None };
    let tip = frame.origin - frame.z * (radius / half_angle.tan());
    ((tip - place).length() < SAME).then_some(tip)
}

/// Where the tip of a cone goes: to that of the parallel one.
pub(super) fn moved_tip(face: &Face) -> Option<Vec3> {
    let Ok(Surface::Cone { frame, radius, half_angle }) = &face.moved else { return None };
    Some(frame.origin - frame.z * (radius / half_angle.tan()))
}

/// A border that goes from one place to another beside the places to which its face takes it.
struct Border<'a, 'b> {
    meeting: &'b Meeting<'a>,
    /// The parameters of its ends on the old border.
    range: [f64; 2],
    /// How far beside the moved border it begins and ends.
    off: [Vec3; 2],
}

impl Trace for Border<'_, '_> {
    fn rail(&self) -> Rail<'_> {
        self.meeting.rail
    }

    fn place(&self, t: f64) -> Result<Vec3> {
        let [from, to] = self.range;
        let share = (t - from) / (to - from);
        let place = self.meeting.place(t)? + self.off[0] * (1.0 - share) + self.off[1] * share;
        self.meeting.onto(place)
    }

    fn jump(&self) -> f64 {
        Trace::jump(self.meeting)
    }
}

/// The free border of a moved face, or the edge between two smooth ones, between two corners, at these parameters of the
/// old one.
pub(super) fn border(meeting: &Meeting, range: [f64; 2], ends: [Vec3; 2]) -> Result<Segment> {
    let old = meeting.rail.curve;
    let is_straight = matches!(old.curve, Curve::Line { .. });
    // From the tip of a cone no normal leads anywhere, but its lines stay lines
    if is_straight && let Some(line) = straight(meeting, ends) {
        return Ok(line);
    }
    let mut off = [Vec3::ZERO; 2];
    for i in 0..2 {
        off[i] = ends[i] - meeting.place(range[i])?;
    }
    if off.iter().all(|off| off.length() <= SAME) {
        return fit::curve(meeting, range, ends, false);
    }
    if (ends[1] - ends[0]).dot(old.end_point() - old.start_point()) <= 0.0 && is_straight {
        return Err(missing(&format!(
            "a wall behind which a border vanishes between two edges that lean towards each other, near {}",
            at(old.start_point())
        )));
    }
    fit::curve(&Border { meeting, range, off }, range, ends, false)
}

/// The straight way between two corners, when it lies on the moved face.
fn straight(meeting: &Meeting, [from, to]: [Vec3; 2]) -> Option<Segment> {
    let Ok(surface) = &meeting.own()?.moved else { return None };
    if !matches!(surface, Surface::Plane { .. } | Surface::Cone { .. }) {
        return None;
    }
    let direction = (to - from).unit()?;
    if direction.dot(meeting.rail.curve.end_point() - meeting.rail.curve.start_point()) <= 0.0 {
        return None;
    }
    let line = Segment { curve: Curve::Line { origin: from, direction }, start: 0.0, end: (to - from).length() };
    let on = |i: usize| {
        let place = from + (to - from) * (i as f64 / LOOKS as f64);
        surface.nearest(place).distance.abs() < 0.01 * SAME
    };
    (0..=LOOKS).all(on).then_some(line)
}

/// How far the faces have to go on beside the corners in which one sharp edge meets two free borders: as far as the
/// two borders pass through the moved edge, when all is taken for flat. `normal` is that of a face at a place, out of
/// the body.
pub(super) fn reaches(topology: &Topology, out: &[f64], normal: &dyn Fn(usize, Vec3) -> Option<Vec3>) -> Vec<Needs> {
    // At each corner the free borders and the other edges
    let mut at: Vec<[Vec<(usize, bool)>; 2]> = vec![Default::default(); topology.corners.len()];
    for (number, edge) in topology.edges.iter().enumerate() {
        for (corner, end) in edge.corners.into_iter().flat_map(|[start, end]| [(start, false), (end, true)]) {
            at[corner as usize][usize::from(edge.faces.len() > 1)].push((number, end));
        }
    }
    let way = |(number, end): (usize, bool)| {
        let curve = &topology.edges[number].curve;
        curve.curve.derivatives(if end { curve.end } else { curve.start })[1].unit()
    };
    let mut result = Vec::new();
    for (place, [borders, inner]) in topology.corners.iter().zip(&at) {
        let (&[one, two], &[ridge]) = (&borders[..], &inner[..]) else { continue };
        let [a, b] = [one, two].map(|(border, _)| topology.edges[border].faces[0] as usize);
        if a == b || out[a] == 0.0 || out[a] != out[b] {
            continue;
        }
        let (Some(m), Some(n), Some(along)) = (normal(a, *place), normal(b, *place), way(ridge)) else { continue };
        if m.cross(n).length() < SMOOTH {
            continue;
        }
        let up = (m + n) * (out[a] / (1.0 + m.dot(n)));
        for (border, own) in [(one, m), (two, n)] {
            let Some(across) = way(border).map(|way| way.cross(own)) else { continue };
            let far = -up.dot(across) / along.dot(across);
            if !far.is_finite() {
                continue;
            }
            let there = up + along * far;
            result.extend([(a, m), (b, n)].map(|(face, own)| Needs { face, from: *place, way: there - own * out[a] }));
        }
    }
    result
}
