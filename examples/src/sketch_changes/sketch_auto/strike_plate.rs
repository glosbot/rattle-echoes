// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The strike plate of a door lock, with its recess in the door frame.

use super::{AUTO, add, by_size, solved};
use crate::draw::{at, block, level, raise, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Error, Result, Vec3, cut,
    hole::{Depth, Hole, Mouth, hole},
    join,
    sketch::{Area, CurveKind, Drawing},
    solid::{End, cone},
    topology,
};

pub(super) const EXAMPLE: Example = Example {
    key: "strike_plate",
    name: "Strike plate of a door lock",
    about: "The steel plate in a door frame that the latch and the bolt snap into. Its outline with two openings and \
            two screw holes is drawn by hand; the kernel finds the rules and sizes that make it exact, and the same \
            sketch then shapes the plate, the openings in the wood and the screw holes.",
    look_at: "Beside the frame lie the hand drawing with enlarged errors (red) and the solved sketch (green). Make the \
              drawing worse, or the plate longer: the same rules are found.",
    variants: &[AUTO],
    settings: &[
        Setting::length("length", "Length of the plate", 76.0, 70.0, 84.0),
        Setting::length("opening", "Length of each opening", 14.0, 11.0, 15.0),
        Setting {
            key: "off",
            name: "How far the drawing is off",
            kind: crate::Kind::Number { default: 0.05, low: 0.02, high: 0.08, step: 0.01, unit: "mm" },
        },
    ],
    build,
};

/// Width of the plate, radii of its corners and of those of the openings, its thickness, and the frame.
const WIDE: f64 = 24.0;
const CORNER: f64 = 4.0;
const SMALL: f64 = 2.0;
const PLATE: f64 = 2.5;
const FRAME: Vec3 = Vec3::new(108.0, 40.0, 20.0);
/// Screw holes: how far from the ends, their diameter, and the diameter of the countersink.
const SCREW: (f64, f64, f64) = (9.0, 5.0, 8.5);

