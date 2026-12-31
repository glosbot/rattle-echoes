// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A free edge that goes ahead.

use super::super::face::Face;
use super::super::fit::Trace;
use super::super::{LOOKS, Rail, SAME, at, missing};
use super::STEP;
use super::until::{Reach, Until, until};
use super::walk::walk;
use body::measure::Tree;
use body::{Edge, Topology};
use geom::{DISTANCE, Surface};
use num::{Error, Result, Vec3};

pub(super) struct Front<'a> {
    /// The number of the edge.
    pub number: u32,
    pub edge: &'a Edge,
    pub rail: Rail<'a>,
    /// The number of its face.
    pub beside: usize,
    pub face: &'a Face<'a>,
    /// Its face walks it from its end to its start.
    pub backwards: bool,
    /// How far it goes.
    pub reach: Reach<'a>,
    /// It leaves the surface and goes straight.
    pub straight: bool,
}

/// The chosen edges, each once. All of them have to be free.
pub(super) fn fronts<'a>(
    topology: &'a Topology,
    faces: &'a [Face<'a>],
    chosen: &[u32],
    reach: Reach<'a>,
    straight: bool,
) -> Result<Vec<Front<'a>>> {
    let mut result: Vec<Front> = Vec::with_capacity(chosen.len());
    for &number in chosen {
        let edge = topology.edges.get(number as usize);
        let edge = edge.ok_or_else(|| Error::argument(format!("the surface body has no edge {number}")))?;
        let [face] = edge.faces[..] else {
            let near = at(edge.curve.curve.point((edge.curve.start + edge.curve.end) / 2.0));
            return Err(Error::refused(format!(
                "a surface body goes on only at its border, and edge {number} near {near} lies between two faces"
            )));
        };
        if result.iter().any(|front| front.number == number) {
            continue;
        }
        let mut sides = topology.faces[face as usize].loops.iter().flat_map(|border| &border.edges);
        let side = sides.find(|side| side.0 == number);
        let backwards = side.ok_or_else(|| Error::broken("a border that its face does not walk"))?.1;
        let (beside, rail) = (face as usize, Rail { curve: &edge.curve });
        result.push(Front { number, edge, rail, beside, face: &faces[beside], backwards, reach, straight });
    }
    Ok(result)
}

