// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A turned candle holder: its half outline is drawn roughly and then sized by diameters, heights and two angles.

use super::{dimension_line, drawing, flat, standing};
use crate::draw::{at, border, circle, level, line, raise, rod, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Error, Result, Vec3,
    sketch::solver::{Along, Constraint, Dimension, Entity, Size, Sketch},
    solid::{End, Revolve, cone, revolve},
};
use std::f64::consts::TAU;

pub(super) const EXAMPLE: Example = Example {
    key: "candle_holder",
    name: "Turned candle holder",
    about: "A candle holder turned from wood. Its half outline is drawn by eye and then sized by the diameters across \
            the axis, by heights and by the two slopes. The total height and the length of the foot's slope are only \
            measured, and the solver reads them back.",
    look_at: "The orange outline floating at the left is the rough drawing: compare it with the cut faces of the \
              holder. Change the slope of the foot and watch how the total height follows from the other sizes.",
    variants: &["distance: along, horizontal, vertical", "angle", "diameter across an axis", "only measuring (driven)"],
    settings: &[
        Setting::length("foot", "Diameter of the foot", 62.0, 50.0, 70.0),
        Setting::length("stem", "Diameter of the stem", 15.0, 12.0, 20.0),
        Setting::length("cup", "Diameter of the cup", 38.0, 32.0, 44.0),
        Setting::angle("slope", "Slope of the foot", 24.0, 15.0, 42.0),
        Setting::length("neck", "Length of the stem", 30.0, 20.0, 40.0),
    ],
    build,
};

/// The fixed sizes: the flare of the cup from the upright, the rim of the foot, the lip and the bore for the candle.
const FLARE: f64 = 40.0;
const RIM: f64 = 5.0;
const LIP: f64 = 8.0;
const BORE: f64 = 22.0;
const DEEP: f64 = 12.0;

