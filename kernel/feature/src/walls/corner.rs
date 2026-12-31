// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The place that the faces around a corner share after they have moved.

use super::edge::Meeting;
use super::face::{Face, Look};
use super::{SAME, SMOOTH, at, lean, missing};
use body::Topology;
use num::{Result, Vec3, solve};

/// A corner of the solid.
pub(super) struct Corner {
    place: Vec3,
    /// The faces that meet here, by number, each once.
    faces: Vec<u32>,
    /// The edges that end here and whose faces go on into each other, each with whether it ends or begins here.
    smooth: Vec<(usize, bool)>,
    /// The free borders of a surface body that end here, in the same way, and the sharp edges beside them.
    borders: Vec<(usize, bool)>,
    sharp: Vec<(usize, bool)>,
}

impl Corner {
    pub fn new(number: u32, place: Vec3, topology: &Topology, meetings: &[Meeting]) -> Corner {
        let mut faces: Vec<u32> = Vec::new();
        let [mut smooth, mut borders, mut sharp]: [Vec<(usize, bool)>; 3] = Default::default();
        for (i, edge) in topology.edges.iter().enumerate() {
            let Some(end) = edge.corners.and_then(|ends| ends.iter().position(|end| *end == number)) else { continue };
            for face in &edge.faces {
                if !faces.contains(face) {
                    faces.push(*face);
                }
            }
            let kind = match edge.faces.len() {
                1 => &mut borders,
                _ if meetings[i].smooth => &mut smooth,
                _ => &mut sharp,
            };
            kind.push((i, end == 1));
        }
        faces.sort_unstable();
        Corner { place, faces, smooth, borders, sharp }
    }

    /// Where it goes. Refused when the moved faces have no place in common: three always have one, more only when they
    /// happen to.
    pub fn moved(&self, faces: &[Face], meetings: &[Meeting]) -> Result<Vec3> {
        let around: Vec<&Face> = self.faces.iter().map(|face| &faces[*face as usize]).collect();
        if around.iter().all(|face| face.out == 0.0) {
            return Ok(self.place);
        }
        if let Some(tip) = self.tip(&around) {
            return Ok(tip);
        }
        let mut looks = Vec::with_capacity(around.len());
        for face in &around {
            let look = face.look(self.place, 0.0, None);
            looks.push(look.ok_or_else(|| missing(&format!("a wall at the tip of {}", face.name)))?);
        }
        let place = match self.across(&around, &looks, meetings) {
            Some((smooth, face)) => self.along(smooth, face, meetings)?,
            None if self.borders.is_empty() && !self.smooth.is_empty() => self.place + looks[0].normal * around[0].out,
            None if !self.borders.is_empty() && self.sharp.is_empty() => self.place + looks[0].normal * around[0].out,
            None if !self.borders.is_empty() && self.sharp.len() == 1 => self.slanted(&around, &looks, meetings)?,
            None => self.crossing(&around, &looks)?,
        };
        // Sharp edges have to end where their faces cross; smooth neighbours do not quite agree
        let close = if self.smooth.is_empty() && self.borders.is_empty() { 0.1 * SAME } else { SAME };
        let mut far = Vec::new();
        for (face, before) in around.iter().zip(&looks) {
            match face.look(place, 1.0, Some(before)) {
                Some(look) if look.above.abs() > close => far.push(face.name.as_str()),
                Some(look) if look.is_beside(before) => {}
                _ => return Err(face.gone()),
            }
        }
        if far.is_empty() {
            return Ok(place);
        }
        Err(missing(&format!(
            "a wall at a corner that falls apart: {} faces meet at {}, and moved they share no place; {} is beside it",
            around.len(),
            at(self.place),
            far.join(" and ")
        )))
    }

    /// The tip of a cone at the free border goes to the tip of the parallel cone, when that is where all faces meet.
    fn tip(&self, around: &[&Face]) -> Option<Vec3> {
        if self.borders.is_empty() {
            return None;
        }
        let cone = around.iter().find(|face| lean::tip(face.surface(), self.place).is_some())?;
        let tip = lean::moved_tip(cone)?;
        let holds = |face: &&Face| face.moved.as_ref().is_ok_and(|surface| surface.nearest(tip).distance.abs() < SAME);
        around.iter().all(holds).then_some(tip)
    }