/// Four lines and four arcs with one radius, shared points, counter-clockwise.
fn rounded(drawing: &mut Drawing, low: Vec3, high: Vec3, r: f64) {
    let ends = [
        at(low.x + r, low.y),
        at(high.x - r, low.y),
        at(high.x, low.y + r),
        at(high.x, high.y - r),
        at(high.x - r, high.y),
        at(low.x + r, high.y),
        at(low.x, high.y - r),
        at(low.x, low.y + r),
    ]
    .map(|p| drawing.point(p));
    let centres =
        [at(high.x - r, low.y + r), at(high.x - r, high.y - r), at(low.x + r, high.y - r), at(low.x + r, low.y + r)]
            .map(|p| drawing.point(p));
    for side in 0..4 {
        add(drawing, CurveKind::Line { start: ends[2 * side], end: ends[2 * side + 1] });
        add(
            drawing,
            CurveKind::Arc { centre: centres[side], start: ends[2 * side + 1], end: ends[(2 * side + 2) % 8] },
        );
    }
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (long, opening) = (values.number("length")?, values.number("opening")?);
    let mut meant = Drawing::default();
    rounded(&mut meant, Vec3::ZERO, at(long, WIDE), CORNER);
    for from in [17.0, long - 17.0 - opening] {
        rounded(&mut meant, at(from, 5.0), at(from + opening, WIDE - 5.0), SMALL);
    }
    for x in [SCREW.0, long - SCREW.0] {
        let centre = meant.point(at(x, WIDE / 2.0));
        add(&mut meant, CurveKind::Circle { centre, radius: SCREW.1 / 2.0 });
    }
    let sketch = solved(stage, &meant, values.number("off")?, Vec3::new(0.0, -42.0, 0.0))?;

    let found = by_size(&sketch)?;
    let [plate_area, first, second, ..] = found.as_slice() else {
        return Err(Error::broken("the plate and two openings"));
    };
    let round = |r: f64| (4.0 - std::f64::consts::PI) * r * r;
    let holes = 2.0 * (opening * (WIDE - 10.0) - round(SMALL)) + std::f64::consts::PI * SCREW.1.powi(2) / 2.0;
    let by_formula = long * WIDE - round(CORNER) - holes;
    stage.note("Area of the sketch of the plate", plate_area.size, "mm²");
    stage.note("Area by the sizes that were meant", by_formula, "mm²");

    stage.step("Plate", format!("The solved outline with its two openings, raised {PLATE} mm."));
    // The screw holes are not raised with the outline: they are drilled, with a countersink, where the sketch has them.
    let borders = [&plate_area.borders[..1], &first.borders, &second.borders].concat();
    let outline = [borders[0].clone(), reversed(first)?, reversed(second)?];
    let base = FRAME.z - PLATE;
    let plate = raise(&mut stage.shapes, &level(base), &outline, PLATE)?;
    let places: Vec<Axis> = sketch
        .curves
        .iter()
        .filter_map(|curve| match curve.kind {
            CurveKind::Circle { centre, .. } => {
                let c = sketch.points[centre as usize];
                Some(Axis { origin: Vec3::new(c.x, c.y, FRAME.z), direction: -Vec3::Z })
            }
            _ => None,
        })
        .collect();
    let mouth = Mouth::Sink { diameter: SCREW.2, angle: 90_f64.to_radians(), recess: 0.0 };
    let countersunk = Hole { mouth, ..Hole::new(SCREW.1, Depth::Through) };
    let faces = topology(&stage.shapes, &plate)?;
    let plate = hole(&mut stage.shapes, &plate, &faces, &places, &countersunk)?;
    stage.show("Strike plate", Look::Brass, plate)?;

    stage.step("Door frame", "The plate sits flush in a recess of the same outline; behind the openings is a mortise.");
    let middle = long / 2.0 - FRAME.x / 2.0;
    let wood = block(&mut stage.shapes, Vec3::new(middle, -8.0, 0.0), Vec3::new(middle + FRAME.x, 32.0, FRAME.z))?;
    let mut tools = vec![raise(&mut stage.shapes, &level(base), &plate_area.borders[..1], PLATE + 1.0)?];
    for area in [first, second] {
        tools.push(raise(&mut stage.shapes, &level(5.0), &area.borders, FRAME.z - 4.0)?);
    }
    for place in &places {
        let bottom = Vec3::new(place.origin.x, place.origin.y, 6.0);
        tools.push(rod(&mut stage.shapes, bottom, place.origin + Vec3::Z, SCREW.1 / 2.0)?);
    }
    let wood = cut(&stage.shapes, &wood, &tools.iter().collect::<Vec<_>>())?;
    stage.show("Door frame", Look::Wood, wood)?;

    stage.step("Screws", "Two countersunk screws, held above their holes.");
    for (name, place) in ["First screw", "Second screw"].into_iter().zip(&places) {
        let screw = screw(stage, place.origin + Vec3::Z * 16.0)?;
        stage.show(name, Look::Steel, screw)?;
    }
    Ok(())
}

/// The border of an opening as a hole runs: clockwise.
fn reversed(area: &Area) -> Result<echoes_kernel::sketch::Border> {
    let border = area.borders.first().ok_or_else(|| Error::broken("an opening without a border"))?;
    Ok(border.iter().rev().map(|(number, piece)| (*number, piece.reversed())).collect())
}

/// A countersunk screw with a slot, its head on top at `top`.
fn screw(stage: &mut Stage, top: Vec3) -> Result<Body> {
    let neck = top - Vec3::Z * 1.9;
    let head = cone(&mut stage.shapes, End { centre: top, radius: 4.2 }, End { centre: neck, radius: 2.3 })?;
    let shank = rod(&mut stage.shapes, neck + Vec3::Z * 0.3, top - Vec3::Z * 12.0, 2.3)?;
    let body = join(&stage.shapes, &[&head, &shank])?;
    let slot = block(&mut stage.shapes, top - Vec3::new(6.0, 0.6, 1.2), top + Vec3::new(6.0, 0.6, 1.0))?;
    cut(&stage.shapes, &body, &[&slot])
}
