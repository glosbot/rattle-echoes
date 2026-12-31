// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A cable tray: one contour flange along a line with lips, walls and floor, with slots and cables.

use crate::draw::{at, block, line, rod, rounded_rectangle, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::curve::Segment;
use echoes_kernel::sheet_metal::{Contour, Rule, Sheet};
use echoes_kernel::{Body, Frame, Matrix, Result, Vec3, examine, moved};

pub(super) const EXAMPLE: Example = Example {
    key: "tray",
    name: "Cable tray",
    about: "A tray that carries cables under a ceiling. The whole cross section is drawn as one open line, and one contour \
            flange makes the sheet along it: every corner becomes a bend. Slots for cable ties are cut through the floor and \
            the walls in the flat pattern.",
    look_at: "The flat pattern beside the tray is the same sheet before bending. The orange line beside its end is the section that was drawn. Change the \
              width, the walls and the lips and see the line and the slots follow.",
    variants: &["along an open line with bends (contour flange)"],
    settings: &[
        Setting::length("width", "Width of the floor", 70.0, 50.0, 100.0),
        Setting::length("wall", "Height of the walls", 30.0, 18.0, 45.0),
        Setting::length("lip", "Lip that turns in at the top", 10.0, 6.0, 14.0),
        Setting::count("slots", "Rows of slots", 5, 2, 7),
        Setting::length("thickness", "Thickness of the sheet", 1.5, 1.0, 2.0),
    ],
    build,
};

/// Length of the piece of tray.
const LENGTH: f64 = 180.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (width, wall) = (values.number("width")?, values.number("wall")?);
    let (lip, t) = (values.number("lip")?, values.number("thickness")?);
    let rule = Rule::new(t);

    stage.step("Section", "One open line: lip, wall, floor, wall, lip. It is the outer side of the sheet.");
    // In the plane of the section: across and up
    let corners = [at(lip, wall), at(0.0, wall), at(0.0, 0.0), at(width, 0.0), at(width, wall), at(width - lip, wall)];
    let pieces = corners.windows(2).map(|pair| line(pair[0], pair[1])).collect::<Result<Vec<Segment>>>()?;
    let section = Frame { origin: Vec3::ZERO, x: Vec3::Y, y: Vec3::Z, z: Vec3::X };
    let wires: Vec<Segment> = corners
        .windows(2)
        .map(|pair| {
            line(Vec3::new(LENGTH + 45.0, pair[0].x, pair[0].y), Vec3::new(LENGTH + 45.0, pair[1].x, pair[1].y))
        })
        .collect::<Result<_>>()?;
    let wires = crate::draw::wires(&mut stage.shapes, &wires, 1.2)?;
    stage.mark("Section line", wires)?;

    stage.step("Contour flange", "The line becomes a sheet of 180 mm, with bends of a radius of one thickness.");
    let contour = Contour { line: &pieces, left: true, reach: [0.0, LENGTH], radius: None };
    let mut tray = Sheet::contour(&rule, &section, &contour)?;

    stage.step("Slots", "Slots for cable ties, cut through the floor and both walls in rows along the tray.");
    let rows = values.count("slots")?;
    let gap = LENGTH / f64::from(rows);
    let mut slots = Vec::new();
    for row in 0..rows {
        let x = gap * (f64::from(row) + 0.5);
        let places = [
            Vec3::new(x, width * 0.3, 0.0),
            Vec3::new(x, width * 0.7, 0.0),
            Vec3::new(x, 0.0, wall / 2.0),
            Vec3::new(x, width, wall / 2.0),
        ];
        for place in places {
            // In the flat pattern x runs across the tray and y along it
            let p = tray.flat_point(place)?.0;
            slots.push(rounded_rectangle(at(p.x - 2.5, p.y - 8.0), at(p.x + 2.5, p.y + 8.0), 2.4)?);
        }
    }
    let whole = tray.clone();
    tray = tray.cut(&slots)?;
    let body = tray.body(&mut stage.shapes)?;
    stage.show("Tray", Look::Aluminium, body)?;

    // Without slots: the folded tray is as large as its flat pattern and what its four bends stretch
    let folded = whole.body(&mut stage.shapes)?;
    let flat = whole.flat_body(&mut stage.shapes)?;
    let more = 4.0 * LENGTH * std::f64::consts::FRAC_PI_2 * t * t * (0.5 - 0.44);
    let expected = volume(stage, &flat)? + more;
    stage.proof("Volume of the tray before the slots", volume(stage, &folded)?, "mm³", expected);

    stage.step("Flat pattern", "The sheet as it comes from the punch, laid beside the tray.");
    let pattern = tray.flat_body(&mut stage.shapes)?;
    let pattern = laid(stage, &tray, &pattern, Vec3::new(0.0, -20.0, 0.0))?;
    stage.show("Flat pattern", Look::Grey, pattern)?;

    stage.step("Cables", "Four cables lie in the tray.");
    cables(stage, width, t)?;

    stage.step("Hangers", "Two rails under the tray with threaded rods up to the ceiling.");
    let mut hangers = Vec::new();
    for x in [30.0, 150.0] {
        hangers.push(block(&mut stage.shapes, Vec3::new(x - 8.0, -14.0, -6.0), Vec3::new(x + 8.0, width + 14.0, 0.0))?);
        for y in [-8.0, width + 8.0] {
            hangers.push(rod(&mut stage.shapes, Vec3::new(x, y, 0.0), Vec3::new(x, y, wall + 40.0), 3.0)?);
        }
    }
    let hangers = together(&hangers)?;
    stage.show("Hangers", Look::Steel, hangers)
}

fn cables(stage: &mut Stage, width: f64, t: f64) -> Result<()> {
    let room = width - 4.0 * t - 4.0;
    for (number, (name, look)) in [
        ("Red cable", Look::Red),
        ("Black cable", Look::Black),
        ("Blue cable", Look::Blue),
        ("Yellow cable", Look::Yellow),
    ]
    .into_iter()
    .enumerate()
    {
        let y = 2.0 * t + 2.0 + room * (number as f64 + 0.5) / 4.0;
        let radius = (room / 8.0 - 0.4).min(6.0);
        let z = t + radius;
        let cable = rod(&mut stage.shapes, Vec3::new(-14.0, y, z), Vec3::new(LENGTH + 14.0, y, z), radius)?;
        stage.show(name, look, cable)?;
    }
    Ok(())
}

/// Moves the flat body of a sheet so that its x goes against y and its y along x, beside the tray.
fn laid(stage: &mut Stage, sheet: &Sheet, body: &Body, to: Vec3) -> Result<Body> {
    let frame = sheet.panel_frame(sheet.standing())?;
    // Back into the plane of the flat pattern, then turned a quarter and moved
    let back = |v: Vec3| Vec3::new(frame.x.dot(v), frame.y.dot(v), frame.z.dot(v));
    let turn = |v: Vec3| {
        let flat = back(v);
        Vec3::new(flat.y, -flat.x, flat.z)
    };
    let (x, y, z) = (turn(Vec3::X), turn(Vec3::Y), turn(Vec3::Z));
    // The corner of the flat pattern lands at `to`
    let corner = sheet.flat_pattern()?.low;
    let start = turn(-frame.origin) - Vec3::new(corner.y, -corner.x, 0.0);
    let matrix = Matrix { x, y, z, origin: start + to };
    moved(&mut stage.shapes, body, &matrix)
}

fn volume(stage: &Stage, body: &Body) -> Result<f64> {
    Ok(examine(&stage.shapes, body)?.1?.volume)
}
