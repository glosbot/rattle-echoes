// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The title block after ISO 7200, 180 mm wide.

use super::fit;
use super::rect::Rect;
use super::sign::{Angle, projection_sign, projection_sign_width};
use crate::font::DESCENT;
use crate::ink::{Anchor, Ink, Pen};
use num::{Error, Result, Vec2};

/// The width of the title block (ISO 7200), in millimetres.
pub const WIDTH: f64 = 180.0;
/// Its height, in millimetres.
pub const HEIGHT: f64 = 57.0;
/// The height of the names of the fields, in millimetres.
const NAME: f64 = 1.8;

/// What the title block says. An empty text leaves its field blank. Words that don't fit their field are made smaller,
/// down to 2.5 mm (the smallest of ISO 3098 for drawings), and then refused.
#[derive(Clone, Debug, PartialEq)]
pub struct TitleBlock {
    /// The legal owner of the drawing. It may have several lines.
    pub owner: String,
    /// The title.
    pub title: String,
    /// The supplementary title.
    pub supplementary: String,
    /// The identification number.
    pub number: String,
    /// The index of the revision.
    pub revision: String,
    /// The date of issue, as text: the drawing never reads a clock.
    pub date: String,
    /// The number of this sheet, from 1.
    pub sheet: u32,
    /// How many sheets there are.
    pub sheets: u32,
    /// The code of the language, such as "en".
    pub language: String,
    /// Who made it.
    pub creator: String,
    /// Who approved it.
    pub approver: String,
    /// The type of the document, such as "Part drawing".
    pub kind: String,
    /// The status of the document, such as "Released".
    pub status: String,
    /// The scale, such as "1:2". Empty: the sheet puts in that of its views.
    pub scale: String,
    /// The general tolerances, such as "ISO 2768-mK".
    pub tolerances: String,
    /// The material.
    pub material: String,
    /// The mass, with its unit.
    pub mass: String,
    /// The projection method; its sign is drawn.
    pub angle: Angle,
    /// The name of the paper size. Empty: the sheet puts in its own.
    pub paper: String,
}

impl Default for TitleBlock {
    fn default() -> TitleBlock {
        TitleBlock {
            owner: String::new(),
            title: String::new(),
            supplementary: String::new(),
            number: String::new(),
            revision: String::new(),
            date: String::new(),
            sheet: 1,
            sheets: 1,
            language: "en".to_string(),
            creator: String::new(),
            approver: String::new(),
            kind: String::new(),
            status: String::new(),
            scale: String::new(),
            tolerances: String::new(),
            material: String::new(),
            mass: String::new(),
            angle: Angle::First,
            paper: String::new(),
        }
    }
}

/// A field: its name, its value, its box from the lower left corner of the block and the height of its letters.
struct Field<'a> {
    name: &'a str,
    value: &'a str,
    at: Rect,
    height: f64,
}

/// The title block with its lower left corner at `at`.
pub fn title_block(block: &TitleBlock, at: Vec2) -> Result<Ink> {
    if block.sheet == 0 || block.sheet > block.sheets {
        return Err(Error::argument("the sheet number is from 1 to the number of sheets"));
    }
    let sheet = format!("{}/{}", block.sheet, block.sheets);
    let field = |name, value, left: f64, bottom: f64, right: f64, top: f64, height| Field {
        name,
        value,
        at: Rect::new(left, bottom, right, top),
        height,
    };
    let fields = [
        field("Legal owner", &block.owner, 0.0, 0.0, 55.0, 19.0, 3.5),
        field("Identification number", &block.number, 55.0, 0.0, 130.0, 10.0, 5.0),
        field("Rev.", &block.revision, 130.0, 0.0, 147.0, 10.0, 5.0),
        field("Sheet", &sheet, 147.0, 0.0, 180.0, 10.0, 5.0),
        field("Document type", &block.kind, 55.0, 10.0, 110.0, 19.0, 3.5),
        field("Document status", &block.status, 110.0, 10.0, 147.0, 19.0, 3.5),
        field("Date of issue", &block.date, 147.0, 10.0, 180.0, 19.0, 3.5),
        field("Supplementary title", &block.supplementary, 0.0, 19.0, 180.0, 27.0, 3.5),
        field("Title", &block.title, 0.0, 27.0, 180.0, 39.0, 5.0),
        field("Creator", &block.creator, 0.0, 39.0, 48.0, 47.0, 3.5),
        field("Approved by", &block.approver, 48.0, 39.0, 96.0, 47.0, 3.5),
        field("Language", &block.language, 96.0, 39.0, 115.0, 47.0, 3.5),
        field("Scale", &block.scale, 115.0, 39.0, 147.0, 47.0, 3.5),
        field("Paper size", &block.paper, 147.0, 39.0, 180.0, 47.0, 3.5),
        field("Material", &block.material, 0.0, 47.0, 55.0, 57.0, 3.5),
        field("General tolerances", &block.tolerances, 55.0, 47.0, 100.0, 57.0, 3.5),
        field("Mass", &block.mass, 100.0, 47.0, 135.0, 57.0, 3.5),
        field("Projection", "", 135.0, 47.0, 180.0, 57.0, 3.5),
    ];
    let mut ink = Ink::default();
    for Field { name, value, at: cell, height } in &fields {
        let cell = cell.moved(at);
        cell.draw(&mut ink, Pen::Thin);
        let name_at = Vec2::new(cell.low.x + 1.0, cell.high.y - 0.6 - NAME);
        fit::write(&mut ink, name, name_at, Anchor::Left, name, NAME, cell.width() - 2.0)?;
        let room = cell.width() - 2.0;
        let space = cell.height() - NAME - 1.6;
        if value.contains('\n') {
            lines(&mut ink, name, value, cell, *height, space)?;
        } else if !value.is_empty() {
            let used = fit::fitting(name, value, *height, fit::SMALLEST, room)?;
            // Small letters reach below their line: keep them off the border
            let y = cell.low.y + ((space - used) / 2.0).max(DESCENT * used + 0.2);
            ink.write(Vec2::new(cell.low.x + 1.0, y), used, Anchor::Left, value.to_string());
        }
    }
    Rect { low: at, high: at + Vec2::new(WIDTH, HEIGHT) }.draw(&mut ink, Pen::Frame);
    let size = 6.0;
    let sign = Vec2::new(at.x + 178.0 - projection_sign_width(size) - 0.6, at.y + 47.9);
    ink.add(projection_sign(sign, size, block.angle)?);
    Ok(ink)
}

/// Several lines, one below the other, in the space under the name of a field.
fn lines(ink: &mut Ink, name: &str, value: &str, cell: Rect, height: f64, space: f64) -> Result<()> {
    let lines: Vec<&str> = value.split('\n').collect();
    let count = lines.len() as f64;
    // Lines stand 1.4 of their height apart
    let mut used = height.min((space - 0.2) / (1.4 * count - 0.4 + DESCENT));
    for line in &lines {
        used = fit::fitting(name, line, used, fit::SMALLEST, cell.width() - 2.0)?;
    }
    if used < fit::SMALLEST - 1e-9 {
        return Err(Error::refused(format!("{name}: {} lines don't fit into its field", lines.len())));
    }
    let top = cell.low.y + 0.2 + DESCENT * used + used + (count - 1.0) * 1.4 * used;
    for (i, line) in lines.iter().enumerate() {
        let y = top - used - i as f64 * 1.4 * used;
        ink.write(Vec2::new(cell.low.x + 1.0, y), used, Anchor::Left, (*line).to_string());
    }
    Ok(())
}
