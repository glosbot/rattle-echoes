// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The base of an electronics box: a net of ribs stiffens its floor, and a notch for the cable is cut with a line.

use crate::draw::{at, block, circle, level, line, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Frame, Matrix, Result, Vec3,
    curve::Segment,
    cut, measure,
    plastic::{Rib, Web, slot, web},
};
use std::f64::consts::TAU;

pub(super) const EXAMPLE: Example = Example {
    key: "tray",
    name: "Base of a control box",
    about: "An open moulded box. A web of thin ribs, drawn as a flat net of lines with rings for the screws, stiffens \
            the floor; the lines are lengthened until they reach the walls. The notches for the cables are grooves: an \
            open line says what is cut away above it.",
    look_at: "The web is yellow and reaches every wall. Change the number of cross ribs and their height, and the \
              width of the cable notch in the front wall. What was cut out floats in front, in red.",
    variants: &["web: a net of ribs across a hollow", "slot from an open line out of the body"],
    settings: &[
        Setting::count("across", "Ribs from front to back", 3, 2, 5),
        Setting::length("rib", "Thickness of a rib", 2.5, 1.5, 4.0),
        Setting::length("height", "Height of the ribs", 12.0, 5.0, 18.0),
        Setting::length("notch", "Width of the cable notch", 26.0, 16.0, 36.0),
    ],
    build,
};

/// Size outside, and thickness of the floor and the walls.
const SIZE: Vec3 = Vec3::new(150.0, 100.0, 28.0);
const WALL: f64 = 3.0;
/// Radius of a ring around a screw, and depth of the cable notch.
const RING: f64 = 6.0;
const NOTCH: f64 = 14.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (across, rib) = (values.count("across")?, values.number("rib")?);
    let (height, notch) = (values.number("height")?, values.number("notch")?);

    stage.step("Empty box", "A floor and four walls of 3 mm.");
    let whole = block(&mut stage.shapes, Vec3::ZERO, SIZE)?;
    let room = block(&mut stage.shapes, Vec3::new(WALL, WALL, WALL), SIZE + Vec3::new(-WALL, -WALL, 5.0))?;
    let shell = cut(&stage.shapes, &whole, &[&room])?;
    stage.before("Box without ribs", shell.clone())?;

    stage.step("Web", format!("Two long lines, {across} across and two rings, all {height} mm high."));
    let inner = (SIZE.x - 2.0 * WALL, SIZE.y - 2.0 * WALL);
    let step = inner.0 / f64::from(across + 1);
    let mut lines: Vec<(u32, Segment)> = Vec::new();
    for k in 1..=across {
        let x = WALL + step * f64::from(k);
        lines.push((lines.len() as u32, line(at(x, 10.0), at(x, SIZE.y - 10.0))?));
    }
    let rows = [WALL + inner.1 / 3.0, WALL + inner.1 * 2.0 / 3.0];
    for y in rows {
        lines.push((lines.len() as u32, line(at(10.0, y), at(SIZE.x - 10.0, y))?));
    }
    // A ring in the middle of a front and a back cell.
    let cells =
        [at(WALL + step * 0.5, WALL + inner.1 / 6.0), at(SIZE.x - WALL - step * 0.5, SIZE.y - WALL - inner.1 / 6.0)];
    for middle in cells {
        lines.push((lines.len() as u32, circle(middle, RING).remove(0).1));
    }
    let place = level(WALL + height);
    let net = Web { place, lines: &lines, thickness: rib, depth: None, draft: 0.0, extend: true };
    let stiff = web(&mut stage.shapes, &shell, &net)?;
    let added = cut(&stage.shapes, &stiff, &[&shell])?;
    let straight = rib * (f64::from(across) * inner.1 + 2.0 * inner.0) - 2.0 * f64::from(across) * rib * rib;
    let rings = 2.0 * TAU * RING * rib;
    let volume = measure(&stage.shapes, &added)?.volume;
    stage.proof("Volume of the web", volume, "mm³", height * (straight + rings));

    stage.step("Cable notches", "An open line on the front wall and one on the back wall; what lies above it goes.");
    let mut body = stiff;
    let mut lost = Vec::new();
    let mut drawn = Vec::new();
    for (y, middle, wide) in [(WALL / 2.0, SIZE.x * 0.65, notch), (SIZE.y - WALL / 2.0, SIZE.x * 0.3, 12.0)] {
        // Sloping sides and a flat bottom, a little above the top of the wall at both ends.
        let (half, low) = (wide / 2.0, SIZE.z - NOTCH);
        let corners = [
            at(middle - half - 4.0, SIZE.z + 1.0),
            at(middle - half + 2.0, low),
            at(middle + half - 2.0, low),
            at(middle + half + 4.0, SIZE.z + 1.0),
        ];
        let mut outline = Vec::new();
        for (k, two) in corners.windows(2).enumerate() {
            outline.push((k as u32, line(two[0], two[1])?));
        }
        let place = Frame { origin: Vec3::Y * y, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
        let knife = Rib { place, line: &outline, towards: Vec3::Y, sides: [WALL / 2.0; 2], depth: None, extend: false };
        let next = slot(&mut stage.shapes, &body, &knife)?;
        lost.push(cut(&stage.shapes, &body, &[&next])?);
        body = next;
        let lift =
            echoes_kernel::Matrix { x: place.x, y: place.y, z: place.z, origin: place.origin - Vec3::Y * WALL / 2.0 };
        drawn.extend(outline.iter().filter_map(|(_, piece)| piece.moved(&lift)));
        // The trapezoid between the line and the top of the wall.
        let area = (wide - 4.0 + wide + 8.0 - 2.0 * 6.0 / (NOTCH + 1.0)) / 2.0 * NOTCH;
        let gone = measure(&stage.shapes, &lost[lost.len() - 1])?.volume;
        stage.proof(format!("Material cut out of the wall at y = {y}"), gone, "mm³", area * WALL);
    }

    stage.step("Finished", "The box; the web has its own colour, and the cut pieces are shown in front.");
    let walls = cut(&stage.shapes, &body, &[&added])?;
    let ribs = cut(&stage.shapes, &body, &[&walls])?;
    stage.show("Box", Look::Grey, walls)?;
    stage.show("Web", Look::Yellow, ribs)?;
    let ahead = echoes_kernel::Matrix { origin: Vec3::new(0.0, -22.0, 0.0), ..Matrix::IDENTITY };
    let front = echoes_kernel::moved(&mut stage.shapes, &lost[0], &ahead)?;
    stage.show("Cut out of the front wall", Look::Red, front)?;
    let drawn = wires(&mut stage.shapes, &drawn, 1.0)?;
    stage.mark("Lines of the notches", drawn)?;
    Ok(())
}