impl Front<'_> {
    /// 1 where the parameter grows as the face walks its border, -1 where it falls. An edge can run against its curve.
    fn sign(&self) -> f64 {
        let against = self.rail.curve.end < self.rail.curve.start;
        if self.backwards != against { -1.0 } else { 1.0 }
    }

    /// Where a place starts, and in which direction. Beyond the end of a spline that is beside its straight line.
    pub fn start(&self, t: f64) -> Result<(Vec3, Vec3)> {
        let (place, way) = self.rail.at(t).ok_or_else(|| Error::broken("an edge stands still"))?;
        let none = || missing(&format!("{} going on from a tip, near {}", self.face.name, at(place)));
        // Seen from outside the face lies on the left of its border
        let out = way.cross(self.normal(place).ok_or_else(none)?) * self.sign();
        Ok((place, out.unit().ok_or_else(none)?))
    }

    /// The normal of the face at a place.
    pub fn normal(&self, place: Vec3) -> Option<Vec3> {
        Some(self.face.look(place, 0.0, None)?.normal)
    }

    /// The places on the way of a place.
    fn way(&self, t: f64) -> Result<Vec<Vec3>> {
        let (from, way) = self.start(t)?;
        if self.straight {
            return Ok(vec![from, from + way * self.far(t)?]);
        }
        let foot = self.face.foot(from);
        walk(self.face.surface(), foot, way, self.far(t)?).ok_or_else(|| self.ends(from))
    }

    fn ends(&self, from: Vec3) -> Error {
        missing(&format!("{} going on {}: its surface ends before, near {}", self.face.name, self.reach, at(from)))
    }

    /// How long the way of a place is, in millimetres.
    pub fn far(&self, t: f64) -> Result<f64> {
        let to = match self.reach {
            Reach::Far(distance) => return Ok(distance),
            Reach::To(to) => to,
        };
        let (from, way) = self.start(t)?;
        let foot = if self.straight { (0.0, 0.0) } else { self.face.foot(from) };
        let is_line = self.straight || matches!(self.face.surface(), Surface::Plane { .. });
        let place = |far: f64| {
            if is_line { Some(from + way * far) } else { walk(self.face.surface(), foot, way, far)?.last().copied() }
        };
        match until(&place, to) {
            Until::There(far) => Ok(far),
            Until::Ends => Err(self.ends(from)),
            Until::Never => Err(Error::refused(format!(
                "{} going on until it reaches another face: from {} it never does",
                self.face.name,
                at(from)
            ))),
            Until::Already => Err(Error::refused(format!(
                "{} going on until it reaches another face, on which its border lies already at {}",
                self.face.name,
                at(from)
            ))),
        }
    }

    /// Where a place arrives.
    pub fn place(&self, t: f64) -> Result<Vec3> {
        self.way(t)?.last().copied().ok_or_else(|| Error::broken("a way without places"))
    }

    /// So much of the parameter is a millimetre near `t`.
    pub fn speed(&self, t: f64) -> f64 {
        1.0 / self.rail.curve.curve.derivatives(t)[1].length()
    }

    /// Refuses the new edge between two parameters when it runs against the old one anywhere: it has gone beyond the
    /// centre of a bend.
    pub fn is_ahead(&self, from: f64, to: f64) -> Result<()> {
        let old = self.rail.curve;
        let mut ahead = (to - from) * (old.end - old.start) > 0.0;
        // Where its neighbours meet, nothing is left of it
        ahead &= self.edge.corners.is_none() || (self.place(to)? - self.place(from)?).length() > SAME;
        for i in 0..=LOOKS {
            let t = from + (to - from) * i as f64 / LOOKS as f64;
            let step = STEP * self.speed(t);
            let new = self.place(t + step)? - self.place(t - step)?;
            let way = self.way(t)?;
            let [before, end] = [way[way.len() - 2], way[way.len() - 1]];
            let normal = if self.straight { self.normal(way[0]) } else { self.normal(end) };
            // As at the start: the edge, its way and the normal stand square to each other
            let along = normal.map(|normal| normal.cross(end - before) * self.sign());
            ahead &= along.is_some_and(|along| new.dot(along) > 0.0) && new.length() > 0.01 * STEP;
        }
        if ahead {
            return Ok(());
        }
        let (name, reach) = (&self.face.name, self.reach);
        let near = at(old.curve.point((old.start + old.end) / 2.0));
        Err(missing(&format!(
            "{name} going on {reach} at its border near {near}: the new border would run into itself"
        )))
    }

    /// Refuses ways that meet another part of the border, as on a round face that would go on over its other end.
    /// `others` are edges that do not touch this one.
    pub fn is_free(&self, others: &[&Edge]) -> Result<()> {
        let line = |edge: &Edge| {
            let curve = &edge.curve;
            let place =
                |i: usize| curve.curve.point(curve.start + (curve.end - curve.start) * i as f64 / PLACES as f64);
            let places: Vec<Vec3> = (0..=PLACES).map(place).collect();
            (rise(&places), Tree::line(&places))
        };
        let others: Vec<(f64, Option<Tree>)> = others.iter().map(|edge| line(edge)).collect();
        for t in self.rail.looks() {
            let way = self.way(t)?;
            let own = Tree::line(&way);
            for (other, tree) in &others {
                let (Some(own), Some(tree)) = (&own, tree) else { continue };
                let gap = own.gap(tree);
                if gap.distance < 2.0 * DISTANCE + rise(&way) + other {
                    let (name, reach) = (&self.face.name, self.reach);
                    let near = at(gap.points[1]);
                    return Err(missing(&format!(
                        "{name} going on {reach}, where it meets another part of its border near {near}"
                    )));
                }
            }
        }
        Ok(())
    }
}

impl Trace for Front<'_> {
    fn rail(&self) -> Rail<'_> {
        self.rail
    }

    fn place(&self, t: f64) -> Result<Vec3> {
        self.place(t)
    }

    fn jump(&self) -> f64 {
        // As far as in the middle: this is about rounding only
        let middle = (self.rail.curve.start + self.rail.curve.end) / 2.0;
        self.rail.kink() * self.far(middle).unwrap_or(0.0)
    }
}

/// So many places of an edge tell whether a way meets it.
const PLACES: usize = 256;

/// How far a curve can lie beside the lines between these places of it, in millimetres.
fn rise(places: &[Vec3]) -> f64 {
    let bend = |three: &[Vec3]| (three[0] + three[2] - three[1] * 2.0).length() / 8.0;
    places.windows(3).map(bend).fold(SAME, f64::max)
}
