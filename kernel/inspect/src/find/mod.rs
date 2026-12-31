// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Recognising features of a body from its faces and edges alone: holes, bosses, roundings, bevels, pockets and ribs.
//! No history is used, so a body from a file is read like one made here. Surfaces are those of the faces; a spline face
//! is only seen as a rounding.

mod bevels;
mod bosses;
mod ends;
mod holes;
mod look;
mod pattern;
mod pockets;
mod ribs;
mod roundings;
mod walls;

pub use bevels::Bevelled;
pub use bosses::Boss;
pub use holes::{Bottom, Hole, HoleKind, Step};
pub use pattern::{HoleGroup, Pattern, aligned, hole_groups};
pub use pockets::Pocket;
pub use ribs::Rib;
pub use roundings::Blend;

use crate::Subject;
use look::Look;
use num::{Result, Vec3};

/// All features of a body.
#[derive(Clone, Debug, PartialEq)]
pub struct Features {
    /// See [`Subject::holes`].
    pub holes: Vec<Hole>,
    /// See [`Subject::bosses`].
    pub bosses: Vec<Boss>,
    /// See [`Subject::roundings`].
    pub roundings: Vec<Blend>,
    /// See [`Subject::bevels`].
    pub bevels: Vec<Bevelled>,
    /// See [`Subject::pockets`].
    pub pockets: Vec<Pocket>,
    /// See [`Subject::ribs`].
    pub ribs: Vec<Rib>,
    /// The faces that belong to no feature, in rising order.
    pub plain: Vec<u32>,
}

impl Subject<'_> {
    /// All lists at once, much quicker than one call for each: pockets seen from `up`, bevels up to `widest` millimetres.
    ///
    /// A face belongs to at most one feature of each kind, but may belong to several kinds: the countersink of a hole is a
    /// bevel too, and a rounded rim of a hole is both part of it and a rounding. An `Argument` for an `up` without a
    /// length. A surface body is answered as far as its faces say something; without a closed outside it has no hollow
    /// and convex, so expect few features there.
    pub fn features(&self, up: Vec3, widest: f64) -> Result<Features> {
        let look = Look::new(self)?;
        let holes = look.holes()?;
        let bosses = look.bosses(&holes)?;
        let ribs = look.ribs()?;
        let bevels = look.bevels(widest)?;
        let roundings = look.roundings(&holes, &bosses, &bevels)?;
        let mut taken: Vec<u32> = holes.iter().flat_map(|h| h.faces.iter().copied()).collect();
        taken.extend(bosses.iter().flat_map(|b| b.faces.iter().copied()));
        let ribbed: Vec<u32> = ribs.iter().flat_map(|r| r.faces.iter().copied()).collect();
        let pockets = look.pockets(up, &taken, &ribbed)?;
        let mut used = vec![false; look.faces.len()];
        let lists = holes
            .iter()
            .map(|h| &h.faces)
            .chain(bosses.iter().map(|b| &b.faces))
            .chain(roundings.iter().map(|r| &r.faces))
            .chain(bevels.iter().map(|b| &b.faces))
            .chain(pockets.iter().flat_map(|p| [&p.floors, &p.walls]))
            .chain(ribs.iter().map(|r| &r.faces));
        for &face in lists.flatten() {
            used[face as usize] = true;
        }
        let plain = (0..).zip(used).filter(|(_, used)| !used).map(|(face, _)| face).collect();
        Ok(Features { holes, bosses, roundings, bevels, pockets, ribs, plain })
    }
}
