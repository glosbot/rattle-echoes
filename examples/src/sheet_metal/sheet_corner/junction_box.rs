// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A junction box folded from one sheet, with its corners left open, brought together or overlapped.

use crate::draw::{at, block, rectangle, rod, round_hole};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Frame, Matrix, Result, Vec3, measure, moved,
    sheet_metal::{Corner, CornerRelief, Flange, Rule, Sheet},
};
use std::f64::consts::FRAC_1_SQRT_2;

pub(super) const EXAMPLE: Example = Example {
    key: "junction_box",
    name: "Junction box with closed corners",
    about: "A box for terminals folded from one sheet: four walls are bent up at once, and at each corner the two walls are \
            left open, brought together with a gap, or laid one over the other. A lid with round corners lies beside it.",
    look_at: "Choose what happens at the corners and look at them closely: open, meeting or overlapping. Move the gap, and \
              change the relief that is cut out of the floor where two bends would run into each other.",
    variants: &["close or overlap a corner", "round and bevel corners of the sheet"],
    settings: &[
        Setting::choice("corner", "Corners of the walls", &["overlap", "meet", "open"]),
        Setting::length("gap", "Gap at the corners", 1.5, 0.6, 3.0),
        Setting::choice("relief", "Relief in the corners of the floor", &["round", "square", "plain"]),
        Setting::length("height", "Height of the walls", 30.0, 20.0, 45.0),
        Setting::length("round", "Radius of the lid corners", 8.0, 3.0, 14.0),
    ],
    build,
};

const T: f64 = 1.5;
const R: f64 = 2.0;
const LENGTH: f64 = 100.0;
const WIDTH: f64 = 70.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (gap, height) = (values.number("gap")?, values.number("height")?);
    let rule = Rule { radius: R, gap, ..Rule::new(T) };
    let relief = match values.choice("relief")? {
        "round" => CornerRelief::Round(5.0),
        "square" => CornerRelief::Square(4.0),
        _ => CornerRelief::Plain,
    };
    let corner = match values.choice("corner")? {
        "overlap" => Some(Corner::Overlap { gap, share: 1.0 }),
        "meet" => Some(Corner::Meet { gap }),
        _ => None,
    };

    stage.step("Floor", "A plate of 1.5 mm that becomes the floor of the box.");
    let floor = Sheet::flat(&rule, &Frame::WORLD, &[rectangle(at(0.0, 0.0), at(LENGTH, WIDTH))?])?;
    let edges = floor.edges()?;
    let flange = Flange::new(height);

    stage.step("Walls", "Four walls are bent up at once. Where two bends meet, a relief is cut out of the floor.");
    let open = floor.flanges(&edges, &flange, None, relief)?;
    let open_body = open.body(&mut stage.shapes)?;
    stage.before("Box with open corners", open_body.clone())?;

    stage.step(
        "Corners",
        "The sides of neighbouring walls are moved to their common corner: open, meeting or overlapping.",
    );
    let closed = floor.flanges(&edges, &flange, corner, relief)?;
    stage.step("Cable holes", "Two holes for cable glands through the end walls, cut in the flat sheet.");
    let mut holes = Vec::new();
    for (x, y) in [(0.0, 22.0), (LENGTH, 48.0)] {
        let (flat, _) = closed.flat_point(Vec3::new(x, y, height / 2.0 + 2.0))?;
        holes.push(round_hole(at(flat.x, flat.y), 6.0));
    }
    let box_sheet = closed.cut(&holes)?;
    let body = box_sheet.body(&mut stage.shapes)?;
    stage.show("Box", Look::Steel, body.clone())?;
    if corner.is_some() {
        // The two holes aside, the box has more than the open one only at its corners
        let holes = 2.0 * std::f64::consts::PI * 36.0 * T;
        let added = measure(&stage.shapes, &body)?.volume + holes - measure(&stage.shapes, &open_body)?.volume;
        // Each leg grows by so much beside the corner; the bends keep their ends
        let leg = height - (R + T);
        let c = gap / 2.0;
        let more = match values.choice("corner")? {
            "meet" => 2.0 * (R + c - gap * FRAC_1_SQRT_2),
            _ => (R + T + c) + (R + c - gap),
        };
        stage.proof("Material added at the four corners", added, "mm³", 4.0 * more * leg * T);
    }

    stage.step("Fittings", "A terminal strip on the floor and a cable gland in each hole.");
    let strip = block(&mut stage.shapes, Vec3::new(25.0, 27.0, T + 0.05), Vec3::new(75.0, 43.0, T + 7.0))?;
    stage.show("Terminal strip", Look::White, strip)?;
    for i in 0..5 {
        let x = 30.0 + 10.0 * f64::from(i);
        let screw = rod(&mut stage.shapes, Vec3::new(x, 35.0, T + 7.05), Vec3::new(x, 35.0, T + 9.5), 2.5)?;
        stage.show(format!("Screw {}", i + 1), Look::Brass, screw)?;
    }
    let z = height / 2.0 + 2.0;
    for (name, x, y, out) in [("Gland left", 0.0, 22.0, -1.0), ("Gland right", LENGTH, 48.0, 1.0)] {
        let from = Vec3::new(x + out * 0.05, y, z);
        let gland = rod(&mut stage.shapes, from, from + Vec3::X * (out * 9.0), 8.0)?;
        stage.show(name, Look::Black, gland)?;
    }

    stage.step("Lid", "A lid with four round corners and screw holes waits beside the box.");
    let round = values.number("round")?;
    let lid = Sheet::flat(&rule, &Frame::WORLD, &[rectangle(at(0.0, 0.0), at(LENGTH, WIDTH))?])?;
    let lid = lid.round_corners(&lid.corners()?, round)?;
    let mut screws = Vec::new();
    for x in [8.0, LENGTH - 8.0] {
        for y in [8.0, WIDTH - 8.0] {
            screws.push(round_hole(at(x, y), 2.2));
        }
    }
    let lid = lid.cut(&screws)?;
    let pattern = lid.flat_pattern()?;
    let pi = std::f64::consts::PI;
    let area = LENGTH * WIDTH - (4.0 - pi) * round * round - 4.0 * pi * 2.2 * 2.2;
    stage.proof("Area of the lid", pattern.area, "mm²", area);
    let body = lid.body(&mut stage.shapes)?;
    let aside = Matrix { origin: Vec3::new(0.0, -(WIDTH + 25.0), 0.0), ..Matrix::IDENTITY };
    let body = moved(&mut stage.shapes, &body, &aside)?;
    stage.show("Lid", Look::Blue, body)?;
    Ok(())
}
