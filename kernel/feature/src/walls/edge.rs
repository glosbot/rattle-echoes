// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Where two moved faces meet.

use super::face::{Face, Look};
use super::{LOOKS, Rail, SAME, SMOOTH, at, fit, lean, missing};
use body::{Edge, Topology};
use geom::Segment;
use num::{Error, Result, Vec3, solve};
use std::cell::Cell;

/// Do two faces go on into each other along an edge? True when they do so everywhere, false when they meet at an angle
/// everywhere. Between the two, and back to back, it is an error.
pub(super) fn touch(edge: &Edge, [a, b]: [&Face; 2]) -> Result<bool> {
    let rail = Rail { curve: &edge.curve };
    let (mut smooth, mut sharp) = (0, 0);
    let mut last: [Option<Look>; 2] = [None; 2];
    for i in 0..=LOOKS {
        let t = edge.curve.start + (edge.curve.end - edge.curve.start) * i as f64 / LOOKS as f64;
        let (place, _) = rail.at(t).ok_or_else(|| Error::broken("an edge stands still"))?;
        let look =
            |face: &Face, last: Option<Look>| face.here(place, last.as_ref()).ok_or_else(|| no_normal(face, place));
        let looks = [look(a, last[0])?, look(b, last[1])?];
        last = looks.map(Some);
        let [m, n] = looks.map(|look| look.normal);
        if m.cross(n).length() >= SMOOTH {
            sharp += 1;
        } else if m.dot(n) > 0.0 {
            smooth += 1;
        } else {
            let (one, two, near) = (&a.name, &b.name, at(place));
            return Err(missing(&format!(
                "a wall at a knife edge, where {one} and {two} lie back to back near {near}"
            )));
        }
    }
    if smooth > 0 && sharp > 0 {
        return Err(missing(&format!(
            "a wall at an edge that is smooth in one place and sharp in another, between {} and {}",
            a.name, b.name
        )));
    }
    Ok(smooth > 0)
}

fn beside<'a>(edge: &Edge, faces: &'a [Face<'a>]) -> Result<[&'a Face<'a>; 2]> {
    let beside = match edge.faces[..] {
        [one, two] => [one, two],
        // The free border of a surface body moves as an edge inside of its face would
        [one] => [one, one],
        _ => return Err(Error::refused("a surface body with more than two faces at an edge")),
    };
    Ok(beside.map(|face| &faces[face as usize]))
}

/// Which edges have faces that go on into each other. These have to move by the same distance.
pub(super) fn smooth(topology: &Topology, faces: &[Face]) -> Result<Vec<bool>> {
    let mut result = Vec::with_capacity(topology.edges.len());
    for edge in &topology.edges {
        let beside = beside(edge, faces)?;
        let [a, b] = beside;
        let smooth = touch(edge, beside)?;
        if smooth && (a.out - b.out).abs() > SAME {
            return Err(missing(&format!(
                "walls of different thickness on faces that go on into each other, {} and {}",
                a.name, b.name
            )));
        }
        result.push(smooth);
    }
    Ok(result)
}

/// An edge of the solid with the two faces beside it.
pub(super) struct Meeting<'a> {
    pub rail: Rail<'a>,
    beside: [&'a Face<'a>; 2],
    /// They go on into each other along the whole edge.
    pub smooth: bool,
    /// How the faces looked from the last place of the old edge: the next one is mostly near.
    last: Cell<Option<[Look; 2]>>,
}

