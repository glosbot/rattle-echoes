// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The frame of a sheet after ISO 5457: borders, centring marks, trimming marks and the reference grid.

use super::paper::Paper;
use super::rect::Rect;
use crate::ink::{Anchor, Ink, Pen};
use num::{Error, Result, Vec2};

/// The margin on the filing side, the left one, in millimetres.
pub const FILING: f64 = 20.0;
/// The other margins, in millimetres.
pub const MARGIN: f64 = 10.0;
/// The length of a field of the reference grid, in millimetres.
pub const FIELD: f64 = 50.0;
/// The width of the strip of the reference grid beyond the frame, in millimetres.
const STRIP: f64 = 5.0;
/// How far the centring marks reach into the drawing space, in millimetres.
const INSIDE: f64 = 5.0;
/// The height of the letters and numbers of the grid, in millimetres (ISO 5457).
const LETTER: f64 = 3.5;
/// The letters of the rows: all but I and O.
const LETTERS: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ";

/// The drawing space inside of the frame. An argument for a size that is none, refused when the paper has none.
pub fn drawing_space(paper: Paper) -> Result<Rect> {
    let size = paper.size()?;
    let space = Rect::new(FILING, MARGIN, size.x - MARGIN, size.y - MARGIN);
    if space.width() < 10.0 || space.height() < 10.0 {
        return Err(Error::refused("the paper leaves no drawing space inside of its margins"));
    }
    Ok(space)
}

/// Where the fields of the reference grid begin and end along one side: fields of 50 mm counted from the middle of the
/// sheet, the two end ones taking what is left, as ISO 5457 does.
fn breaks(size: f64, low: f64, high: f64) -> Vec<f64> {
    let middle = size / 2.0;
    let half = (middle / FIELD).round().max(1.0) as i64;
    let mut found = vec![low];
    for k in -(half - 1)..half {
        let at = middle + k as f64 * FIELD;
        if at > low + 1e-9 && at < high - 1e-9 {
            found.push(at);
        }
    }
    found.push(high);
    found
}

/// The borders of the columns from left to right and of the rows from bottom to top.
pub fn grid(paper: Paper) -> Result<(Vec<f64>, Vec<f64>)> {
    let (size, space) = (paper.size()?, drawing_space(paper)?);
    Ok((breaks(size.x, space.low.x, space.high.x), breaks(size.y, space.low.y, space.high.y)))
}

/// The letter of a row, counted from the top from 0: A, B, ... without I and O; after Z comes AA, AB, ...
pub fn row_letter(row: usize) -> String {
    let n = LETTERS.len();
    let mut text = String::new();
    if row >= n {
        text.push_str(&row_letter(row / n - 1));
    }
    text.push(char::from(LETTERS[row % n]));
    text
}

/// The zone of a place on the paper, such as "B3": the row from the top, the column from the left. A place on a border
/// between two fields belongs to the right and the lower one. An argument when it is outside of the drawing space.
pub fn zone(paper: Paper, at: Vec2) -> Result<String> {
    let space = drawing_space(paper)?;
    if !space.holds(at) {
        return Err(Error::argument("this place is outside of the drawing space, so it has no zone"));
    }
    let (columns, rows) = grid(paper)?;
    let column = columns[1..columns.len() - 1].iter().filter(|x| at.x >= **x).count();
    let from_bottom = rows[1..rows.len() - 1].iter().filter(|y| at.y > **y).count();
    let row = rows.len() - 2 - from_bottom;
    Ok(format!("{}{}", row_letter(row), column + 1))
}

/// The frame, the grid, the centring marks and, when asked for, the trimming marks.
pub fn frame(paper: Paper, trimming: bool) -> Result<Ink> {
    frame_around(paper, trimming, &[])
}

/// As [`frame`]; a centring mark that would run into one of `taken` ends at the frame, so that it strikes through no
/// table and no title block.
pub fn frame_around(paper: Paper, trimming: bool, taken: &[Rect]) -> Result<Ink> {
    let (size, space) = (paper.size()?, drawing_space(paper)?);
    let mut ink = Ink::default();
    space.draw(&mut ink, Pen::Frame);
    let outer = Rect { low: space.low - Vec2::new(STRIP, STRIP), high: space.high + Vec2::new(STRIP, STRIP) };
    outer.draw(&mut ink, Pen::Thin);
    let (columns, rows) = grid(paper)?;
    let a4 = paper.is_a4();
    for (i, two) in columns.windows(2).enumerate() {
        let middle = (two[0] + two[1]) / 2.0;
        let number = (i + 1).to_string();
        for (y, wanted) in [(space.high.y, true), (space.low.y, !a4)] {
            if wanted {
                let y = if y > size.y / 2.0 { y + STRIP / 2.0 } else { y - STRIP / 2.0 };
                ink.write(Vec2::new(middle, y - LETTER / 2.0), LETTER, Anchor::Middle, number.clone());
            }
        }
        if i > 0 {
            ink.line(Vec2::new(two[0], space.high.y), Vec2::new(two[0], outer.high.y), Pen::Thin);
            if !a4 {
                ink.line(Vec2::new(two[0], outer.low.y), Vec2::new(two[0], space.low.y), Pen::Thin);
            }
        }
    }
    let count = rows.len() - 1;
    for (i, two) in rows.windows(2).enumerate() {
        let middle = (two[0] + two[1]) / 2.0;
        let letter = row_letter(count - 1 - i);
        for (x, wanted) in [(space.high.x + STRIP / 2.0, true), (space.low.x - STRIP / 2.0, !a4)] {
            if wanted {
                ink.write(Vec2::new(x, middle - LETTER / 2.0), LETTER, Anchor::Middle, letter.clone());
            }
        }
        if i > 0 {
            ink.line(Vec2::new(space.high.x, two[0]), Vec2::new(outer.high.x, two[0]), Pen::Thin);
            if !a4 {
                ink.line(Vec2::new(outer.low.x, two[0]), Vec2::new(space.low.x, two[0]), Pen::Thin);
            }
        }
    }
    let middle = size / 2.0;
    for (from, edge, way) in [
        (Vec2::new(middle.x, outer.low.y), Vec2::new(middle.x, space.low.y), Vec2::new(0.0, INSIDE)),
        (Vec2::new(middle.x, outer.high.y), Vec2::new(middle.x, space.high.y), Vec2::new(0.0, -INSIDE)),
        (Vec2::new(outer.low.x, middle.y), Vec2::new(space.low.x, middle.y), Vec2::new(INSIDE, 0.0)),
        (Vec2::new(outer.high.x, middle.y), Vec2::new(space.high.x, middle.y), Vec2::new(-INSIDE, 0.0)),
    ] {
        // The box of the part inside of the frame, a little wide so that a mark along a border counts
        let inside = Rect::spanned(edge, edge + way).grown(0.1);
        let end = if taken.iter().any(|t| t.overlaps(&inside)) { edge } else { edge + way };
        ink.line(from, end, Pen::Frame);
    }
    if trimming {
        for (corner, way) in [
            (Vec2::ZERO, Vec2::new(1.0, 1.0)),
            (Vec2::new(size.x, 0.0), Vec2::new(-1.0, 1.0)),
            (size, Vec2::new(-1.0, -1.0)),
            (Vec2::new(0.0, size.y), Vec2::new(1.0, -1.0)),
        ] {
            for (w, h) in [(10.0, 5.0), (5.0, 10.0)] {
                let far = corner + Vec2::new(w * way.x, h * way.y);
                Rect::spanned(corner, far).fill(&mut ink);
            }
        }
    }
    Ok(ink)
}
