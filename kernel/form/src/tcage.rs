// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Cages with T-junctions: a face may have more points on its sides than its four corners, so rows of points end where they
//! are no longer needed (T-splines).
//!
//! T. Sederberg, J. Zheng, A. Bakenov and A. Nasri, "T-splines and T-NURCCs" (2003). Each edge has a length in the
//! parameters of the surface, its *step*. Each point has a function that says how much it counts where: a product of two
//! cubic splines, whose knots are the next two lines of the net that a ray from the point meets in each direction. Where no
//! T-junction is near, the rules of Catmull and Clark hold as in every `Cage`, also in special points and at sharp edges.
//!
//! The surface is worked out by going over to a cage without T-junctions that has the same surface (`fine.rs`).

use crate::cage::{Cage, edge};
use crate::fine::Fine;
use num::{Error, Result, Vec3};
use std::collections::BTreeMap;

/// The smallest step is this power of a half.
const FINEST: u32 = 6;
/// Rounds in which `divided` may add further lines.
const ROUNDS: usize = 40;
/// How far the surface may move when points are added, as a part of the size of the cage: rounding.
const SAME: f64 = 1e-9;

/// A face of a cage with T-junctions: a rectangle in the parameters of the surface.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TFace {
    /// The points on the four sides, counter-clockwise from outside. Each side begins with its corner and leaves out the
    /// next one. More than one point means T-junctions on this side.
    pub sides: [Vec<u32>; 4],
}

/// In which direction a face is divided.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cut {
    /// Across its first side: from the middle of the first side to that of the third.
    First,
    /// Across its second side: from the middle of the second side to that of the fourth.
    Second,
    /// Both, into four faces.
    Both,
}

/// A cage whose faces may have T-junctions on their sides.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TCage {
    /// In millimetres.
    pub points: Vec<Vec3>,
    /// The faces.
    pub faces: Vec<TFace>,
    /// How long an edge is in the parameters of the surface, by its two points, the smaller number first: 1, a half, a
    /// quarter and so on, or a sum of these. An edge that is not here has the length 1.
    pub steps: BTreeMap<[u32; 2], f64>,
    /// The edges that stay sharp, as in `Cage`; only `f64::INFINITY`.
    pub creases: BTreeMap<[u32; 2], f64>,
    /// The points that stay sharp, as in `Cage`; only `f64::INFINITY`.
    pub corners: BTreeMap<u32, f64>,
}

impl TCage {
    /// A cage as one that may get T-junctions. Refused when a face has not four corners (`Cage::refined` divides such faces).
    /// A `Limit`: something that is sharp for some steps only.
    pub fn of(cage: &Cage) -> Result<TCage> {
        cage.check()?;
        if let Some(face) = cage.faces.iter().position(|face| face.len() != 4) {
            return Err(Error::refused(format!(
                "a cage with T-junctions needs four corners at each face, not at face {face}"
            )));
        }
        let faces = cage.faces.iter().map(|f| TFace { sides: [vec![f[0]], vec![f[1]], vec![f[2]], vec![f[3]]] });
        let result = TCage {
            points: cage.points.clone(),
            faces: faces.collect(),
            steps: BTreeMap::new(),
            creases: cage.creases.clone(),
            corners: cage.corners.clone(),
        };
        result.check()?;
        Ok(result)
    }

    /// The step of an edge.
    pub fn step(&self, a: u32, b: u32) -> f64 {
        self.steps.get(&edge(a, b)).copied().unwrap_or(1.0)
    }

    /// The faces with all their points as corners.
    pub(crate) fn outline(&self) -> Cage {
        Cage {
            points: self.points.clone(),
            faces: self.faces.iter().map(|face| face.sides.concat()).collect(),
            creases: self.creases.clone(),
            corners: self.corners.clone(),
        }
    }

    /// The points that lie on a side of a face without being a corner of it, each with that face.
    pub fn junctions(&self) -> Vec<(u32, u32)> {
        let of = |(number, face): (usize, &TFace)| {
            let inner = face.sides.iter().flat_map(|side| side[1..].iter().map(move |p| (*p, number as u32)));
            inner.collect::<Vec<_>>()
        };
        self.faces.iter().enumerate().flat_map(of).collect()
    }

