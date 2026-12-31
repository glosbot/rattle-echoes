// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Cuts and tabs in the plane of the flat pattern.

use crate::flat::{Axes, in_reach, less, more};
use crate::part::Sheet;
use area2d::Border;
use num::{Error, Result, Vec2};

impl Sheet {
    /// The sheet with something cut out of its flat pattern, square through its thickness: holes, slots, a new outline.
    /// The loops may lie anywhere, also across bends; what they enclose goes, whichever way round they run. A cut that is made
    /// in the folded sheet through a panel is the same one, because the panel lies in the flat pattern as it is:
    /// [`Sheet::panel_frame`] says where.
    ///
    /// Refused: a cut after which the sheet falls into pieces, or that leaves nothing of a panel or of a bend.
    pub fn cut(&self, loops: &[Border]) -> Result<Sheet> {
        in_reach(loops)?;
        let mut sheet = self.clone();
        let axes = Axes { at: Vec2::ZERO, along: Vec2::new(1.0, 0.0) };
        let reach = axes.span(loops);
        let is_near = |areas: &Vec<Vec<Border>>| {
            let own = axes.span(areas.iter().flatten());
            (0..2).all(|k| own[k][0] < reach[k][1] && reach[k][0] < own[k][1])
        };
        for areas in sheet.panels.iter_mut().map(|p| &mut p.areas).chain(sheet.bends.iter_mut().map(|b| &mut b.areas)) {
            if is_near(areas) {
                *areas = less(areas, loops)?;
            }
        }
        sheet.checked()
    }

    /// The sheet with a tab: more material in the plane of a panel, joined where the loops touch or overlap it.
    ///
    /// Refused: a tab that lies apart from its panel, or on another part of the flat pattern.
    pub fn tab(&self, panel: usize, loops: &[Border]) -> Result<Sheet> {
        let mut sheet = self.clone();
        let Some(own) = sheet.panels.get_mut(panel) else {
            return Err(Error::refused(format!("the sheet has no panel {panel}")));
        };
        in_reach(loops)?;
        own.areas = more(&own.areas, loops)?;
        sheet.checked()
    }
}
