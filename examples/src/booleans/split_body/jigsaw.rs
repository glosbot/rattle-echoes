// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A jigsaw puzzle: a board divided by many short upright surfaces that only together go all the way through it.

use crate::draw::{block, border, level, line};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Frame, Matrix, Result, Vec3,
    curve::{Curve, Segment},
    join, measure, moved,
    solid::{Extrude, extrude},
    split::partition::split_solid,
};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "jigsaw",
    name: "Jigsaw puzzle",
    about: "A board is cut into puzzle pieces. Every side between two pieces is a surface of its own that ends where \
            the next one begins. No single one of them divides the board; together they do it in one step.",
    look_at: "A few pieces are lifted straight out, the only way a jigsaw comes apart: you see each knob above the hole \
              that fits it. Switch on the cutting surfaces to see how each ends at a corner.",
    variants: &["by several surfaces that divide it only together"],
    settings: &[
        Setting::count("columns", "Pieces along the board", 4, 2, 5),
        Setting::count("rows", "Pieces across the board", 3, 2, 4),
        Setting::length("knob", "Height of the knobs", 10.0, 7.0, 12.0),
        Setting::length("lift", "Height of the lifted pieces", 16.0, 0.0, 30.0),
    ],
    build,
};

/// Side of one piece and thickness of the board.
const PIECE: f64 = 36.0;
const THICK: f64 = 8.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (columns, rows) = (values.count("columns")?, values.count("rows")?);
    let (knob, lift) = (values.number("knob")?, values.number("lift")?);
    let (wide, deep) = (f64::from(columns) * PIECE, f64::from(rows) * PIECE);
    let corner = Vec3::new(-wide / 2.0, -deep / 2.0, 0.0);

    stage.step("Board", format!("A board of {wide} x {deep} x {THICK} mm."));
    let board = block(&mut stage.shapes, corner, -corner + Vec3::Z * THICK)?;
    stage.before("Board", board.clone())?;

    stage.step("Sides of the pieces", "A line with a round knob for every side, pushed up as a surface.");
    let mut sides = Vec::new();
    // Lines that run along x between two rows, then those along y between two columns. The knobs go to either side.
    for row in 1..rows {
        for column in 0..columns {
            let from = corner + Vec3::new(f64::from(column) * PIECE, f64::from(row) * PIECE, 0.0);
            let out = if (row + column) % 2 == 0 { knob } else { -knob };
            sides.push(side(stage, from, Vec3::X, Vec3::Y * out)?);
        }
    }
    for column in 1..columns {
        for row in 0..rows {
            let from = corner + Vec3::new(f64::from(column) * PIECE, f64::from(row) * PIECE, 0.0);
            let out = if (row + column) % 2 == 0 { knob } else { -knob };
            sides.push(side(stage, from, Vec3::Y, Vec3::X * out)?);
        }
    }
    stage.note("Cutting surfaces", sides.len() as f64, "");
    stage.tool("Cutting surfaces", crate::draw::together(&sides)?)?;

    stage.step("Cut", "All surfaces divide the board at once; then some pieces are lifted straight up.");
    let pieces = split_solid(&stage.shapes, &board, &sides.iter().collect::<Vec<_>>())?;
    stage.proof("Number of pieces", pieces.len() as f64, "", f64::from(columns * rows));
    let mut volume = 0.0;
    let mut shown = Vec::new();
    for piece in pieces {
        let size = measure(&stage.shapes, &piece)?;
        volume += size.volume;
        // Which place in the grid the piece has: its centre lies within its own square.
        let column = ((size.centre.x - corner.x) / PIECE).floor() as u32;
        let row = ((size.centre.y - corner.y) / PIECE).floor() as u32;
        let looks = [Look::Blue, Look::Yellow, Look::Red, Look::Green];
        let turn = (column + 2 * row) as usize % looks.len();
        // One colour is lifted. Straight up, because the head of a knob does not pass through its neck sideways.
        let up = Vec3::Z * if turn == 1 { lift } else { 0.0 };
        let piece = moved(&mut stage.shapes, &piece, &Matrix { origin: up, ..Matrix::IDENTITY })?;
        shown.push(piece.clone());
        stage.show(format!("Piece {} {}", column + 1, row + 1), looks[turn], piece)?;
    }
    // Were two pieces to run into each other, the joined body would be smaller than all of them.
    let joined = join(&stage.shapes, &shown.iter().collect::<Vec<_>>())?;
    stage.proof("Volume of the shown pieces joined", measure(&stage.shapes, &joined)?.volume, "mm³", volume);
    stage.proof("Volume of all pieces", volume, "mm³", wide * deep * THICK);
    Ok(())
}

/// The surface between two pieces, from a corner of the grid one piece far along `way`, with a knob towards `out`: two
/// straight ends, a neck that gets wider, and a round head.
fn side(stage: &mut Stage, from: Vec3, way: Vec3, out: Vec3) -> Result<Body> {
    let height = out.length();
    let out = out * (1.0 / height);
    let radius = 0.52 * height;
    let centre = from + way * (PIECE / 2.0) + out * (height - radius);
    // The head begins 30 degrees below the middle of its circle on both sides.
    let low = out * (radius / 2.0);
    let across = way * (radius * 0.75f64.sqrt());
    let head = [centre - across - low, centre + across - low];
    let foot = [from + way * (PIECE / 2.0 - 0.5 * radius), from + way * (PIECE / 2.0 + 0.5 * radius)];
    // Around the head from the first side to the second, over its far end.
    let first = head[0] - centre;
    let angle = first.y.atan2(first.x);
    let sweep = if way.cross(out).z > 0.0 { -4.0 * PI / 3.0 } else { 4.0 * PI / 3.0 };
    let curve = Curve::Circle { frame: Frame { origin: centre, ..Frame::WORLD }, radius };
    let pieces = border([
        line(from, foot[0])?,
        line(foot[0], head[0])?,
        Segment { curve, start: angle, end: angle + sweep },
        line(head[1], foot[1])?,
        line(foot[1], from + way * PIECE)?,
    ]);
    let borders = [pieces];
    let place = level(-1.0);
    let step = Extrude { place, borders: &borders, start: 0.0, end: THICK + 2.0, taper: [0.0; 2], solid: false };
    extrude(&mut stage.shapes, &step)
}