/// The half outline as drawn by eye; the first curve is the axis.
fn rough() -> Sketch {
    let mut sketch = Sketch::default();
    let places =
        [(27.0, 3.0), (30.0, 9.0), (9.0, 21.0), (11.0, 43.0), (21.0, 55.0), (18.0, 65.0), (8.0, 63.0), (12.0, 49.0)];
    let low = sketch.fixed_point(0.0, 0.0);
    let top = sketch.fixed_point(0.0, 70.0);
    sketch.line(low, top);
    let mut corners = vec![low];
    corners.extend(places.map(|(x, y)| sketch.point(x, y)));
    corners.push(sketch.point(-1.0, 52.0));
    // From the axis around to the axis: bottom, rim, slope (drawn downwards), stem, flare, lip, top, bore, floor.
    let pairs = [(0, 1), (1, 2), (3, 2), (3, 4), (4, 5), (5, 6), (6, 7), (7, 8), (8, 9)];
    for (from, to) in pairs {
        sketch.line(corners[from], corners[to]);
    }
    sketch
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (foot, stem, cup) = (values.number("foot")?, values.number("stem")?, values.number("cup")?);
    let (slope, neck) = (values.angle("slope")?, values.number("neck")?);

    stage.step("Rough drawing", "The half outline of the holder beside its axis, drawn by eye with every size wrong.");
    let drawn = rough();
    let shown = drawing(stage, &drawn, &standing(Vec3::new(-78.0, 0.0, 0.0)), 1.0)?;
    stage.mark("Rough drawing", shown)?;
    let before = drawing(stage, &drawn, &standing(Vec3::ZERO), 0.8)?;
    stage.before("Rough drawing at its place", before)?;

    stage.step(
        "Sizes",
        format!("Diameters of {foot}, {stem} and {cup} mm across the axis, a stem of {neck} mm and two slopes."),
    );
    let mut sketch = rough();
    // Points: 2.. are the corners after the two ends of the axis, in the order of the outline.
    let p = |corner: usize| if corner == 0 { 0 } else { corner + 1 };
    for curve in [1, 7, 9] {
        sketch.constrain(Constraint::Horizontal(curve));
    }
    for curve in [2, 4, 6, 8] {
        sketch.constrain(Constraint::Vertical(curve));
    }
    sketch.constrain(Constraint::VerticalPoints(p(9), p(0)));
    for (corner, diameter) in [(1, foot), (3, stem), (5, cup), (7, BORE)] {
        sketch.dimension(Size::AcrossAxis { axis: 0, to: Entity::Point(p(corner)) }, diameter);
    }
    for (from, to, value) in [(1, 2, RIM), (3, 4, neck), (5, 6, LIP), (7, 8, DEEP)] {
        sketch.dimension(Size::Distance { from: p(from), to: p(to), along: Along::Vertical }, value);
    }
    sketch.dimension(Size::Angle { one: 1, two: 3, turned: false }, slope);
    sketch.dimension(Size::Angle { one: 0, two: 5, turned: false }, FLARE.to_radians());
    let measured = [
        Size::Distance { from: p(0), to: p(6), along: Along::Vertical },
        Size::Distance { from: p(3), to: p(2), along: Along::Aligned },
        Size::Distance { from: p(7), to: p(6), along: Along::Horizontal },
    ];
    for size in measured {
        sketch.dimensions.push(Dimension { size, value: 0.0, driving: false });
    }
    let state = sketch.solve().map_err(Error::from)?;
    let read = |size: &Size| sketch.measure(size).map_err(Error::refused);
    let rise = (foot - stem) / 2.0 * slope.tan();
    let high = RIM + rise + neck + (cup - stem) / 2.0 / FLARE.to_radians().tan() + LIP;
    stage.proof("Total height, only measured", read(&measured[0])?, "mm", high);
    stage.proof(
        "Length of the slope of the foot, only measured",
        read(&measured[1])?,
        "mm",
        (foot - stem) / 2.0 / slope.cos(),
    );
    stage.proof("Wall beside the candle, only measured", read(&measured[2])?, "mm", (cup - BORE) / 2.0);
    stage.proof("Directions that can still move", state.free as f64, "", 0.0);

    stage.step("Turn", "The solved outline turned about the axis, three quarters of the way, so that one sees inside.");
    let corner = |corner: usize| flat(sketch.points[p(corner)].at);
    let pieces = (0..10).map(|i| line(corner(i), corner((i + 1) % 10))).collect::<Result<Vec<_>>>()?;
    let borders = [border(pieces)];
    let place = super::upright(0.0);
    let axis = echoes_kernel::Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    let turn = Revolve { place, borders: &borders, axis, start: 0.0, end: 0.75 * TAU, solid: true };
    let holder = revolve(&mut stage.shapes, &turn)?;
    stage.show("Holder", Look::Wood, holder)?;

    stage.step("Candle", "A candle in the bore, with its wick and flame.");
    let floor = corner(8).y;
    let top = floor + 0.1 + 48.0;
    let candle = raise(&mut stage.shapes, &level(floor + 0.1), &[circle(at(0.0, 0.0), BORE / 2.0 - 0.3)], 48.0)?;
    stage.show("Candle", Look::White, candle)?;
    let wick = rod(&mut stage.shapes, Vec3::new(0.0, 0.0, top + 0.1), Vec3::new(0.0, 0.0, top + 4.0), 0.6)?;
    stage.show("Wick", Look::Black, wick)?;
    let end = |z: f64, radius: f64| End { centre: Vec3::new(0.0, 0.0, z), radius };
    let low = cone(&mut stage.shapes, end(top + 4.1, 1.0), end(top + 8.0, 3.4))?;
    let tip = cone(&mut stage.shapes, end(top + 8.0, 3.4), end(top + 17.0, 0.0))?;
    let flame = echoes_kernel::join(&stage.shapes, &[&low, &tip])?;
    stage.show("Flame", Look::Yellow, flame)?;

    stage.step("Sizes on the drawing", "Lines with tips show the foot, the stem and the total height.");
    let y = -foot / 2.0 - 3.0;
    let stem_at = (corner(3).y + corner(4).y) / 2.0;
    let lines = [
        dimension_line(stage, Vec3::new(-foot / 2.0, y, -3.0), Vec3::new(foot / 2.0, y, -3.0))?,
        dimension_line(
            stage,
            Vec3::new(-stem / 2.0, -stem / 2.0 - 3.0, stem_at),
            Vec3::new(stem / 2.0, -stem / 2.0 - 3.0, stem_at),
        )?,
        dimension_line(stage, Vec3::new(foot / 2.0 + 8.0, 0.0, 0.0), Vec3::new(foot / 2.0 + 8.0, 0.0, corner(6).y))?,
    ];
    stage.mark("Dimension lines", together(&lines)?)?;
    Ok(())
}
