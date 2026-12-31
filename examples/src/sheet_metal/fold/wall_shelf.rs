// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A wall shelf made from two sheets that are joined by a bend, with notches and marks for the press brake.

use super::beside::Beside;
use crate::draw::{at, block, rectangle, round_hole};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Frame, Result, Vec2, Vec3, measure,
    sheet_metal::{Fold, FoldLine, Mark, Rule, Sheet},
};
use std::f64::consts::{FRAC_PI_2, PI};

pub(super) const EXAMPLE: Example = Example {
    key: "wall_shelf",
    name: "Wall shelf from two sheets",
    about: "A shelf board and a back plate, drawn as two separate sheets, are joined into one bent part with a front lip. The \
            flat pattern gets V notches at the ends of its bend lines and engraved marks, so that it can be laid into a press \
            brake.",
    look_at: "Switch on the two separate sheets to see what there was before. Move the gap between them: they are trimmed or \
              stretched to meet in the bend, and the shelf stays the same. Choose how the bend lines are marked.",
    variants: &[
        "bend along a line",
        "join two sheets by a bend; marks for a press brake",
        "flat pattern with bend lines",
    ],
    settings: &[
        Setting::length("depth", "Depth of the board before the lip is bent", 110.0, 80.0, 150.0),
        Setting::length("height", "Height of the back plate", 90.0, 60.0, 120.0),
        Setting::length("gap", "Gap between the two sheets before joining", 24.0, 8.0, 40.0),
        Setting::choice("marks", "Marks on the flat pattern", &["ends of the lines", "lines across", "whole lines"]),
        Setting::length("notch", "Depth of the notches", 3.0, 1.5, 5.0),
    ],
    build,
};

const T: f64 = 2.0;
const R: f64 = 3.0;
const WIDTH: f64 = 180.0;
const LIP: f64 = 14.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (depth, height) = (values.number("depth")?, values.number("height")?);
    let (gap, notch) = (values.number("gap")?, values.number("notch")?);
    let rule = Rule { radius: R, ..Rule::new(T) };

    stage.step("Two sheets", "A board lying flat and a plate standing a little behind and above it.");
    // The wall is at x = 0 and the front of the shelf at its depth
    let flat = Frame { origin: Vec3::new(depth, WIDTH, 0.0), x: -Vec3::X, y: -Vec3::Y, z: Vec3::Z };
    let board = Sheet::flat(&rule, &flat, &[rectangle(at(0.0, 0.0), at(depth - gap, WIDTH))?])?;
    // The plate stands upright: its underside is its front, one thickness from the wall
    let upright = Frame { origin: Vec3::new(T, WIDTH, gap), x: -Vec3::Y, y: Vec3::Z, z: -Vec3::X };
    let plate = Sheet::flat(&rule, &upright, &[rectangle(at(0.0, 0.0), at(WIDTH, height - gap))?])?;
    for (name, sheet) in [("Board before", &board), ("Plate before", &plate)] {
        let body = sheet.body(&mut stage.shapes)?;
        stage.before(name, body)?;
    }

    stage.step("Join", "Board and plate are trimmed or stretched in their planes until a bend of 3 mm radius fits.");
    let a = board.edge_near(Vec3::new(gap, WIDTH / 2.0, T / 2.0))?;
    let b = plate.edge_near(Vec3::new(T / 2.0, WIDTH / 2.0, gap))?;
    let joined = board.joined_by_bend(&a, &plate, &b, None)?;

    stage.step("Front lip", "A lip of 14 mm is bent up along a line near the front edge.");
    let w = rule.width(FRAC_PI_2, R)?;
    let fold = Fold {
        panel: 0,
        at: Vec2::new(LIP + w, 0.0),
        along: Vec2::new(0.0, 1.0),
        angle: FRAC_PI_2,
        radius: None,
        line: FoldLine::Start,
    };
    let shelf = joined.fold(&fold)?;

    stage.step(
        "Screw holes and notches",
        "Two holes in the back plate for screws, and a notch at every end of a bend line.",
    );
    let mut holes = Vec::new();
    for y in [25.0, WIDTH - 25.0] {
        let (flat, _) = shelf.flat_point(Vec3::new(0.0, y, height - 14.0))?;
        holes.push(round_hole(at(flat.x, flat.y), 3.5));
    }
    let holed = shelf.cut(&holes)?;
    let part = holed.notched(3.0, notch)?;
    let body = part.body(&mut stage.shapes)?;
    stage.show("Shelf", Look::Steel, body.clone())?;

    let pattern = part.flat_pattern()?;
    // The back plate ends at the height, its outer side at the depth; both bends replace the sharp corners
    let s = R + T;
    let straight = LIP + (depth - s - LIP - w) + (height - s);
    let bow = FRAC_PI_2 / 2.0 * ((R + T).powi(2) - R * R);
    let holes_area = 2.0 * PI * 3.5 * 3.5;
    // Four notches as triangles 3 mm wide
    let notches = 4.0 * 3.0 * notch / 2.0;
    let area = (straight + 2.0 * w) * WIDTH - holes_area - notches;
    stage.proof("Area of the flat pattern", pattern.area, "mm²", area);
    let full = WIDTH * (T * straight + 2.0 * bow) - holes_area * T;
    // A notch at the end of a bend takes the same share of the bend as of the flat strip
    let gone = 4.0 * 3.0 * notch / 2.0 * (bow / w);
    stage.proof("Volume of the shelf", measure(&stage.shapes, &body)?.volume, "mm³", full - gone);

    stage.step("Books", "A few books show which way up the shelf hangs.");
    let mut y = 22.0;
    let books = [
        (Look::Blue, 16.0, 70.0),
        (Look::Red, 22.0, 62.0),
        (Look::Green, 12.0, 66.0),
        (Look::Yellow, 18.0, 55.0),
        (Look::Wood, 24.0, 58.0),
        (Look::White, 14.0, 68.0),
        (Look::Black, 20.0, 50.0),
    ];
    for (number, (look, thick, tall)) in books.into_iter().enumerate() {
        let low = Vec3::new(T + 4.0, y, T + 0.05);
        let book = block(&mut stage.shapes, low, Vec3::new(depth - 34.0, y + thick, T + f64::min(tall, height - 6.0)))?;
        stage.show(format!("Book {}", number + 1), look, book)?;
        y += thick + 0.8;
    }

    stage.step("Marks for the press brake", "The flat pattern with its notches, and the marks on the two bend lines.");
    let across = Vec3::X * -(depth + height + 30.0);
    let beside = Beside::show(stage, &part, across, "Flat pattern")?;
    let kind = match values.choice("marks")? {
        "ends of the lines" => Mark::Ends(18.0),
        "lines across" => Mark::Across(12.0),
        _ => Mark::Whole,
    };
    let marks: Vec<_> = pattern.marks(kind)?.into_iter().flatten().collect();
    beside.wires(stage, "Marks", Look::Red, &marks)?;
    Ok(())
}
