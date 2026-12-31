// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Corners where three of the edges meet: the ball rests there on all three faces at once. Each of the three roundings
//! ends at an arc of that ball, and a piece of its surface lies between them.

use super::super::site::Sights;
use super::super::{SAME, missing};
use super::ball::{Finders, Place, Side};
use super::band::arc;
use super::cap::Cap;
use super::patch::{Across, Patch};
use super::ring::Ring;
use super::roll::{STEP, Touch};
use super::trace::{Rolling, common};
use body::exact::{Face, Loop};
use body::{Shapes, Topology};
use geom::{Frame, Surface};
use num::{Error, Result, Vec3};
use std::collections::{BTreeMap, BTreeSet};

/// The ball in a corner of three roundings.
#[derive(Clone, Copy, Debug)]
pub(super) struct Rest {
    pub corner: u32,
    centre: Vec3,
    /// The three faces, each with the place that the ball touches and the way out of the body there.
    touches: [(u32, Vec3, Vec3); 3],
}

/// The corners in which exactly three of these edges end, all with the same radius and all outer or all inner ones, and
/// where the body has no other edges.
pub(super) fn corners(shapes: &Shapes, topology: &Topology, edges: &[(u32, f64)]) -> Result<BTreeSet<u32>> {
    let mut ends: BTreeMap<u32, Vec<(u32, f64)>> = BTreeMap::new();
    for (edge, radius) in edges {
        for corner in topology.edges[*edge as usize].corners.into_iter().flatten() {
            ends.entry(corner).or_default().push((*edge, *radius));
        }
    }
    let mut sights = Sights::new(shapes, topology);
    let mut found = BTreeSet::new();
    for (corner, ends) in ends.into_iter().filter(|(_, ends)| ends.len() == 3) {
        let all = topology.edges.iter().flat_map(|edge| edge.corners.into_iter().flatten());
        if all.filter(|other| *other == corner).count() != 3 || ends.iter().any(|end| end.1 != ends[0].1) {
            continue;
        }
        let mut outer = Vec::new();
        for (edge, _) in &ends {
            let known = &topology.edges[*edge as usize];
            let first = known.corners.is_some_and(|pair| pair[0] == corner);
            outer.push(sights.at(*edge, if first { known.curve.start } else { known.curve.end })?.outer());
        }
        if outer.iter().all(|one| *one == outer[0]) {
            found.insert(corner);
        }
    }
    Ok(found)
}

impl Rest {
    /// Lets a ball grow out of the corner until it has the radius of this chain.
    pub fn new(shapes: &Shapes, topology: &Topology, ring: &Ring, corner: u32) -> Result<Rest> {
        const GROWING: f64 = 32.0;
        const LEAST: f64 = 1e-4;
        let ends = |edge: &&body::Edge| edge.corners.is_some_and(|pair| pair.contains(&corner));
        let faces: BTreeSet<u32> = topology.edges.iter().filter(ends).flat_map(|edge| &edge.faces).copied().collect();
        let faces: Vec<u32> = faces.into_iter().collect();
        let &[a, b, c] = faces.as_slice() else {
            return Err(missing("a rounding along edges that branch between other than three faces"));
        };
        let finders = Finders::default();
        let mut sides = [a, b, c].map(|face| Side::new(shapes, topology, &finders, Touch::Face(face), ring.outer));
        let mut centre = topology.corners[corner as usize];
        // The part of the radius that it has, and how much more it gets next: less where it does not get on
        let (mut size, mut more) = (0.0, 1.0 / GROWING);
        while size < 1.0 {
            let next = f64::min(size + more, 1.0);
            let reach = ring.sign() * ring.radius * next;
            let mut inside = true;
            let place = common(centre, |p| {
                let off = |side: &mut Side| side.look(p).map(|(off, out)| (off - reach, out));
                let [a, b, c] = &mut sides;
                let all = off(a).zip(off(b)).zip(off(c)).map(|((a, b), c)| [a, b, c]);
                inside &= all.is_some();
                all
            });
            match place {
                Some(place) => (centre, size) = (place, next),
                None if more > LEAST => more /= 2.0,
                None if inside && size > 0.0 => {
                    return Err(Error::refused("the ball is too large to rest in a corner of three of the edges"));
                }
                None => return Err(missing("a rounding along edges that branch where no ball finds a rest")),
            }
        }
        let reach = ring.sign() * ring.radius;
        let mut touches = [(0, centre, centre); 3];
        for ((touch, side), face) in touches.iter_mut().zip(&mut sides).zip([a, b, c]) {
            let (_, out) = side.look(centre).ok_or_else(|| Error::broken("a face has no direction"))?;
            *touch = (face, centre - out * reach, out);
        }
        Ok(Rest { corner, centre, touches })
    }

