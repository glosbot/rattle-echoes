// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A sheet that is built up step by step.

use super::fit;
use super::frame::{drawing_space, frame_around};
use super::paper::Paper;
use super::rect::Rect;
use super::scale::scale_text;
use super::title::{HEIGHT, TitleBlock, WIDTH, title_block};
use super::view::{PartView, Placed};
use crate::ink::{Ink, Page};
use num::{Error, Result, Vec2};

/// A sheet with its frame and what has been put on it. Each step either puts its whole part on the sheet or fails and
/// changes nothing.
#[derive(Clone, Debug)]
pub struct Sheet {
    pub(crate) paper: Paper,
    pub(crate) space: Rect,
    title: Option<TitleBlock>,
    /// Whether the trimming marks are drawn.
    pub trimming: bool,
    /// The width of the wide lines of the page, see [`Page::group`].
    pub group: f64,
    /// The name of the drawing, for the file.
    pub name: String,
    pub(crate) taken: Vec<Rect>,
    pub(crate) ink: Ink,
    pub(crate) scale: Option<f64>,
}

impl Sheet {
    /// A sheet of a size, with its frame and nothing on it.
    pub fn new(paper: Paper) -> Result<Sheet> {
        Ok(Sheet {
            paper,
            space: drawing_space(paper)?,
            title: None,
            trimming: true,
            group: 0.5,
            name: "drawing".to_string(),
            taken: Vec::new(),
            ink: Ink::default(),
            scale: None,
        })
    }

    /// The size of the sheet.
    pub fn paper(&self) -> Paper {
        self.paper
    }

    /// The drawing space inside of the frame.
    pub fn space(&self) -> Rect {
        self.space
    }

    /// Where the title block is: the lower right corner of the drawing space, whether it is there or not yet.
    pub fn title_box(&self) -> Rect {
        let corner = Vec2::new(self.space.high.x - WIDTH, self.space.low.y);
        Rect { low: corner, high: corner + Vec2::new(WIDTH, HEIGHT) }
    }

    /// What has a place on the sheet already, title block included.
    pub fn taken(&self) -> &[Rect] {
        &self.taken
    }

    /// Puts the title block in the lower right corner. Refused when the sheet is too small for it or something lies
    /// there already. It is written when the page is made, with the scale of the views when it names none.
    pub fn title_block(&mut self, block: TitleBlock) -> Result<()> {
        let at = self.title_box();
        if !self.space.contains(&at) {
            return Err(Error::refused("the title block of 180 × 57 mm does not fit into the drawing space"));
        }
        if self.title.is_some() || self.taken.iter().any(|t| t.overlaps(&at)) {
            return Err(Error::refused("the place of the title block is taken"));
        }
        // What does not fit is told now, not when the page is made
        title_block(&self.filled(&block, Some(1.0))?, at.low)?;
        self.title = Some(block);
        self.taken.push(at);
        Ok(())
    }

    /// Takes a place for something of the caller's own: refused when it leaves the drawing space or meets what is there.
    pub fn reserve(&mut self, place: Rect) -> Result<()> {
        if !self.space.contains(&place) {
            return Err(Error::refused("this place is not inside of the drawing space"));
        }
        if self.taken.iter().any(|t| t.overlaps(&place)) {
            return Err(Error::refused("this place is taken"));
        }
        self.taken.push(place);
        Ok(())
    }

    /// Draws ink over what is there, without asking whether it fits: dimensions, symbols.
    pub fn add(&mut self, ink: Ink) {
        self.ink.add(ink);
    }

    /// Puts one view at a scale with its middle at `centre`, its title under it. Refused when it leaves the drawing
    /// space or meets what has a place already.
    pub fn place(&mut self, view: &PartView, scale: f64, centre: Vec2) -> Result<Placed> {
        let origin = centre - view.bounds.centre() * scale;
        let placed = view.placed(scale, origin)?;
        let area = view.area(scale)?.moved(origin);
        self.reserve(area).map_err(|_| {
            Error::refused(format!("the view \"{}\" does not fit at this place at this scale", view.title))
        })?;
        self.ink.add(view.ink_on_paper(&placed)?);
        self.scale.get_or_insert(scale);
        Ok(placed)
    }

    /// The finished page.
    pub fn page(&self) -> Result<Page> {
        let size = self.paper.size()?;
        let mut ink = frame_around(self.paper, self.trimming, &self.taken)?;
        ink.add(self.ink.clone());
        if let Some(block) = &self.title {
            ink.add(title_block(&self.filled(block, self.scale)?, self.title_box().low)?);
        }
        Ok(Page { size, ink, group: self.group, title: self.name.clone() })
    }

    /// The title block with the scale and the paper size filled in where the caller left them empty.
    fn filled(&self, block: &TitleBlock, scale: Option<f64>) -> Result<TitleBlock> {
        let mut filled = block.clone();
        if let (true, Some(scale)) = (filled.scale.is_empty(), scale) {
            filled.scale = scale_text(scale)?;
        }
        if filled.paper.is_empty() {
            filled.paper = self.paper.name();
            // A name that is too long for its field is told as such
            fit::fitting("Paper size", &filled.paper, 3.5, fit::SMALLEST, 31.0)?;
        }
        Ok(filled)
    }
}