impl<'a> Meeting<'a> {
    pub fn new(edge: &'a Edge, faces: &'a [Face<'a>], smooth: bool) -> Result<Meeting<'a>> {
        Ok(Meeting { rail: Rail { curve: &edge.curve }, beside: beside(edge, faces)?, smooth, last: Cell::new(None) })
    }

    /// An edge as only one of its faces moves it: along the normals of that face.
    pub fn of(edge: &'a Edge, face: &'a Face<'a>) -> Meeting<'a> {
        Meeting { rail: Rail { curve: &edge.curve }, beside: [face, face], smooth: true, last: Cell::new(None) }
    }

    /// The place where the moved faces meet, in the plane across the edge at a parameter.
    pub fn place(&self, t: f64) -> Result<Vec3> {
        let (from, way) = self.rail.at(t).ok_or_else(|| Error::broken("an edge stands still"))?;
        if self.rail.holds(t) && self.beside.iter().all(|face| face.out == 0.0) {
            return Ok(from);
        }
        // In one go; where the faces bend so much that this leads astray, step by step
        let [a, b] = self.beside;
        let last = self.last.get();
        let here = |face: &Face, i: usize| {
            face.here(from, last.as_ref().map(|last| &last[i])).ok_or_else(|| no_normal(face, from))
        };
        let before = [here(a, 0)?, here(b, 1)?];
        self.last.set(Some(before));
        let found = [1, 8].into_iter().find_map(|steps| self.follow(from, way, before, steps));
        let (place, looks) = found.ok_or_else(|| {
            let [a, b] = self.beside;
            missing(&format!("a wall behind which {} and {} no longer meet near {}", a.name, b.name, at(from)))
        })?;
        // A place behind the axis or the centre of a face lies on its other side
        for ((face, look), before) in self.beside.iter().zip(&looks).zip(&before) {
            if !look.is_beside(before) {
                return Err(face.gone());
            }
        }
        Ok(place)
    }

    /// Goes with both faces, and tells how they look from the end of the way as well.
    fn follow(&self, from: Vec3, way: Vec3, before: [Look; 2], steps: usize) -> Option<(Vec3, [Look; 2])> {
        let mut place = from;
        let mut looks = before;
        // Smooth neighbours do not quite agree when one of them is a spline that a rounding or a loft left: the place
        // lies in the middle between them
        let close = if self.smooth { SAME } else { 0.1 * SAME };
        for step in 1..=steps {
            let part = step as f64 / steps as f64;
            for _ in 0..40 {
                looks = self.looks(place, part, &looks)?;
                let next = place + self.step(&looks, (place - from).dot(way), way)?;
                let moved = (next - place).length();
                place = next;
                if moved < 1e-12 * (1.0 + place.length()) {
                    break;
                }
            }
            looks = self.looks(place, part, &looks)?;
            if looks.iter().any(|look| look.above.abs() > close) {
                return None;
            }
        }
        Some((place, looks))
    }

    fn looks(&self, place: Vec3, part: f64, last: &[Look; 2]) -> Option<[Look; 2]> {
        let [a, b] = self.beside;
        Some([a.look(place, part, Some(&last[0]))?, b.look(place, part, Some(&last[1]))?])
    }

    /// The step from a place to where both faces would meet if they were flat, in the plane across the edge.
    fn step(&self, [a, b]: &[Look; 2], ahead: f64, way: Vec3) -> Option<Vec3> {
        if self.smooth {
            // Side by side they say the same; a difference between them is rounding and says nothing about the place
            let up = (a.normal + b.normal).unit()?;
            return Some(up * (-(a.above + b.above) / 2.0) - way * ahead);
        }
        let row = |v: Vec3| [v.x, v.y, v.z];
        let step = solve([row(a.normal), row(b.normal), row(way)], [-a.above, -b.above, -ahead])?;
        Some(Vec3::new(step[0], step[1], step[2]))
    }

    /// The one face at a free border.
    pub fn own(&self) -> Option<&'a Face<'a>> {
        let [a, b] = self.beside;
        std::ptr::eq(a, b).then_some(a)
    }

    /// The place on the moved face, or on two that go on into each other, that lies nearest to a place beside it.
    pub fn onto(&self, mut place: Vec3) -> Result<Vec3> {
        let mut last = self.last.get();
        let mut far = 0.0f64;
        for _ in 0..40 {
            let look = |i: usize| {
                let face = self.beside[i];
                face.look(place, 1.0, last.as_ref().map(|last| &last[i])).ok_or_else(|| no_normal(face, place))
            };
            let looks = [look(0)?, look(1)?];
            last = Some(looks);
            let [a, b] = looks;
            let up = (a.normal + b.normal).unit().ok_or_else(|| no_normal(self.beside[0], place))?;
            let above = (a.above + b.above) / 2.0;
            far = a.above.abs().max(b.above.abs());
            place = place - up * above;
            if above.abs() < 1e-12 * (1.0 + place.length()) {
                break;
            }
        }
        if far > SAME {
            let [a, b] = self.beside;
            return Err(missing(&format!(
                "a wall at a corner in which two smooth edges meet a sharp one and that falls apart, near {}: beside \
                 their edge {} and {} are {far:.6} mm apart",
                at(place),
                a.name,
                b.name
            )));
        }
        Ok(place)
    }

    /// The curve in which they meet, between two corners. `closed` says that both are one.
    pub fn curve(&self, ends: [Vec3; 2], closed: bool) -> Result<Segment> {
        let old = self.rail.curve;
        let turn = old.end - old.start;
        let lost = || Error::broken("a moved corner has no place along its edge");
        let start = self.rail.beside(ends[0], old.start).ok_or_else(lost)?;
        let end = if closed { start + turn } else { self.rail.beside(ends[1], old.end).ok_or_else(lost)? };
        if (end - start) * turn <= 0.0 || (!closed && (ends[1] - ends[0]).length() < SAME) {
            let [a, b] = self.beside;
            let far = a.out.abs().max(b.out.abs());
            return Err(missing(&format!(
                "a wall behind which the edge between {} and {} vanishes: {far} mm is too much for it",
                a.name, b.name
            )));
        }
        if self.beside.iter().all(|face| face.out == 0.0) && start == old.start && end == old.end {
            return Ok(old.clone());
        }
        if (self.smooth || self.own().is_some()) && !closed {
            return lean::border(self, [start, end], ends);
        }
        fit::curve(self, [start, end], ends, closed)
    }
}

impl Meeting<'_> {
    /// How far a free border goes astray, in millimetres, because its curve does not run quite square to the normals of
    /// its face. Such a curve is exact in its places only, and its direction errs a hundred times as much.
    fn lean(&self) -> f64 {
        let [face, other] = self.beside;
        if !std::ptr::eq(face, other) {
            return 0.0;
        }
        let leans = self.rail.looks().filter_map(|t| {
            let (place, way) = self.rail.at(t)?;
            Some((face.look(place, 0.0, None)?.normal.dot(way) * face.out).abs())
        });
        leans.fold(0.0, f64::max)
    }
}

fn no_normal(face: &Face, place: Vec3) -> Error {
    missing(&format!("a wall at a place where {} has no direction, near {}", face.name, at(place)))
}

impl fit::Trace for Meeting<'_> {
    fn rail(&self) -> Rail<'_> {
        self.rail
    }

    fn place(&self, t: f64) -> Result<Vec3> {
        self.place(t)
    }

    fn jump(&self) -> f64 {
        self.rail.kink() * self.beside.iter().map(|face| face.out.abs()).fold(0.0, f64::max) + self.lean()
    }
}