    pub fn centre(&self) -> Vec3 {
        self.centre
    }

    /// The ball there, as it touches the faces beside an edge.
    fn place(&self, faces: [u32; 2], radius: f64) -> Result<Place> {
        let on = |face: u32| self.touches.iter().find(|touch| touch.0 == face);
        let odd = || missing("a rounding along edges that branch at the end of a face beside them");
        let (left, right) = (on(faces[0]).ok_or_else(odd)?, on(faces[1]).ok_or_else(odd)?);
        Ok(Place { centre: self.centre, out: [left.2, right.2], touch: [left.1, right.1], radius, at: 0.0 })
    }

    /// The end of a chain at this ball, if the ball on its way has come by here.
    pub fn cap(&self, rolling: &mut Rolling, faces: [u32; 2], radius: f64) -> Result<Option<Cap>> {
        let place = self.place(faces, radius)?;
        let beside = |pair: &[Place]| {
            let way = pair[1].centre - pair[0].centre;
            let part = ((self.centre - pair[0].centre).dot(way) / way.dot(way)).clamp(0.0, 1.0);
            (pair[0].centre + way * part - self.centre).length() < radius * STEP / 4.0
        };
        if !rolling.places.windows(2).any(beside) {
            return Ok(None);
        }
        rolling.end_at(&[place])?;
        Ok(Some(Cap {
            cuts: Vec::new(),
            knots: Vec::new(),
            gone: Vec::new(),
            begin: place,
            behind: 0,
            rest: Some(*self),
        }))
    }
}

impl Patch<'_> {
    /// The end of a rounding at a resting ball: an arc. The three roundings share the places that the ball touches.
    pub fn at_rest(&mut self, rest: &Rest, beside: [u32; 2], radius: f64) -> Result<Across> {
        let place = rest.place(beside, radius)?;
        let mut corners = [0; 2];
        for side in 0..2 {
            let key = (rest.corner, beside[side]);
            corners[side] = match self.rests.get(&key) {
                Some(corner) => *corner,
                None => self.corner(place.touch[side]),
            };
            self.rests.insert(key, corners[side]);
        }
        let edge = self.edge(arc(rest.centre, place.touch, radius)?, corners[0], corners[1]);
        let sides = vec![body::exact::Side { edge, forward: true }];
        self.arcs.entry(rest.corner).or_default().extend(&sides);
        Ok(Across { corners, sides })
    }

    /// The pieces of the balls between the three arcs of each corner.
    pub fn balls(&mut self, rings: &[&Ring]) -> Result<()> {
        for (corner, mut left) in std::mem::take(&mut self.arcs) {
            let odd = || missing("a rounding along edges that branch and do not come together");
            let rest = |ring: &&Ring| {
                let rest = ring.rests.iter().flatten().find(|rest| rest.corner == corner).copied();
                Some((rest?, ring.outer, ring.radius))
            };
            let (rest, outer, radius) = rings.iter().find_map(rest).ok_or_else(odd)?;
            let mut around = vec![left.pop().ok_or_else(odd)?];
            while !left.is_empty() {
                let end = self.ends(around[around.len() - 1]).1;
                let next = left.iter().position(|side| self.ends(*side).0 == end).ok_or_else(odd)?;
                around.push(left.swap_remove(next));
            }
            if around.len() != 3 || self.ends(around[2]).1 != self.ends(around[0]).0 {
                return Err(odd());
            }
            // Its poles lie far away from this piece
            let middle = rest.touches.iter().fold(Vec3::ZERO, |sum, touch| sum + (touch.1 - rest.centre));
            let frame =
                Frame::around(rest.centre, middle).filter(|_| middle.length() > SAME * radius).ok_or_else(odd)?;
            let frame = Frame { origin: rest.centre, x: frame.z, y: frame.x, z: frame.y };
            self.whole.faces.push(Face {
                name: String::new(),
                color: None,
                surface: Surface::Sphere { frame, radius },
                flipped: !outer,
                loops: vec![Loop::Edges(around)],
            });
        }
        Ok(())
    }
}