    /// Says what is wrong: what `Cage::check` says of the net, a side without its corner, an edge whose step is not made of
    /// halves down to 1/64, sides of one face that lie opposite to each other with different lengths, and a sharpness that is
    /// not infinite.
    pub fn check(&self) -> Result<()> {
        if let Some(face) = self.faces.iter().position(|face| face.sides.iter().any(Vec::is_empty)) {
            return Err(Error::refused(format!("face {face} of the cage has a side without a corner")));
        }
        self.outline().check()?;
        if self.creases.values().chain(self.corners.values()).any(|s| s.is_finite()) {
            return Err(Error::limit("a cage with T-junctions that is sharp for some steps only"));
        }
        self.finest()?;
        for (number, face) in self.faces.iter().enumerate() {
            let long = [0, 1, 2, 3].map(|side| self.length(face, side));
            if long[0] != long[2] || long[1] != long[3] {
                return Err(Error::refused(format!(
                    "the sides of face {number} of the cage have the steps {long:?}: opposite ones have to be equal"
                )));
            }
        }
        Ok(())
    }

    /// The length of a side in the parameters.
    fn length(&self, face: &TFace, side: usize) -> f64 {
        let own = &face.sides[side];
        let next = face.sides[(side + 1) % 4][0];
        (0..own.len()).map(|i| self.step(own[i], own.get(i + 1).copied().unwrap_or(next))).sum()
    }

    /// The power of a half of which every step is a multiple.
    pub(crate) fn finest(&self) -> Result<u32> {
        let mut finest = 0;
        for ([a, b], step) in &self.steps {
            let fits = |k: &u32| (step * f64::from(1u32 << k)).fract() == 0.0;
            let power = (0..=FINEST).find(fits).filter(|_| *step > 0.0 && *step <= 1024.0);
            let power = power.ok_or_else(|| {
                Error::refused(format!("the edge {a}-{b} has the step {step}, which is no sum of halves down to 1/64"))
            })?;
            finest = finest.max(power);
        }
        Ok(finest)
    }

    /// A cage without T-junctions that has the same smooth surface: every step is divided into the smallest one.
    ///
    /// Refused is what `check` refuses. A `Limit`: T-junctions so near to a special point, to the end of a sharp edge or to
    /// each other that the functions of the points do not add up to one.
    pub fn to_cage(&self) -> Result<Cage> {
        self.check()?;
        Ok(Fine::new(self, self.finest()?)?.cage)
    }

    /// Divides faces in the middle without moving the surface at all. The new points lie where they have to, and points
    /// nearby move. Where more points are needed for that than those asked for, further faces are divided beside the
    /// chosen ones, so a line can go on until it ends at a rim.
    ///
    /// Moving a new point afterwards changes only a small part of the surface. That is what T-junctions are for.
    ///
    /// The faces keep their numbers, each with the half next to its first corner; the others come at the end.
    ///
    /// Refused: a face that is not there or named twice. A `Limit`: lines that would have to come within two faces of a
    /// special point. A round corner of a rim is one, too: divide first and make the corner round afterwards.
    pub fn divided(&self, faces: &[u32], cut: Cut) -> Result<TCage> {
        self.check()?;
        let mut sorted = faces.to_vec();
        sorted.sort_unstable();
        if faces.is_empty() || sorted.windows(2).any(|pair| pair[0] == pair[1]) {
            return Err(Error::refused("no face to divide, or one named twice"));
        }
        if sorted.last().is_some_and(|last| *last as usize >= self.faces.len()) {
            return Err(Error::refused("a face to divide is not in the cage"));
        }
        let mut now = self.clone();
        for &face in faces {
            match cut {
                Cut::First => drop(now.cut(face, 0)?),
                Cut::Second => drop(now.cut(face, 1)?),
                Cut::Both => {
                    let other = now.cut(face, 0)?;
                    now.cut(face, 1)?;
                    now.cut(other, 1)?;
                }
            }
        }
        let size = self.points.iter().map(|p| (*p - self.points[0]).length()).fold(0.0, f64::max);
        for _ in 0..ROUNDS {
            now.check()?;
            let depth = now.finest()?.max(self.finest()?);
            let old = Fine::new(self, depth)?;
            // Both nets divide the same faces, so the same places have to be found in them: by the points that are in both
            let moved = Fine::topology(&now, depth)?;
            let same = old.matched(&moved)?;
            let Some((points, open)) = moved.pulled_back(&now, &old, &same, SAME * size)? else {
                return Err(Error::limit(
                    "faces of a cage are divided so near to a special point that lines run into it",
                ));
            };
            if open.is_empty() {
                now.points = points;
                return Ok(now);
            }
            // First the lines that end where the surface is not the old one, then all
            let ends = now.junctions();
            let near: Vec<(u32, u32)> = ends.iter().copied().filter(|(_, face)| open.contains(face)).collect();
            let mut any = false;
            for (point, face) in if near.is_empty() { ends } else { near } {
                any |= now.go_on(point, face)?;
            }
            if !any {
                break;
            }
        }
        Err(Error::limit(
            "dividing these faces of a cage would move its surface: the lines come within two faces of a special point, \
             such as a round corner of a rim",
        ))
    }

