// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A relief model of a mountain with a lake, from a table of heights, in a wooden frame.

use crate::draw::block;
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Result, Vec3, common, cut, measure,
    solid::{Floor, Heights, heights_facets},
};

pub(super) const EXAMPLE: Example = Example {
    key: "heights_relief",
    name: "Mountain relief model",
    about: "A landscape as a table of heights: a mountain with two summits, a ridge and a lake in a hollow. The body is \
            made as OpenSCAD makes one from a table: four flat triangles in every cell, upright walls and a flat floor.",
    look_at: "Look from the side at the facets, then from above. Raise the summit, refine the table and fill the lake to \
              another level.",
    variants: &["from a table of heights"],
    settings: &[
        Setting::length("summit", "Height of the main summit above the plain", 22.0, 12.0, 32.0),
        Setting::count("cells", "Cells along the long side", 36, 20, 48),
        Setting::length("level", "Level of the lake", 6.5, 5.0, 8.0),
    ],
    build,
};

const LONG: f64 = 120.0;
const SHORT: f64 = 84.0;
/// The plain lies this high above the floor of the model at z = 0.
const PLAIN: f64 = 10.0;
/// Above this height there is snow.
const SNOW: f64 = 23.0;

/// A round hill: its middle, its width and its height.
fn hill(x: f64, y: f64, at: [f64; 2], width: f64, height: f64) -> f64 {
    let far = ((x - at[0]).powi(2) + (y - at[1]).powi(2)) / (width * width);
    height * (-far).exp()
}

/// The height of the land at a place.
fn land(x: f64, y: f64, summit: f64) -> f64 {
    let ridge = hill(x, y, [62.0, 62.0], 14.0, summit)
        + hill(x, y, [88.0, 52.0], 11.0, summit * 0.7)
        + hill(x, y, [74.0, 58.0], 14.0, summit * 0.35)
        + hill(x, y, [104.0, 24.0], 12.0, summit * 0.25);
    let lake = hill(x, y, [34.0, 30.0], 17.0, 7.5);
    PLAIN + ridge - lake + 0.3 * (x / 6.0).sin() * (y / 5.0).cos()
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (summit, cells) = (values.number("summit")?, values.count("cells")?);
    let level = values.number("level")?;
    let size = LONG / f64::from(cells);
    let across = (SHORT / size).round() as u32;
    let rows: Vec<Vec<f64>> = (0..=across)
        .map(|j| (0..=cells).map(|i| land(f64::from(i) * size, f64::from(j) * size, summit)).collect())
        .collect();

    stage.step(
        "Table",
        format!("{} rows of {} heights, {size:.2} mm apart, computed from hills.", across + 1, cells + 1),
    );
    stage.note("Cells", f64::from(cells * across), "");
    let table = Heights { rows: &rows, cell: [size, size], floor: Floor::At(0.0), centred: false };
    let relief = heights_facets(&mut stage.shapes, &table)?;
    let mut mean = 0.0;
    for j in 0..across as usize {
        for i in 0..cells as usize {
            mean += (rows[j][i] + rows[j][i + 1] + rows[j + 1][i] + rows[j + 1][i + 1]) / 4.0;
        }
    }
    let volume = measure(&stage.shapes, &relief)?.volume;
    stage.proof("Volume of the land", volume, "mm³", mean * size * size);
    stage.before("Land in one piece", relief.clone())?;

    stage.step("Snow", "The same land divided at a height: what is above is white. A low mountain has none.");
    if summit + PLAIN > SNOW + 2.0 {
        let above = block(&mut stage.shapes, Vec3::new(-1.0, -1.0, SNOW), Vec3::new(LONG + 1.0, SHORT + 8.0, 60.0))?;
        let low = cut(&stage.shapes, &relief, &[&above])?;
        stage.show("Land", Look::Green, low)?;
        let cap = common(&stage.shapes, &[&relief, &above])?;
        stage.show("Snow cap", Look::White, cap)?;
    } else {
        stage.show("Land", Look::Green, relief.clone())?;
    }

    stage.step("Lake", "Water up to the set level: a slab from which the land is cut away.");
    let width = f64::from(across) * size;
    let slab = block(&mut stage.shapes, Vec3::new(2.0, 2.0, 2.0), Vec3::new(70.0, 62.0, level))?;
    let water = cut(&stage.shapes, &slab, &[&relief])?;
    stage.show("Lake", Look::Blue, water)?;

    stage.step("Frame", "A wooden frame around the model, as high as the plain.");
    let frame = frame(stage, width)?;
    stage.show("Frame", Look::Wood, frame)
}

/// A ring of wood around the footprint of the model.
fn frame(stage: &mut Stage, width: f64) -> Result<Body> {
    let outer = block(&mut stage.shapes, Vec3::new(-8.0, -8.0, -3.0), Vec3::new(LONG + 8.0, width + 8.0, 7.0))?;
    let inner = block(&mut stage.shapes, Vec3::new(0.0, 0.0, 0.0), Vec3::new(LONG, width, 30.0))?;
    cut(&stage.shapes, &outer, &[&inner])
}
