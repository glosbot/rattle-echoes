// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A volcano with its contour lines: the flat areas that level planes cut out of the mountain, with the crater as a hole.

use crate::draw::{block, level, raise, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Matrix, Result, Vec3, area,
    curve::Segment,
    cut, join, moved,
    solid::{End, cone},
    view::Sections,
};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "volcano",
    name: "Volcano with contour lines",
    about: "A small landscape model. The operation cuts the mountain with level planes, one above the other, and gets \
            flat areas with exact borders, with the crater as a hole. Their borders are the contour lines of a map, and \
            the areas, pushed up to thin sheets, build the mountain again as a layer model.",
    look_at: "The orange lines on the mountain are the contour lines. Beside it, the same areas are stacked as sheets \
              of wood. One of them is lifted out in red, so that you see the hole of the crater.",
    variants: &["plane through a body, as flat areas with holes"],
    settings: &[
        Setting::length("interval", "Height between two contour lines", 4.0, 3.0, 6.0),
        Setting::length("crater", "Diameter of the crater", 18.0, 12.0, 20.0),
        Setting::count("lifted", "Which sheet is lifted out, counted from the top", 2, 1, 5),
    ],
    build,
};

/// Height, the depth of the crater, and its radius at the bottom.
const HEIGHT: f64 = 36.0;
const DEPTH: f64 = 13.0;
const BOTTOM: f64 = 3.5;
/// Each peak from its foot, below the ground, to its top: middle and radius at both ends.
const PEAKS: [[[f64; 4]; 2]; 4] = [
    [[0.0, 0.0, -4.0, 48.0], [0.0, 0.0, HEIGHT, 14.0]],
    [[-32.0, 12.0, -4.0, 30.0], [-32.0, 12.0, 24.0, 4.0]],
    [[29.0, -19.0, -4.0, 27.0], [29.0, -19.0, 18.0, 5.0]],
    [[14.0, 30.0, -4.0, 25.0], [14.0, 30.0, 21.0, 3.0]],
];

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (interval, crater) = (values.number("interval")?, values.number("crater")? / 2.0);
    let summit = Vec3::ZERO;

    stage.step("Mountain", "A main cone and three smaller peaks around it, joined into one body with a flat ground.");
    let hill = hill(stage)?;
    stage.step("Crater", "A cone is cut into the summit.");
    let floor = End { centre: summit + Vec3::Z * (HEIGHT - DEPTH), radius: BOTTOM };
    let slope = (crater - BOTTOM) / DEPTH;
    let mouth = End { centre: summit + Vec3::Z * (HEIGHT + 2.0), radius: crater + 2.0 * slope };
    let tool = cone(&mut stage.shapes, floor, mouth)?;
    let mountain = cut(&stage.shapes, &hill, &[&tool])?;
    stage.show("Mountain", Look::Green, mountain.clone())?;

    stage.step(
        "Level cuts",
        "Planes one interval apart cut the mountain. Each gives its areas, with the crater as a hole.",
    );
    let count = ((HEIGHT - 0.5) / interval) as u32;
    let heights: Vec<f64> = (1..=count).map(|number| interval * f64::from(number)).collect();
    let cuts = Sections::new(&stage.shapes, &mountain, &level(0.0))?.stack(&heights)?;
    let mut lines = Vec::new();
    for (areas, &height) in cuts.iter().zip(&heights) {
        for border in areas.iter().flat_map(|area| &area.borders) {
            lines.extend(border.iter().map(|(_, piece)| up(piece, height)));
        }
    }
    let lines = lines.into_iter().collect::<Result<Vec<_>>>()?;
    let drawn = wires(&mut stage.shapes, &lines, 0.9)?;
    stage.mark("Contour lines", drawn)?;

    let chosen = count.checked_sub(values.count("lifted")?).map(|number| number as usize);
    let chosen = chosen.ok_or_else(|| Error::argument("there are not so many sheets"))?;
    proof(stage, &hill, &cuts[chosen], heights[chosen], crater)?;

    stage
        .step("Layer model", "Each area is pushed up to a sheet as thick as the interval, and the sheets are stacked.");
    let aside = Vec3::new(132.0, 0.0, 0.0);
    let base = Sections::new(&stage.shapes, &mountain, &level(0.0))?.at(0.3)?;
    let mut layers = vec![(0.0, base)];
    layers.extend(heights.iter().copied().zip(cuts.iter().cloned()));
    for (number, (height, areas)) in layers.iter().enumerate() {
        let thick = interval.min(HEIGHT - height);
        let mut sheets = Vec::new();
        for area in areas {
            sheets.push(raise(&mut stage.shapes, &level(*height), &area.borders, thick)?);
        }
        let sheet = crate::draw::together(&sheets)?;
        let lifted = number == chosen + 1;
        let place = aside + Vec3::Z * if lifted { HEIGHT - height + 18.0 } else { 0.0 };
        let body = moved(&mut stage.shapes, &sheet, &Matrix { origin: place, ..Matrix::IDENTITY })?;
        let look = match (lifted, number % 2) {
            (true, _) => Look::Red,
            (false, 0) => Look::Wood,
            _ => Look::Brass,
        };
        stage.show(format!("Sheet {}", number + 1), look, body)?;
    }
    Ok(())
}

/// A piece of a border in the x-y plane, at its height.
fn up(piece: &Segment, height: f64) -> Result<Segment> {
    let place = Matrix { origin: Vec3::Z * height, ..Matrix::IDENTITY };
    piece.moved(&place).ok_or_else(|| Error::broken("a curve that cannot be moved"))
}

/// The crater is a hole in the area: the area is that of the whole mountain without the circle.
fn proof(stage: &mut Stage, hill: &Body, areas: &[area::Area], height: f64, crater: f64) -> Result<()> {
    let whole = Sections::new(&stage.shapes, hill, &level(0.0))?.at(height)?;
    let found: f64 = areas.iter().map(|area| area.size).sum();
    let above = (height - (HEIGHT - DEPTH)).max(0.0);
    let hole = if above > 0.0 { PI * (BOTTOM + (crater - BOTTOM) * above / DEPTH).powi(2) } else { 0.0 };
    let expected = whole.iter().map(|area| area.size).sum::<f64>() - hole;
    stage.note("Height of the lifted sheet", height, "mm");
    stage.proof("Area of the lifted sheet", found, "mm²", expected);
    Ok(())
}

/// The mountain without its crater: round peaks, joined and cut flat below.
fn hill(stage: &mut Stage) -> Result<Body> {
    let mut peaks = Vec::new();
    for [from, to] in PEAKS {
        let end = |p: [f64; 4]| End { centre: Vec3::new(p[0], p[1], p[2]), radius: p[3] };
        peaks.push(cone(&mut stage.shapes, end(from), end(to))?);
    }
    let whole = join(&stage.shapes, &peaks.iter().collect::<Vec<_>>())?;
    let below = block(&mut stage.shapes, Vec3::new(-150.0, -150.0, -60.0), Vec3::new(150.0, 150.0, 0.0))?;
    cut(&stage.shapes, &whole, &[&below])
}
