// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! How well two faces go on into each other along their common edge.

use crate::wall::angle;
use crate::{Spot, Subject};
use num::{Error, Result, Vec3};

/// The border between two faces in one place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Border {
    /// The parameter on the curve of the edge.
    pub t: f64,
    /// The place on the edge.
    pub point: Vec3,
    /// The nearest places on both faces.
    pub sides: [Spot; 2],
    /// The largest distance between the edge and the two faces there, in millimetres.
    pub gap: f64,
    /// The angle between the normals of both faces, in radians: 0 where they go on smoothly.
    pub kink: f64,
    /// Above 0 the body is convex there, below 0 it is hollow; 0 where both faces go on smoothly.
    pub fold: f64,
    /// How the first and the second face bend across the edge, in 1/mm, above 0 where the body is convex. `None` where one
    /// of them has no bend, as in a tip.
    pub bends: Option<[f64; 2]>,
}

/// An edge between two faces, with its worst places.
#[derive(Clone, Debug, PartialEq)]
pub struct Seam {
    /// The number of the edge in the topology.
    pub edge: u32,
    /// Its two faces.
    pub faces: [u32; 2],
    /// Where the gap is widest.
    pub gap: Border,
    /// Where the kink is largest.
    pub kink: Border,
    /// Where the kink is smallest.
    pub least_kink: Border,
    /// Where the bend across the edge jumps most. `None` where the faces have no bend.
    pub jump: Option<Border>,
}

/// How smoothly two faces go on into each other.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    /// There is a gap.
    Apart,
    /// They only meet, in a kink (G0).
    Meets,
    /// They have one direction, but the bend jumps (G1), as beside a rounding.
    Tangent,
    /// The bend goes on, too (G2).
    Bends,
}

/// Up to where two faces count as going on into each other.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Smooth {
    /// The widest gap, in millimetres.
    pub gap: f64,
    /// The largest kink, in radians.
    pub kink: f64,
    /// The largest jump of the bend, in 1/mm.
    pub jump: f64,
}

impl Default for Smooth {
    /// 0.001 mm, 0.1 degrees and 0.0001/mm: the last is the bend of a ball 10 m in radius.
    fn default() -> Smooth {
        Smooth { gap: 0.001, kink: 0.1f64.to_radians(), jump: 1e-4 }
    }
}

/// Places along an edge that are looked at before the best ones are made better.
const PLACES: usize = 32;

impl Border {
    /// How much the bend jumps across the edge, in 1/mm.
    pub fn jump(&self) -> Option<f64> {
        self.bends.map(|[a, b]| (a - b).abs())
    }
}

impl Seam {
    /// How smoothly the two faces go on, in their worst place.
    pub fn level(&self, limits: &Smooth) -> Level {
        if self.gap.gap > limits.gap {
            Level::Apart
        } else if self.kink.kink > limits.kink {
            Level::Meets
        } else if self.jump.and_then(|jump| jump.jump()).is_none_or(|jump| jump > limits.jump) {
            Level::Tangent
        } else {
            Level::Bends
        }
    }
}

