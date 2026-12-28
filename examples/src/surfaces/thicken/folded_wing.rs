// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A solar wing that folds like a map: one open sheet of flat faces with sharp folds, thickened to a blanket.

use super::satellite;
use crate::draw::{line, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Frame, Matrix, Result, Shapes, Vec3,
    curve::Segment,
    file::faces::Piece,
    measure, moved,
    surface::{Surface, stitch_pieces, thicken},
};

pub(super) const EXAMPLE: Example = Example {
    key: "folded_wing",
    name: "Solar wing that folds like a map",
    about: "A small satellite carries a solar blanket in the Miura fold, which packs flat and opens in one pull. It is \
            drawn as a thin sheet of parallelograms that meet four at a time. One step gives the whole sheet its \
            thickness, and the folds stay sharp on both sides.",
    look_at: "In front, a corner of the fold is shown enlarged: the bare thin sheet floats above the same sheet with \
              its wall. The orange line is the border of the thin sheet, so one sees to which side the wall grew.",
    variants: &["one side, both sides", "closed or open sheets of several free faces with sharp folds"],
    settings: &[
        Setting::angle("fold", "How far it is folded", 40.0, 10.0, 65.0),
        Setting::length("wall", "Thickness of the blanket", 3.0, 1.0, 4.0),
        Setting::choice("side", "Where the wall grows", &["to the front", "to the back", "half to each side"]),
        Setting::count("rows", "Rows of folds", 4, 3, 6),
    ],
    build,
};

/// The sides of a parallelogram of the fold and the angle between them. An even number of panels lies along the wing.
const ALONG: f64 = 26.0;
const CREASE: f64 = 44.0;
const SKEW: f64 = 76.0;
const PANELS: u32 = 6;
/// How much larger the sample of a corner is than the wing itself.
const MAGNIFIED: f64 = 2.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (fold, wall, rows) = (values.angle("fold")?, values.number("wall")?, values.count("rows")?);
    let side = values.choice("side")?;

    stage.step("Thin sheet", format!("{PANELS} by {rows} flat parallelograms, sewn to one surface with sharp folds."));
    let wing = folded(&mut stage.shapes, fold, PANELS, rows)?;
    stage.before("Thin sheet", wing.sheet.clone())?;

    stage.step("Thicken", format!("The sheet gets a wall of {wall} mm, {side}."));
    let (blanket, middle) = thickened(&mut stage.shapes, &wing.sheet, wall, side)?;
    // Inside the sheet every offset panel is as large as before. Only the two long rims along level creases grow or
    // shrink, by the offset times the slope of the panels.
    let rims: f64 = wing.edge[..2 * rows as usize].iter().map(|side| side.end - side.start).sum();
    let steep = (1.0 - wing.slope * wing.slope).sqrt() / wing.slope;
    let expected = wall * (wing.area + middle * steep * rims);
    stage.note("Area of the thin sheet", wing.area, "mm²");
    stage.proof("Volume of the blanket, and by hand", measure(&stage.shapes, &blanket)?.volume, "mm³", expected);
    stage.show("Solar blanket", Look::Blue, blanket)?;
    let rim = wires(&mut stage.shapes, &wing.edge, 0.8)?;
    stage.mark("Border of the thin sheet", rim)?;

    stage.step(
        "Enlarged corner",
        "Two by two panels, larger: the bare sheet above, and below it the same with its wall.",
    );
    let sample = folded(&mut stage.shapes, fold, 2, 2)?;
    // Turned so that one looks straight at a cut end.
    let (sin, cos) = 40.0f64.to_radians().sin_cos();
    let large = |k: f64, up: f64| Matrix {
        x: Vec3::new(cos, sin, 0.0) * k,
        y: Vec3::new(-sin, cos, 0.0) * k,
        z: Vec3::Z * k,
        origin: Vec3::new(-55.0, -185.0, up),
    };
    let (thick, _) = thickened(&mut stage.shapes, &sample.sheet, wall, side)?;
    let thick = moved(&mut stage.shapes, &thick, &large(MAGNIFIED, -25.0))?;
    stage.show("Corner with its wall", Look::Yellow, thick)?;
    let bare = moved(&mut stage.shapes, &sample.sheet, &large(MAGNIFIED, 35.0))?;
    stage.show("Corner as a thin sheet", Look::White, bare)?;
    let shifted = |up: f64| {
        let m = large(MAGNIFIED, up);
        let put = move |p: Vec3| m.origin + m.x * p.x + m.y * p.y + m.z * p.z;
        sample.edge.iter().map(move |side| line(put(side.start_point()), put(side.end_point())))
    };
    let lines = shifted(-25.0).chain(shifted(35.0)).collect::<Result<Vec<_>>>()?;
    let lines = wires(&mut stage.shapes, &lines, 1.2)?;
    stage.mark("Borders of the corner", lines)?;

    satellite::build(stage, &wing, side, wall)
}

