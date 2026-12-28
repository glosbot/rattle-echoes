// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A row of solar panels, some of them drawn with their front at the bottom.

use super::front::arrows;
use crate::draw::{at, block, rectangle, rod, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Frame, Result, Shapes, Vec3,
    curve::Segment,
    file::faces::Piece,
    measure,
    surface::{Surface, reverse, stitch_pieces, thicken},
};

pub(super) const EXAMPLE: Example = Example {
    key: "solar",
    name: "Solar panels that were drawn upside down",
    about: "Each panel is one flat surface. The dark cells are built on its front and the metal back behind it. Some \
            panels were drawn with their front facing the ground, so their cells end up underneath until they are \
            turned around.",
    look_at: "The front row is built from the surfaces as drawn: some panels show bare metal, and their red arrows peek \
              out underneath. The back row is the same with those turned around: every panel shows its cells.",
    variants: &["the other side becomes the front"],
    settings: &[
        Setting::count("wrong", "Panels drawn upside down", 2, 1, 4),
        Setting::angle("tilt", "Tilt of the panels", 35.0, 20.0, 55.0),
        Setting::length("cells", "Thickness of the cell layer", 4.0, 2.0, 6.0),
    ],
    build,
};

/// The width and length of a panel, the number of panels in a row, and the thickness of the back.
const WIDE: f64 = 100.0;
const LONG: f64 = 150.0;
const COUNT: u32 = 4;
const BACK: f64 = 6.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let wrong = values.count("wrong")?;
    let tilt = values.angle("tilt")?;
    let cells = values.number("cells")?;
    // The plane of a panel: x along the row, y up the slope.
    let slope = Vec3::new(0.0, tilt.cos(), tilt.sin());
    let normal = Vec3::X.cross(slope);
    let is_wrong = |number: u32| (number * 3 + 1) % COUNT < wrong;

    stage.step("Draw the panels", "Eight flat surfaces on a slope. Some have their front towards the ground.");
    let mut sheets = Vec::new();
    for row in 0..2u32 {
        let mut own = Vec::new();
        for number in 0..COUNT {
            let origin = Vec3::new(f64::from(number) * (WIDE + 14.0), f64::from(row) * 270.0, 90.0);
            let place = Frame::new(origin, normal, Vec3::X).ok_or(Error::argument("no plane"))?;
            let sheet = panel(&mut stage.shapes, place)?;
            own.push((origin, if is_wrong(number) { reverse(&sheet)? } else { sheet }));
        }
        sheets.push(own);
    }

    stage
        .step("Turn the wrong ones around", "In the back row each panel that faces down gets its other side as front.");
    for (number, (_, sheet)) in (0..).zip(&mut sheets[1]) {
        if is_wrong(number) {
            *sheet = reverse(sheet)?;
        }
    }

    stage.step("Build the layers", "Cells on the front of every surface, the metal back on its other side.");
    let mut volume = 0.0;
    for (row, name) in [(0, "As drawn"), (1, "Turned")] {
        let (mut tops, mut backs, mut red, mut frame) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for (number, (origin, sheet)) in (0..).zip(&sheets[row]) {
            let top = thicken(&mut stage.shapes, sheet, cells, false)?;
            let back = reverse(sheet)?;
            let back = thicken(&mut stage.shapes, &back, BACK, false)?;
            volume += measure(&stage.shapes, &top)?.volume;
            tops.push(top);
            backs.push(back);
            let place = *origin + Vec3::X * (WIDE * 0.25) + slope * (LONG * 0.03);
            red.push(arrows(&mut stage.shapes, sheet, &[place], 90.0, 6.0)?);
            frame.push(posts(stage, *origin, slope, normal)?);
            let down = row == 0 && is_wrong(number);
            stage.note(format!("{name} panel {} faces down", number + 1), f64::from(u8::from(down)), "");
        }
        stage.show(format!("{name}: cells"), Look::Blue, together(&tops)?)?;
        stage.show(format!("{name}: backs"), Look::Aluminium, together(&backs)?)?;
        stage.show(format!("{name}: front arrows"), Look::Red, together(&red)?)?;
        stage.show(format!("{name}: posts"), Look::Grey, together(&frame)?)?;
    }
    stage.proof("Volume of all cell layers", volume, "mm³", f64::from(2 * COUNT) * WIDE * LONG * cells);
    Ok(())
}

/// A flat rectangle in a plane, its front along the z of that plane.
fn panel(shapes: &mut Shapes, place: Frame) -> Result<Body> {
    let outline: Vec<Segment> = rectangle(at(0.0, 0.0), at(WIDE, LONG))?.into_iter().map(|(_, side)| side).collect();
    let piece = Piece::outlined(Surface::Plane { frame: place }, &outline, &[])?;
    Ok(stitch_pieces(shapes, &[piece], 1e-6, false)?.bodies.remove(0))
}

/// Two posts and a foot rail under one panel.
fn posts(stage: &mut Stage, origin: Vec3, slope: Vec3, normal: Vec3) -> Result<Body> {
    let shapes = &mut stage.shapes;
    let mut all = Vec::new();
    for up in [0.15, 0.85] {
        let top = origin + Vec3::X * (WIDE / 2.0) + slope * (LONG * up) - normal * (BACK + 1.0);
        all.push(rod(shapes, Vec3::new(top.x, top.y, 6.0), top, 5.0)?);
    }
    let low = Vec3::new(origin.x + WIDE / 2.0 - 8.0, origin.y, 0.0);
    all.push(block(shapes, low, low + Vec3::new(16.0, LONG * slope.y, 6.0))?);
    together(&all)
}