    /// Leads the line that ends in a T-junction on through the face. False when the face was divided there already.
    fn go_on(&mut self, point: u32, face: u32) -> Result<bool> {
        let own = &self.faces[face as usize];
        for side in 0..4 {
            if let Some(at) = own.sides[side][1..].iter().position(|p| *p == point) {
                let from: f64 = (0..=at).map(|i| self.step(own.sides[side][i], own.sides[side][i + 1])).sum();
                let whole = self.length(own, side);
                // Counted along the first or the second side, whichever lies in the same direction
                let from = if side < 2 { from } else { whole - from };
                self.cut_at(face, side % 2, from)?;
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn cut(&mut self, face: u32, side: usize) -> Result<u32> {
        let half = self.length(&self.faces[face as usize], side) * 0.5;
        self.cut_at(face, side, half)
    }

    /// Divides a face by a line across its side 0 or 1, at a place along that side. The part before it keeps the number.
    fn cut_at(&mut self, face: u32, side: usize, at: f64) -> Result<u32> {
        let far = side + 2;
        let whole = self.length(&self.faces[face as usize], side);
        let start = self.point_at(face, side, at)?;
        let end = self.point_at(face, far, whole - at)?;
        let across = self.length(&self.faces[face as usize], (side + 1) % 4);
        let own = self.faces[face as usize].clone();
        let split = |side: usize, point: u32| {
            let at = own.sides[side].iter().position(|p| *p == point).unwrap_or(0);
            (own.sides[side][..at].to_vec(), own.sides[side][at..].to_vec())
        };
        let ((before, after), (far_after, far_before)) = (split(side, start), split(far, end));
        let next = (side + 1) % 4;
        let last = (side + 3) % 4;
        let mut one = own.clone();
        one.sides[side] = before;
        one.sides[next] = vec![start];
        one.sides[far] = far_before;
        let mut two = own.clone();
        two.sides[side] = after;
        two.sides[far] = far_after;
        two.sides[last] = vec![end];
        if across != 1.0 {
            self.steps.insert(edge(start, end), across);
        }
        self.faces[face as usize] = one;
        self.faces.push(two);
        Ok(self.faces.len() as u32 - 1)
    }

    /// The point at a place along a side of a face, a new one if there is none yet.
    fn point_at(&mut self, face: u32, side: usize, at: f64) -> Result<u32> {
        let own = self.faces[face as usize].clone();
        let next = own.sides[(side + 1) % 4][0];
        let mut from = 0.0;
        for (i, &a) in own.sides[side].iter().enumerate() {
            let b = own.sides[side].get(i + 1).copied().unwrap_or(next);
            let step = self.step(a, b);
            if at == from {
                return Ok(a);
            }
            if at < from + step {
                let share = (at - from) / step;
                let new = self.points.len() as u32;
                self.points.push(self.points[a as usize] * (1.0 - share) + self.points[b as usize] * share);
                for other in &mut self.faces {
                    let corners = [0, 1, 2, 3].map(|k| other.sides[(k + 1) % 4][0]);
                    for (own, next) in other.sides.iter_mut().zip(corners) {
                        let after = |i: usize| own.get(i + 1).copied().unwrap_or(next);
                        let found = (0..own.len()).find(|i| edge(own[*i], after(*i)) == edge(a, b));
                        if let Some(i) = found {
                            own.insert(i + 1, new);
                        }
                    }
                }
                self.steps.remove(&edge(a, b));
                for (point, step) in [(a, at - from), (b, from + step - at)] {
                    if step != 1.0 {
                        self.steps.insert(edge(point, new), step);
                    }
                }
                if let Some(sharp) = self.creases.remove(&edge(a, b)) {
                    self.creases.insert(edge(a, new), sharp);
                    self.creases.insert(edge(new, b), sharp);
                }
                return Ok(new);
            }
            from += step;
        }
        Err(Error::broken("a place beyond the side of a face"))
    }
}
