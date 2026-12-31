// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Everything on a drawing around its views: the paper and its frame, the title block, the placing of views, tables,
//! parts lists, balloons, notes and symbols. All places are millimetres on the paper from its lower left corner.

mod arrange;
mod balloon;
mod builder;
mod fit;
mod frame;
mod free;
mod likeness;
mod lists;
mod notes;
mod paper;
mod parts;
mod rect;
mod scale;
mod sign;
mod table;
mod title;
mod view;

pub use arrange::{Arranged, Arrangement, Side};
pub use balloon::{Balloon, Balloons, Laid, Mark, balloon_ink, balloon_places, crosses};
pub use builder::Sheet;
pub use fit::{fitting, width, wrap};
pub use frame::{FIELD, FILING, MARGIN, drawing_space, frame, grid, row_letter, zone};
pub use free::{free_place, free_place_near};
pub use likeness::{Likeness, likeness};
pub use lists::{Bend, Hole, HoleTable, Revision, bend_table, hole_table, revision_table};
pub use notes::{notes, scale_bar};
pub use paper::Paper;
pub use parts::{Item, PartsList, PartsPlaced, Piece};
pub use rect::Rect;
pub use scale::{STANDARD, scale_text};
pub use sign::{Angle, north_arrow, projection_sign, projection_sign_width};
pub use table::{Align, Column, Reading, Table};
pub use title::{HEIGHT as TITLE_HEIGHT, TitleBlock, WIDTH as TITLE_WIDTH, title_block};
pub use view::{PartView, Placed};

/// Refuses a place on the paper that is no number or lies beyond any sheet.
pub(crate) fn on_paper(at: num::Vec2) -> num::Result<()> {
    if at.x.abs() <= 1e9 && at.y.abs() <= 1e9 {
        Ok(())
    } else {
        Err(num::Error::argument(format!("a place on the paper is a number below 1e9 mm, not {}, {}", at.x, at.y)))
    }
}

/// A number as words: up to three decimals, without zeros at the end.
pub fn number(value: f64) -> String {
    let text = format!("{value:.3}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" { "0".to_string() } else { text.to_string() }
}
