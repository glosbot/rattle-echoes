// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The border and the strips, in one body.
//!
//! Two slabs lie on each other: the lower one in full width up to the floor of the rebates, the upper one only as wide as
//! the middle of the strips. In each slab the strips are a lattice of their own that ends at the inner side of the wall.
//! Only the border goes on into the groove: the strips must not run into the wall.

use super::section::Section;
use crate::board::{Board, Silhouette, is_sound};
use crate::lattice::{Lattice, into_component};
use crate::stack::WALL_WIDTH;
use cad::*;

/// The name of the base in one piece.
const NAME: &str = "panels_base";

/// The panels base before it is cut in two.
#[derive(Debug)]
pub struct Frame<'a> {
    /// The empty component into which it is built.
    pub component: &'a Component,
    /// The border of the sign.
    pub silhouette: &'a Silhouette,
    /// Its measures.
    pub section: Section,
    /// Its strips in their full width.
    pub strips: Lattice,
}

/// The names of the strips of a slab.
struct Names {
    /// What they are, for a message.
    what: &'static str,
    /// The body.
    body: &'static str,
    /// The sketch that cuts them off at the wall.
    clip: &'static str,
}

impl Frame<'_> {
    /// Builds both slabs and cuts off what stands out over the outline of the sign.
    #[track_caller]
    pub fn build(&self) -> Result<BRepBody> {
        let Section { middle, rebate, border, back, floor, front, panel, .. } = self.section;
        let border_from = self.section.border_from();

        let lower = Board::new(self.component, "03_pb_floor", back, floor - back)?;
        let within = (border_from, WALL_WIDTH);
        let base = lower.ring("03_pb_border", self.silhouette, within, NAME, "panels_base border ring")?;
        let names = Names { what: "floor", body: "pb_strip_floor", clip: "03_pb_strip_clip" };
        lower.join(&base, &[self.strips_on(&lower, &self.strips, &names)?])?;
        base.set_name(NAME)?;

        let upper = Board::new(self.component, "03_pb_land", floor, panel)?;
        let mut lands = Vec::new();
        if border - rebate > 1e-6 {
            // An oddity of the original: it gives the points of this ring at the back of the base too. Only their height in
            // the sketch is wrong by that.
            let within = (border_from, WALL_WIDTH - rebate);
            let (name, what) = ("03_pb_border_land", "panels_base border land");
            lands.push(upper.drawn_at(back).ring(name, self.silhouette, within, "pb_border_land", what)?);
        }
        let names = Names { what: "land", body: "pb_strip_land", clip: "03_pb_land_clip" };
        lands.push(self.strips_on(&upper, &self.strips.with_half_width(middle / 2.0), &names)?);
        upper.join(&base, &lands)?;
        base.set_name(NAME)?;

        // The top design ends at the outline, so nothing of the base may stand out over it.
        let (name, what) = ("03_pb_silhouette_clip", "panels_base silhouette clip");
        let all = lower.as_thick_as(front - back);
        all.trim(&base, all.piece(name, &self.silhouette.corners, "pb_silhouette_clip", what)?)?;
        base.set_name(NAME)?;
        match is_sound(&base)? {
            true => Ok(base),
            false => Err(Stop::runtime("panels_base body invalid or non-solid after assembly")),
        }
    }

    /// The strips on a slab, cut off at the inner side of the wall.
    #[track_caller]
    fn strips_on(&self, slab: &Board, strips: &Lattice, names: &Names) -> Result<BRepBody> {
        let Names { what, body, clip } = names;
        let whole = strips.in_one_piece(self.component, slab.z, slab.thickness, &format!("panels_base {what}"), "")?;
        let strips = into_component(self.component, &whole)?;
        strips.set_name(body)?;
        let fault = format!("Expected 1 cavity profile in {clip}");
        let room = slab.within(clip, self.silhouette, WALL_WIDTH, &format!("{clip}_body"), &fault)?;
        slab.trim(&strips, room)?;
        Ok(strips)
    }
}
