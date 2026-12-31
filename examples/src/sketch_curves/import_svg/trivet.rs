// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A cast trivet: one leaf of the file stands at many places, turned by the file itself.

use super::svg_help::raised;
use crate::draw::{at, circle, level, raise};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Matrix, Result, Vec3, file::svg, join, measure};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "trivet",
    name: "Cast trivet with leaves",
    about: "A stand for hot pots, cast from an ornament. The SVG file draws one leaf and one berry and uses them again and \
            again, each time turned a little further. A leaf with its opening is one path under the even-odd rule.",
    look_at: "Change the number of leaves: only the copies in the file get more. The lines on the light card beside \
              the trivet are the curves that it draws itself.",
    variants: &["SVG paths as sketch curves"],
    settings: &[
        Setting::count("leaves", "Leaves", 8, 5, 10),
        Setting::length("width", "Width of the drawing", 200.0, 160.0, 240.0),
        Setting::length("height", "Height of the casting", 9.0, 6.0, 14.0),
    ],
    build,
};

/// The drawing: a page of 200 units with its origin in the middle, whatever size it has in millimetres.
fn drawing(leaves: u32, width: f64) -> String {
    let mut copies = String::new();
    for leaf in 0..leaves {
        let turn = 360.0 * f64::from(leaf) / f64::from(leaves);
        let between = turn + 180.0 / f64::from(leaves);
        copies += &format!("<use href=\"#leaf\" transform=\"rotate({turn})\"/>\n");
        copies += &format!("<use href=\"#berry\" transform=\"rotate({between})\"/>\n");
    }
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{width}mm" height="{width}mm" viewBox="-100 -100 200 200">
<defs>
  <path id="leaf" fill-rule="evenodd" d="M0-12C13-34 20-54 0-86C-20-54-13-34 0-12zM0-34C6-46 8-56 0-69C-8-56-6-46 0-34z"/>
  <circle id="berry" cy="-78" r="8"/>
</defs>
<path fill-rule="evenodd" d="M-95 0a95 95 0 1 0 190 0a95 95 0 1 0-190 0zM-83 0a83 83 0 1 0 166 0a83 83 0 1 0-166 0z"/>
<path fill-rule="evenodd" d="M-22 0a22 22 0 1 0 44 0a22 22 0 1 0-44 0zM-9 0a9 9 0 1 0 18 0a9 9 0 1 0-18 0z"/>
{copies}</svg>"##
    )
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (leaves, width, height) = (values.count("leaves")?, values.number("width")?, values.number("height")?);
    let unit = width / 200.0;

    stage.step(
        "Read the file",
        format!("A page {width} mm wide. Two rings, and {leaves} times the same leaf and berry, turned by the file."),
    );
    let text = drawing(leaves, width);
    let art = svg::read(text.as_bytes(), &svg::Way { centre: true, ..svg::Way::default() })?;
    stage.proof("Shapes that are drawn", art.shapes.len() as f64, "", f64::from(2 + 2 * leaves));
    let ring: f64 = art.shapes[0].areas()?.iter().map(|area| area.size).sum();
    stage.proof("Area of the rim", ring, "mm²", PI * (95.0 * 95.0 - 83.0 * 83.0) * unit * unit);

    stage.step(
        "Curves",
        "What the file draws once, on a card beside the trivet: two rings, a leaf and a berry. All others are copies.",
    );
    let shift = Vec3::X * -(width + 12.0);
    let half = width / 2.0;
    let card = crate::draw::block(
        &mut stage.shapes,
        Vec3::new(shift.x - half, -half, -4.0),
        Vec3::new(shift.x + half, half, -3.0),
    )?;
    stage.show("Card", Look::White, card)?;
    let beside = Matrix { origin: shift - Vec3::Z * 3.0, ..Matrix::IDENTITY };
    let mut lines = Vec::new();
    for shape in art.shapes.iter().take(4) {
        for path in &shape.paths {
            let bars = crate::draw::wires(&mut stage.shapes, &path.pieces, 0.8)?;
            lines.push(echoes_kernel::moved(&mut stage.shapes, &bars, &beside)?);
        }
    }
    stage.mark("Curves of the file", crate::draw::together(&lines)?)?;

    stage.step("Cast it", format!("Everything that the file paints, {height} mm high and grown into one piece."));
    let (plate, _) = raised(&mut stage.shapes, &art, [0.0, height], &Matrix::IDENTITY)?;

    stage.step("Feet", "Four feet under the rim keep the heat off the table.");
    let mut parts = vec![plate];
    for foot in 0..4 {
        let turn = TAU * (f64::from(foot) + 0.5) / 4.0;
        let place = at(turn.cos(), turn.sin()) * (89.0 * unit);
        parts.push(raise(&mut stage.shapes, &level(-8.0), &[circle(place, 4.5 * unit)], 8.0 + height / 2.0)?);
    }
    let trivet = join(&stage.shapes, &parts.iter().collect::<Vec<_>>())?;
    stage.note("Volume of the casting", measure(&stage.shapes, &trivet)?.volume, "mm³");
    stage.show("Trivet", Look::Black, trivet)
}