    /// Where one sharp edge ends at the free border: the middle between the places where the two borders pass through it.
    fn slanted(&self, around: &[&Face], looks: &[Look], meetings: &[Meeting]) -> Result<Vec3> {
        let (&[one, two], &[(ridge, ridge_end)]) = (&self.borders[..], &self.sharp[..]) else {
            return Err(missing(&format!(
                "a wall at a corner at which more than two free borders end, at {}",
                at(self.place)
            )));
        };
        // Each border goes on through the face that lies most across it
        let mut places = [Vec3::ZERO; 2];
        for (place, border) in places.iter_mut().zip([one, two]) {
            let curve = meetings[border.0].rail.curve;
            let way = meetings[border.0].rail.at(if border.1 { curve.end } else { curve.start });
            let Some((_, way)) = way else {
                return Err(missing(&format!("a wall at a border that stands still, at {}", at(self.place))));
            };
            let slope = |i: &usize| looks[*i].normal.dot(way).abs();
            let across = (0..around.len()).max_by(|a, b| slope(a).total_cmp(&slope(b))).filter(|i| slope(i) > SMOOTH);
            let across = across.ok_or_else(|| {
                missing(&format!(
                    "a wall at a free border that runs along the sharp edge at which it ends, at {}",
                    at(self.place)
                ))
            })?;
            *place = self.along(border, around[across], meetings)?;
        }
        let curve = meetings[ridge].rail.curve;
        lean::middle(&meetings[ridge], if ridge_end { curve.end } else { curve.start }, places)
    }

    /// Of the smooth edges and the faces across them, the pair that stands nearest to square.
    fn across<'a>(
        &self,
        around: &[&'a Face<'a>],
        looks: &[Look],
        meetings: &[Meeting],
    ) -> Option<((usize, bool), &'a Face<'a>)> {
        let mut best = (SMOOTH, None);
        for &(edge, end) in &self.smooth {
            let curve = meetings[edge].rail.curve;
            let Some((_, way)) = meetings[edge].rail.at(if end { curve.end } else { curve.start }) else { continue };
            for (face, Look { normal, .. }) in around.iter().zip(looks) {
                if normal.dot(way).abs() > best.0 {
                    best = (normal.dot(way).abs(), Some(((edge, end), *face)));
                }
            }
        }
        best.1
    }

    /// Where the moved smooth edge passes through a face.
    pub fn along(&self, (edge, end): (usize, bool), face: &Face, meetings: &[Meeting]) -> Result<Vec3> {
        let meeting = &meetings[edge];
        let curve = meeting.rail.curve;
        let mut t = if end { curve.end } else { curve.start };
        let mut place = meeting.place(t)?;
        let mut last = face.look(self.place, 0.0, None);
        for _ in 0..50 {
            last = face.look(place, 1.0, last.as_ref());
            let Some(Look { above, normal, .. }) = last else { return Err(face.gone()) };
            let Some((_, way)) = meeting.rail.at(t) else { break };
            // To where the edge would pass through the face if both were straight
            let ahead = -above / normal.dot(way);
            let next = meeting.rail.beside(place + way * ahead, t).filter(|_| ahead.is_finite());
            let Some(next) = next else { break };
            t = next;
            place = meeting.place(t)?;
            if ahead.abs() < 1e-12 * (1.0 + place.length()) {
                return Ok(place);
            }
        }
        // As exact as the edge itself is enough; `moved` looks at what is left
        Ok(place)
    }

    /// Where three of the faces cross.
    fn crossing(&self, around: &[&Face], looks: &[Look]) -> Result<Vec3> {
        let mut best = (SMOOTH * SMOOTH, None);
        for i in 0..looks.len() {
            for j in 0..i {
                for k in 0..j {
                    let size = looks[i].normal.cross(looks[j].normal).dot(looks[k].normal).abs();
                    if size > best.0 {
                        best = (size, Some([i, j, k]));
                    }
                }
            }
        }
        let names = || around.iter().map(|face| face.name.as_str()).collect::<Vec<_>>().join(", ");
        let three = best.1.ok_or_else(|| {
            missing(&format!(
                "a wall at a corner without three faces across each other, at {}: {}",
                at(self.place),
                names()
            ))
        })?;
        let three = three.map(|i| around[i]);
        let found = [1, 8].into_iter().find_map(|steps| follow(self.place, three, steps));
        found.ok_or_else(|| {
            let [a, b, c] = three.map(|face| &face.name);
            missing(&format!("a wall behind which {a}, {b} and {c} no longer meet, near {}", at(self.place)))
        })
    }
}

/// Goes with three faces from the corner in which they meet.
fn follow(from: Vec3, faces: [&Face; 3], steps: usize) -> Option<Vec3> {
    let looks = |place: Vec3, part: f64, last: Option<&[Look; 3]>| {
        let look = |i: usize| faces[i].look(place, part, last.map(|last| &last[i]));
        Some([look(0)?, look(1)?, look(2)?])
    };
    let mut place = from;
    let mut last = looks(place, 0.0, None)?;
    for step in 1..=steps {
        let part = step as f64 / steps as f64;
        for _ in 0..40 {
            last = looks(place, part, Some(&last))?;
            let row = |look: &Look| [look.normal.x, look.normal.y, look.normal.z];
            let step = solve([row(&last[0]), row(&last[1]), row(&last[2])], last.map(|look| -look.above))?;
            let step = Vec3::new(step[0], step[1], step[2]);
            place = place + step;
            if step.length() < 1e-12 * (1.0 + place.length()) {
                break;
            }
        }
        last = looks(place, part, Some(&last))?;
        if last.iter().any(|look| look.above.abs() > 0.1 * SAME) {
            return None;
        }
    }
    Some(place)
}
