// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The base: the pendant with wired lights and buttons whose printed parts this design starts from. Here are the numbers
//! that are taken over from it. They come from the contract; none of them is decided here.

use crate::contract::{Contract, Entry, NUMBERS, PARTS};
use crate::flat::{Ray, Span, Xy, polar};
use cad::{Outside, Result};

/// The numbers of the base. Those that are needed everywhere have a name of their own, the others are looked up with `at`.
#[derive(Clone, Debug)]
pub struct Base {
    frozen: Contract,
    more: Contract,
    /// The outer radius of the shell.
    pub outer: f64,
    /// The radius of its bore.
    pub bore: f64,
    /// Where the shell ends at the rear.
    pub shell_rear: f64,
    /// The inner face of the Lid, on which everything stands.
    pub lid_face: f64,
    /// Its outer face.
    pub lid_rear: f64,
    /// The ring on the Lid that goes into the bore: its two radii.
    pub lip: Span,
    /// How high that ring is.
    pub lip_top: f64,
    /// Where the MODE button is.
    pub mode: Ray,
    /// The angle of that place.
    pub mode_degrees: f64,
}

impl Base {
    /// Reads the numbers.
    pub fn read(outside: &dyn Outside) -> Result<Base> {
        let frozen = Contract::open(NUMBERS, outside)?;
        let more = Contract::open(PARTS, outside)?;
        let all = frozen.all();
        let mode_degrees = all.number("button_base_look.look.value.angle_deg")?;
        Ok(Base {
            outer: all.number("shell.r_outer.value")?,
            bore: all.number("shell.r_bore.value")?,
            shell_rear: all.number("shell.z_rear_face.value")?,
            lid_face: all.number("z_stack.z_lid_face.value")?,
            lid_rear: all.number("z_stack.z_lid_rear.value")?,
            lip: all.span("lid.lip.value.R")?,
            lip_top: all.number("lid.lip.value.z_top")?,
            mode: Ray::at(mode_degrees),
            mode_degrees,
            frozen,
            more,
        })
    }

    /// A value by its group and name, for example `"drawer.cavity"`.
    #[track_caller]
    pub fn at(&self, name: &str) -> Result<Entry<'_>> {
        self.frozen.all().value(name)
    }

    /// One number by its group and name.
    #[track_caller]
    pub fn number(&self, name: &str) -> Result<f64> {
        self.at(name)?.number("")
    }

    /// A value that was measured later than the others.
    #[track_caller]
    pub fn extra(&self, name: &str) -> Result<Entry<'_>> {
        self.more.all().value(&format!("base_extra.{name}"))
    }

    /// The parts of the base, each with its hash and its place.
    pub fn files(&self) -> Result<Vec<(&str, Entry<'_>)>> {
        self.more.all().entries("files")
    }

    /// The four posts on the Lid that carry the sleeve.
    pub fn sleeve_posts(&self) -> Result<Vec<SleevePost>> {
        let posts = self.at("lid.bosses_base")?;
        let (away, across, z) = (posts.number("R")?, posts.number("d")?, posts.span("z")?);
        let degrees = posts.numbers("deg")?;
        Ok(degrees.into_iter().map(|degrees| SleevePost { degrees, away, radius: across / 2.0, z }).collect())
    }
}

/// One of the posts on the Lid that carry the sleeve.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SleevePost {
    /// Where it stands around the axis.
    pub degrees: f64,
    /// How far from the axis.
    pub away: f64,
    /// Its radius.
    pub radius: f64,
    /// In height.
    pub z: Span,
}

impl SleevePost {
    /// Its middle.
    pub fn centre(self) -> Xy {
        polar(self.away, self.degrees)
    }
}