/// The fold as a thin sheet, with the corners of its panels, its border, its area and how level its panels are.
pub(super) struct Fold {
    sheet: Body,
    pub(super) grid: Vec<Vec<Vec3>>,
    edge: Vec<Segment>,
    area: f64,
    pub(super) slope: f64,
}

fn folded(shapes: &mut Shapes, fold: f64, panels: u32, rows: u32) -> Result<Fold> {
    let skew = SKEW.to_radians();
    // Every other crease stands this high. The zigzag of the creases follows from it.
    let high = ALONG * skew.sin() * fold.sin();
    let long = (ALONG * ALONG - high * high).sqrt();
    let shift = ALONG * CREASE * skew.cos() / long;
    let wide = (CREASE * CREASE - shift * shift).sqrt();
    let knot = |i: u32, j: u32| {
        Vec3::new(f64::from(i) * long + f64::from(j % 2) * shift, f64::from(j) * wide, f64::from(i % 2) * high)
    };
    // Both ends of the wing are cut square to their creases. The thin rim that `thicken` builds needs that.
    let step = ALONG * skew.cos() / CREASE;
    let cut = |i: u32| 0.5 + step * (f64::from(panels) / 2.0 - f64::from(i));
    let place = |i: u32, j: u32| {
        let part = |from: Vec3, to: Vec3, share: f64| from + (to - from) * share;
        if j == 0 {
            part(knot(i, 0), knot(i, 1), cut(i))
        } else if j == rows {
            // The creases of the last row run like those of the first one when the number of rows is odd.
            let share = if rows.is_multiple_of(2) { 1.0 - cut(i) } else { cut(i) };
            part(knot(i, j - 1), knot(i, j), share)
        } else {
            knot(i, j)
        }
    };
    let grid: Vec<Vec<Vec3>> = (0..=panels).map(|i| (0..=rows).map(|j| place(i, j)).collect()).collect();

    let mut pieces = Vec::new();
    let (mut area, mut slope) = (0.0, 0.0);
    for i in 0..panels as usize {
        for j in 0..rows as usize {
            let c = [grid[i][j], grid[i + 1][j], grid[i + 1][j + 1], grid[i][j + 1]];
            let across = (c[2] - c[0]).cross(c[3] - c[1]);
            let normal = across.unit().ok_or_else(|| Error::broken("a flat panel"))?;
            area += across.length() / 2.0;
            slope = normal.z;
            let frame = Frame::new(c[0], normal, c[1] - c[0]).ok_or_else(|| Error::broken("a flat panel"))?;
            let sides = (0..4).map(|k| line(c[k], c[(k + 1) % 4])).collect::<Result<Vec<_>>>()?;
            pieces.push(Piece { surface: Surface::Plane { frame }, borders: vec![sides] });
        }
    }
    let sheet = stitch_pieces(shapes, &pieces, 1e-6, false)?.bodies.swap_remove(0);
    // First the two long rims, then the two ends.
    let mut edge = Vec::new();
    for j in 0..rows as usize {
        edge.push(line(grid[0][j], grid[0][j + 1])?);
        edge.push(line(grid[panels as usize][j + 1], grid[panels as usize][j])?);
    }
    for i in 0..panels as usize {
        edge.push(line(grid[i][0], grid[i + 1][0])?);
        edge.push(line(grid[i][rows as usize], grid[i + 1][rows as usize])?);
    }
    Ok(Fold { sheet, grid, edge, area, slope })
}

/// The sheet with its wall, and how far the middle of the wall lies to the front of the sheet.
fn thickened(shapes: &mut Shapes, sheet: &Body, wall: f64, side: &str) -> Result<(Body, f64)> {
    Ok(match side {
        "to the front" => (thicken(shapes, sheet, wall, false)?, wall / 2.0),
        "to the back" => (thicken(shapes, sheet, -wall, false)?, -wall / 2.0),
        _ => (thicken(shapes, sheet, wall / 2.0, true)?, 0.0),
    })
}
