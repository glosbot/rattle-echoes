// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The ink that was read, as flat strips that lie on a sheet of paper, and the drawing board that holds the sheet.

use super::read::Drawn;
use super::strips::{areas, strips};
use crate::draw::{at, raise};
use crate::{Look, Stage};
use echoes_kernel::{Frame, Matrix, Result, Vec2, Vec3, drawing};

/// How thick the paper is.
const PAPER: f64 = 0.6;

/// A plane parallel to the sheet, so far above it.
fn above(place: &Matrix, height: f64) -> Frame {
    Frame { origin: place.point(Vec3::Z * height), x: place.x, y: place.y, z: place.z }
}

/// A board that faces whoever looks from the front, the right and above: x of the sheet goes to the right, y up.
pub(super) fn board(origin: Vec3) -> Matrix {
    let toward = Vec3::new(0.7, -1.6, 1.0).unit().unwrap_or(Vec3::Z);
    let x = Vec3::new(1.6, 0.7, 0.0).unit().unwrap_or(Vec3::X);
    Matrix { origin, x, y: toward.cross(x), z: toward }
}

/// The length of all curves of a drawing, its letters drawn out: what a file of it has to hold.
pub(super) fn length(ink: &drawing::Ink) -> Result<f64> {
    let mut sum: f64 = ink.strokes.iter().map(|stroke| stroke.curve.length()).sum();
    sum += ink.fills.iter().flat_map(|fill| fill.borders.iter().flatten()).map(|curve| curve.length()).sum::<f64>();
    for words in &ink.words {
        sum += drawing::font::strokes(words)?.iter().map(|curve| curve.length()).sum::<f64>();
    }
    Ok(sum)
}

/// Writes the page as the chosen format, reads the bytes again and says what they hold.
pub(super) fn write(stage: &mut Stage, page: &drawing::Page, format: &str) -> Result<Drawn> {
    stage.step(
        format!("Write the {format} file"),
        "The sheet goes into the file: every line with its width and dashes, arcs and curves kept, words drawn as strokes.",
    );
    let (bytes, drawn) = if format == "PDF" {
        let bytes = drawing::pdf::write(std::slice::from_ref(page))?;
        let drawn = super::pdf::read(&bytes)?;
        (bytes, drawn)
    } else {
        let bytes = drawing::svg::write(page)?;
        let drawn = super::svg::read(&bytes)?;
        (bytes, drawn)
    };
    stage.note("Size of the file", bytes.len() as f64, "bytes");
    stage.proof("Pages in the file", drawn.pages as f64, "", 1.0);
    stage.proof("Width of the sheet in the file", drawn.size.x, "mm", page.size.x);
    stage.proof("Lines of words in the file", drawn.words as f64, "", page.ink.words.len() as f64);
    stage.note("Lines and curves in the file", drawn.lines.len() as f64, "");
    let meant = length(&page.ink)?;
    stage.note("Length of the ink on the sheet", meant, "mm");
    stage.note("Length of the ink in the file", drawn.length, "mm");
    // A PDF has Bezier curves for circles, each within 0.001 mm: the two lengths agree to a few parts in 100 000
    stage.proof("Ink in the file for ink on the sheet", (drawn.length / meant * 1e4).round() / 1e4, "", 1.0);
    Ok(drawn)
}

/// Lays what was read on the plane z = 0 of `place`. Lines are drawn `bold` times as wide as the pen, so that one sees
/// them from afar.
pub(super) fn ink(stage: &mut Stage, drawn: &Drawn, bold: f64, place: &Matrix) -> Result<()> {
    let plane = above(place, 0.0);
    let widest = drawn.lines.iter().map(|line| line.width).fold(0.0, f64::max);
    let parts = [
        ("Wide lines", strips(stage, drawn, &plane, bold, |width| width > 0.75 * widest)?),
        ("Narrow lines and letters", strips(stage, drawn, &plane, bold, |width| width <= 0.75 * widest)?),
        ("Arrowheads and dots", areas(stage, drawn, &plane)?),
    ];
    for (name, body) in parts {
        if let Some(body) = body {
            stage.show(name, Look::Black, body)?;
        }
    }
    Ok(())
}

/// The whole way for a drawing on paper: the file, its sheet on the board at `place` and what the file draws on it.
pub(super) fn sheet(stage: &mut Stage, page: &drawing::Page, format: &str, bold: f64, place: &Matrix) -> Result<()> {
    let drawn = write(stage, page, format)?;
    stage.step(
        "The sheet as the file has it",
        "Everything black on this paper is read back out of the bytes of the file and laid on as flat strips.",
    );
    let paper = raise(&mut stage.shapes, &above(place, -PAPER), &[rectangle(Vec2::ZERO, drawn.size)?], PAPER)?;
    stage.show("Paper", Look::White, paper)?;
    ink(stage, &drawn, bold, place)
}

fn rectangle(low: Vec2, high: Vec2) -> Result<echoes_kernel::sketch::Border> {
    crate::draw::rectangle(at(low.x, low.y), at(high.x, high.y))
}

/// A wooden board behind a sheet of this size, a rim wider than it all round.
pub(super) fn backing(stage: &mut Stage, size: Vec2, rim: f64, place: &Matrix) -> Result<()> {
    let low = Vec2::new(-rim, -rim);
    let wood = raise(&mut stage.shapes, &above(place, -PAPER - 8.0), &[rectangle(low, size - low)?], 8.0)?;
    stage.show("Drawing board", Look::Wood, wood)
}
