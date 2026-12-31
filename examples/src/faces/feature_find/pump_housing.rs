// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A pump foot as it might arrive from a supplier: a flange with a spigot, two ribs, a seal pocket and screw holes.

use super::{VARIANTS, foreign, found};
use crate::draw::{at, block, level, raise, rod, rounded_rectangle};
use crate::{Example, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Error, Result, Shapes, Vec3, cut,
    edge::{Bevel, BevelSize, chamfer},
    hole::{Depth, Hole, Mouth, hole},
    join, topology,
};

pub(super) const EXAMPLE: Example = Example {
    key: "pump_housing",
    name: "Pump foot from a file",
    about: "A supplier sends the foot of a small pump as a STEP file, so nothing is known about how it was drawn. From its \
            faces alone come the screw holes with their counterbores, the spigot with its bore, the ribs, the seal pocket \
            and the rounded and bevelled edges, each with its sizes.",
    look_at: "Beside the grey part from the file stands the same skin, coloured by what was found: blue for holes, steel \
              for the spigot, red for the ribs, green for the pocket, yellow for roundings and copper for bevels. The \
              thin lines are the hole axes. Change the sizes and watch the numbers follow.",
    variants: VARIANTS,
    settings: &[
        Setting::length("screw", "Diameter of the screw holes", 7.0, 5.5, 9.0),
        Setting::length("deep", "Depth of the seal pocket", 5.0, 3.0, 7.0),
        Setting::length("high", "Height of the spigot", 24.0, 18.0, 28.0),
        Setting::length("rib", "Thickness of the ribs", 4.0, 3.0, 5.0),
        Setting::length("bevel", "Width of the bevels", 1.5, 1.0, 2.0),
    ],
    build,
};

/// Length, width and thickness of the foot, and the radius of its corners.
const SIZE: Vec3 = Vec3::new(130.0, 90.0, 10.0);
const CORNER: f64 = 10.0;
/// Where the spigot stands, its radius and that of its bore.
const SPIGOT: (f64, f64) = (40.0, 45.0);
const WIDE: f64 = 18.0;
const BORE: f64 = 9.0;
/// The seal pocket: its two corners and the radius of its corners.
const POCKET: [f64; 4] = [70.0, 24.0, 114.0, 66.0];
const INNER: f64 = 6.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (screw, deep) = (values.number("screw")?, values.number("deep")?);
    let (high, rib, bevel) = (values.number("high")?, values.number("rib")?, values.number("bevel")?);

    stage.step(
        "Draw the part",
        "A flange with rounded corners, a spigot, two ribs, a pocket and four counterbored holes.",
    );
    let made = part(&mut stage.shapes, screw, deep, high, rib, bevel)?;

    stage.step("Send it as a file", "The part is written as a STEP file and read back: only faces and edges are left.");
    let body = foreign(stage, &made)?;

    stage.step("Recognise", "Every feature is found on the faces and edges and given a colour of its own.");
    let found = found(stage, &body, Vec3::Y * -(SIZE.y + 30.0), 3.0)?;
    let first = found.holes.iter().find(|h| h.mouth_depth > 0.0).ok_or_else(|| Error::broken("a counterbore"))?;
    stage.proof("Screw hole, diameter", first.diameter, "mm", screw);
    stage.proof("Screw hole, counterbore", first.mouth_diameter, "mm", screw + 5.0);
    stage.proof("Screw hole, depth of the counterbore", first.mouth_depth, "mm", 5.0);
    let spigot = found.bosses.first().ok_or_else(|| Error::broken("the spigot"))?;
    stage.proof("Spigot, diameter", spigot.diameter, "mm", 2.0 * WIDE);
    stage.proof("Spigot, height above the flange", spigot.height, "mm", high);
    let pocket = found.pockets.first().ok_or_else(|| Error::broken("the pocket"))?;
    stage.proof("Pocket, depth", pocket.depth, "mm", deep);
    stage.proof("Pocket, smallest corner radius", pocket.corner.unwrap_or(0.0), "mm", INNER);
    let area = (POCKET[2] - POCKET[0]) * (POCKET[3] - POCKET[1]) - (4.0 - std::f64::consts::PI) * INNER * INNER;
    stage.proof("Pocket, opening", pocket.area, "mm²", area);
    let first = found.ribs.first().ok_or_else(|| Error::broken("a rib"))?;
    stage.proof("Rib, thickness", first.thickness, "mm", rib);
    stage.proof("Rib, height", first.height, "mm", high - 8.0);
    let bevels = found.bevels.iter().filter(|b| (b.width - bevel * 2f64.sqrt()).abs() < 1e-6).count();
    stage.proof("Bevels of the asked width", bevels as f64, "", 9.0);
    stage.proof("Roundings, four at the corners and four in the pocket", found.roundings.len() as f64, "", 8.0);
    Ok(())
}

/// The part as it was drawn.
fn part(shapes: &mut Shapes, screw: f64, deep: f64, high: f64, rib: f64, bevel: f64) -> Result<Body> {
    let outline = rounded_rectangle(at(0.0, 0.0), at(SIZE.x, SIZE.y), CORNER)?;
    let flange = raise(shapes, &level(0.0), &[outline], SIZE.z)?;
    let flange = bevelled(shapes, &flange, bevel, |start, end| start.z > 9.9 && end.z > 9.9)?;
    let (x, y) = SPIGOT;
    let foot = Vec3::new(x, y, SIZE.z - 1.0);
    let spigot = rod(shapes, foot, Vec3::new(x, y, SIZE.z + high), WIDE)?;
    let spigot = bevelled(shapes, &spigot, bevel, |start, end| start.z > SIZE.z && end.z > SIZE.z)?;
    let top = SIZE.z + high - 8.0;
    let ribs = [(y + 8.0, 84.0), (6.0, y - 8.0)]
        .map(|(from, to)| block(shapes, Vec3::new(x - rib / 2.0, from, 9.0), Vec3::new(x + rib / 2.0, to, top)));
    let [one, two] = ribs;
    let body = join(shapes, &[&flange, &spigot, &one?, &two?])?;
    let bore = rod(shapes, Vec3::new(x, y, -1.0), Vec3::new(x, y, SIZE.z + high + 1.0), BORE)?;
    let [a, b, c, d] = POCKET;
    let low = SIZE.z - deep;
    let inside = rounded_rectangle(at(a, b), at(c, d), INNER)?;
    let tool = raise(shapes, &level(low), &[inside], deep + 1.0)?;
    let body = cut(shapes, &body, &[&bore, &tool])?;
    let faces = topology(shapes, &body)?;
    let places = [(10.0, 10.0), (120.0, 10.0), (120.0, 80.0), (10.0, 80.0)]
        .map(|(x, y)| Axis { origin: Vec3::new(x, y, SIZE.z), direction: -Vec3::Z });
    let mouth = Mouth::Bore { diameter: screw + 5.0, depth: 5.0 };
    hole(shapes, &body, &faces, &places, &Hole { mouth, ..Hole::new(screw, Depth::Through) })
}

/// The body with a bevel on every edge whose ends fit.
fn bevelled(shapes: &mut Shapes, body: &Body, width: f64, fits: impl Fn(Vec3, Vec3) -> bool) -> Result<Body> {
    let faces = topology(shapes, body)?;
    let edges = (0..)
        .zip(&faces.edges)
        .filter(|(_, edge)| fits(edge.curve.start_point(), edge.curve.end_point()))
        .map(|(number, _)| number)
        .collect();
    chamfer(shapes, body, &faces, &[Bevel { edges, size: BevelSize::Equal(width) }])
}
