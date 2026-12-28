// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The face at a place of a variable font.

use super::face::Face;
use super::variation::{Axis, Instance};
use super::{Result, extras};

impl Face {
    /// The axes of a variable font, none for any other font.
    pub fn axes(&self) -> &[Axis] {
        &self.variation.axes
    }

    /// The places that the font has given names.
    pub fn instances(&self) -> &[Instance] {
        &self.variation.instances
    }

    /// The same face at another place: the axes named get these values, all others their usual one. An axis that the font
    /// does not have, or a value outside its limits, is an error.
    ///
    /// Outlines, widths and measures follow the place. So do the font's programs; kerning from table `kern` does not.
    pub fn varied(&self, place: &[(&str, f64)]) -> Result<Face> {
        let values = self.variation.values(place)?;
        let mut face = self.clone();
        face.place = self.variation.normalized(&values);
        face.values = values;
        face.follow()?;
        Ok(face)
    }

    /// The place on the axes from -1 to 1, after `avar`, in steps of 1/16384: what the tables of variations are read
    /// with. Empty for a font without axes.
    pub(crate) fn place(&self) -> &[f64] {
        &self.place
    }

    /// Whether the face stands somewhere else than at the usual place.
    pub(crate) fn moved_in_space(&self) -> bool {
        self.place.iter().any(|&at| at != 0.0)
    }

    /// Works out what depends on the place: measures, extras and the font's programs.
    pub(crate) fn follow(&mut self) -> Result<()> {
        let mvar = if self.moved_in_space() { self.optional("MVAR")? } else { None };
        let change = |tag: &[u8; 4]| extras::change(mvar, tag, &self.place);
        let mut measures = self.usual_measures;
        measures.ascent += change(b"hasc")?;
        measures.descent -= change(b"hdsc")?;
        measures.line_gap += change(b"hlgp")?;
        let mut styles = extras::read(self.optional("post")?, self.table("OS/2")?, self.optional("vhea")?, &change)?;
        if let Some(angle) = self.variation.axes.iter().position(|axis| axis.tag == "slnt") {
            // The slant axis is in degrees, with the sign of 'italicAngle'.
            if self.values[angle] != self.variation.axes[angle].usual {
                styles.slant = self.values[angle].to_radians();
            }
        }
        (self.measures, self.extras) = (measures, styles);
        self.programs = match &self.cff {
            Some(_) => None,
            None => Some(self.run_programs()),
        };
        Ok(())
    }
}
