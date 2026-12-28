// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A small garden table laid with tiles: each square is bevelled at its four corners, and dark stones fill the gaps.

use super::{Corner, VARIANT, bevel, on_face, only_area};
use crate::draw::{at, level, polygon, raise, rectangle, rod, rounded_rectangle};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Frame, Result, Vec3, cut, measure,
    sketch::{Drawing, edit::Bevel, shapes::outline},
};

pub(super) const EXAMPLE: Example = Example {
    key: "tiled_table",
    name: "Garden table with eight-sided tiles",
    about: "A small table for the garden whose top is laid with tiles. Each tile was drawn as a square and its four \
            corners cut with the same distance, which makes eight sides. In the gaps between four tiles sits a small \
            dark stone that stands on its corner.",
    look_at: "The orange corners on one tile are what the sketch had before, the yellow lines what replaced them. \
              Change the distance: small stones turn into large ones.",
    variants: &[VARIANT],
    settings: &[
        Setting::length("cut", "Distance cut off each corner", 9.0, 3.0, 13.0),
        Setting::length("tile", "Side of a tile before cutting", 38.0, 30.0, 42.0),
        Setting::count("across", "Tiles from left to right", 4, 2, 5),
        Setting::count("deep", "Tiles from front to back", 3, 2, 4),
    ],
    build,
};

/// The gap between two tiles, the thickness of a tile and of the top below, and the width of the rim.
const GAP: f64 = 2.0;
const TILE: f64 = 5.0;
const TOP: f64 = 9.0;
const RIM: f64 = 9.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (cut_by, side) = (values.number("cut")?, values.number("tile")?);
    let (across, deep) = (values.count("across")?, values.count("deep")?);
    let step = side + GAP;
    let size = at(f64::from(across) * step + GAP, f64::from(deep) * step + GAP);

    stage.step("One tile", format!("A square of {side} mm, drawn with four lines."));
    let places = [at(0.0, 0.0), at(side, 0.0), at(side, side), at(0.0, side)];
    let mut raw = Drawing::default();
    let sides = outline(&mut raw, &places, true)?;
    let square = raise(&mut stage.shapes, &level(TOP), &[polygon(&places)?], TILE)?;
    stage.before("Tile with sharp corners", square)?;

    stage.step("Cut the corners", format!("All four corners are cut {cut_by} mm from the corner along both sides."));
    let corners: Vec<Corner> = (0..4)
        .map(|k| {
            let size = Bevel::Distances(cut_by, cut_by);
            Corner { first: sides[(k + 3) % 4], second: sides[k], at: places[k], size }
        })
        .collect();
    let cut_tile = bevel(&raw, &corners)?;
    let area = only_area(&cut_tile.drawing)?;

    stage.step("Table top", "A wooden board with a raised rim holds the tiles.");
    let edge = at(RIM, RIM);
    let board = raise(&mut stage.shapes, &level(0.0), &[rounded_rectangle(-edge, size + edge, 8.0)?], TOP + TILE)?;
    let pocket = raise(&mut stage.shapes, &level(TOP), &[rectangle(at(0.0, 0.0), size)?], TILE + 2.0)?;
    let board = cut(&stage.shapes, &board, &[&pocket])?;
    stage.show("Table top", Look::Wood, board)?;

    stage.step("Lay the tiles", format!("{across} by {deep} of the eight-sided tiles with {GAP} mm between them."));
    let origin = |i: u32, j: u32| Vec3::new(GAP + f64::from(i) * step, GAP + f64::from(j) * step, TOP + 0.05);
    let mut tiles = Vec::new();
    for i in 0..across {
        for j in 0..deep {
            let place = echoes_kernel::Frame { origin: origin(i, j), ..Frame::WORLD };
            tiles.push(raise(&mut stage.shapes, &place, &area.borders, TILE - 0.05)?);
        }
    }
    let one = measure(&stage.shapes, &tiles[0])?;
    stage.proof("Area of a tile", one.volume / (TILE - 0.05), "mm²", side * side - 2.0 * cut_by * cut_by);
    stage.show("Tiles", Look::White, crate::draw::together(&tiles)?)?;

    stage.step("Stones", "A small dark square stands on its corner in every gap where four tiles meet.");
    // The bevel of a tile is a line in which the sum of the distances from the point of the gap is the cut and the gap.
    let half = cut_by + GAP - GAP * std::f64::consts::SQRT_2;
    let mut stones = Vec::new();
    for i in 1..across {
        for j in 1..deep {
            let middle = at(f64::from(i) * step + GAP / 2.0, f64::from(j) * step + GAP / 2.0);
            let points = [at(half, 0.0), at(0.0, half), at(-half, 0.0), at(0.0, -half)].map(|p| middle + p);
            stones.push(raise(&mut stage.shapes, &level(TOP + 0.05), &[polygon(&points)?], TILE - 0.05)?);
        }
    }
    stage.show("Stones", Look::Blue, crate::draw::together(&stones)?)?;

    stage.step("Legs", "Four round steel legs.");
    for (k, (x, y)) in
        [(8.0, 8.0), (size.x - 8.0, 8.0), (size.x - 8.0, size.y - 8.0), (8.0, size.y - 8.0)].into_iter().enumerate()
    {
        let leg = rod(&mut stage.shapes, Vec3::new(x, y, -90.0), Vec3::new(x, y, -0.05), 6.0)?;
        stage.show(format!("Leg {}", k + 1), Look::Steel, leg)?;
    }

    // The front right tile shows what was cut off.
    let shown = echoes_kernel::Frame { origin: origin(across - 1, 0) + Vec3::Z * (TILE - 0.05), ..Frame::WORLD };
    let off = on_face(&mut stage.shapes, &shown, &cut_tile.cut_off, 1.2)?;
    stage.mark("Corners cut off", off)?;
    let new = on_face(&mut stage.shapes, &shown, &cut_tile.lines, 2.0)?;
    stage.show("New lines", Look::Yellow, new)
}