impl Subject<'_> {
    /// How two faces meet in one place of the edge between them. `t` is a parameter of the curve of the edge between its
    /// ends. Refused for a free border, an `Argument` for an edge that is not there and for a parameter beside it. A
    /// `Limit` where a face has no direction, as in the tip of a cone.
    pub fn border(&self, edge: u32, t: f64) -> Result<Border> {
        let own = self.topology.edges.get(edge as usize);
        let own = own.ok_or_else(|| Error::argument("the body has no such edge"))?;
        let [a, b] = own.faces[..] else { return Err(Error::refused("a free border has one face only")) };
        let (low, high) = (own.curve.start.min(own.curve.end), own.curve.start.max(own.curve.end));
        let slack = 1e-9 * (1.0 + low.abs().max(high.abs()));
        if !(t >= low - slack && t <= high + slack) {
            return Err(Error::argument("the edge does not reach to this parameter"));
        }
        let point = own.curve.curve.point(t);
        let side = |face: u32| -> Result<Spot> {
            let ground = self.ground(face)?;
            let foot = ground.nearest(point);
            let normal = ground.out(foot.u, foot.v);
            let normal = normal.ok_or_else(|| Error::limit("a face has no direction at the end of an edge"))?;
            Ok(Spot { face, u: foot.u, v: foot.v, point: ground.surface.point(foot.u, foot.v), normal, area: 0.0 })
        };
        let sides = [side(a)?, side(b)?];
        let [one, two] = &sides;
        let gap = (one.point - point).length().max((two.point - point).length()).max((one.point - two.point).length());
        let kink = angle(one.normal, two.normal);
        let mut along = own.curve.curve.tangent(t).ok_or_else(|| Error::limit("an edge stands still"))?;
        // Seen from outside, a face lies on the left of the way around it.
        let loops = &self.topology.faces[a as usize].loops;
        let walked = loops.iter().flat_map(|own| &own.edges).find(|(number, _)| *number == edge);
        if walked.is_some_and(|(_, against)| *against) != (own.curve.end < own.curve.start) {
            along = -along;
        }
        let into = one.normal.cross(along);
        let fold = -kink.abs() * two.normal.dot(into).signum();
        let bend = |spot: &Spot| -> Result<Option<f64>> {
            Ok(self.bend(spot)?.and_then(|bend| bend.along(spot.normal.cross(along))))
        };
        let bends = bend(one)?.zip(bend(two)?).map(|(a, b)| [a, b]);
        Ok(Border { t, point, sides, gap, kink, fold: if kink == 0.0 { 0.0 } else { fold }, bends })
    }

    /// The border between two faces along an edge, with its worst places: the best of 33 places along the edge, made
    /// better between their neighbours. Errors as for [`Subject::border`].
    pub fn seam(&self, edge: u32) -> Result<Seam> {
        let own = self.topology.edges.get(edge as usize);
        let own = own.ok_or_else(|| Error::argument("the body has no such edge"))?;
        let [a, b] = own.faces[..] else { return Err(Error::refused("a free border has one face only")) };
        let (start, end) = (own.curve.start, own.curve.end);
        let at = |part: f64| self.border(edge, start + (end - start) * part);
        // In a tip at the end of an edge a face has no direction. What lies beside it counts.
        let edges = [0.0, 1.0].map(|part| at(part).is_ok());
        let place = |i: usize| match i {
            0 if !edges[0] => 1e-6,
            PLACES if !edges[1] => 1.0 - 1e-6,
            i => i as f64 / PLACES as f64,
        };
        let found: Vec<Border> = (0..=PLACES).map(|i| at(place(i))).collect::<Result<_>>()?;
        let worst = |value: &dyn Fn(&Border) -> Option<f64>| -> Result<Option<Border>> {
            let values = found.iter().enumerate().filter_map(|(i, border)| Some((i, value(border)?)));
            let Some((i, most)) = values.rev().max_by(|a, b| a.1.total_cmp(&b.1)) else { return Ok(None) };
            let (mut best, mut most) = (found[i], most);
            let (mut low, mut high) = (place(i.saturating_sub(1)), place((i + 1).min(PLACES)));
            for _ in 0..40 {
                let (a, b) = (low + (high - low) / 3.0, high - (high - low) / 3.0);
                let (one, two) = (at(a)?, at(b)?);
                let (x, y) = (value(&one).unwrap_or(-f64::INFINITY), value(&two).unwrap_or(-f64::INFINITY));
                if x.max(y) > most {
                    (best, most) = if x > y { (one, x) } else { (two, y) };
                }
                if x > y { high = b } else { low = a }
            }
            Ok(Some(best))
        };
        let none = || Error::broken("an edge without a place");
        Ok(Seam {
            edge,
            faces: [a, b],
            gap: worst(&|border| Some(border.gap))?.ok_or_else(none)?,
            kink: worst(&|border| Some(border.kink))?.ok_or_else(none)?,
            least_kink: worst(&|border| Some(-border.kink))?.ok_or_else(none)?,
            jump: worst(&Border::jump)?,
        })
    }

    /// The borders of all edges that lie between two faces, in the order of the edges.
    pub fn seams(&self) -> Result<Vec<Seam>> {
        let between = (0..).zip(&self.topology.edges).filter(|(_, edge)| edge.faces.len() == 2);
        between.map(|(number, _)| self.seam(number)).collect()
    }
}
