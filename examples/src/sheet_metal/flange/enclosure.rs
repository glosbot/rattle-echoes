// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A case for electronics: a base and a lid, each one flat sheet with four flanges and closed corners.

use crate::draw::{at, block, rectangle, rod, round_hole, rounded_rectangle, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::sheet_metal::{Corner, CornerRelief, Flange, Rule, Sheet};
use echoes_kernel::{Body, Frame, Matrix, Result, Vec2, Vec3, examine, moved};

pub(super) const EXAMPLE: Example = Example {
    key: "enclosure",
    name: "Electronics enclosure",
    about: "A case for a circuit board made of two sheets. Each starts as a flat outline with vent slots, and one step \
            turns up all four walls, shortens them at the corners and closes the corners. The plugs go through openings \
            that are cut in one of the walls.",
    look_at: "The lid floats above the base so that you can look in. Switch the corners from walls that meet to walls that \
              overlap, change the cut at the corners, and compare the flat pattern that lies beside the case.",
    variants: &["flat sheet from an outline", "at an edge, with angle, height, relief and corner"],
    settings: &[
        Setting::length("height", "Height of the walls", 32.0, 22.0, 45.0),
        Setting::choice("corner", "Corners of the walls", &["overlap", "meet"]),
        Setting::choice("relief", "Cut at the corners of the floor", &["none", "round", "square"]),
        Setting::length("thickness", "Thickness of the sheet", 1.5, 1.0, 2.0),
        Setting::length("lift", "Lift of the lid", 55.0, 0.0, 80.0),
    ],
    build,
};

/// Length and width of the case over its outer faces.
const L: f64 = 150.0;
const W: f64 = 96.0;
/// Depth of the flanges of the lid.
const RIM: f64 = 10.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (t, height) = (values.number("thickness")?, values.number("height")?);
    let rule = Rule::new(t);
    let corner = match values.choice("corner")? {
        "meet" => Corner::Meet { gap: 0.5 },
        _ => Corner::Overlap { gap: 0.3, share: 1.0 },
    };
    let relief = match values.choice("relief")? {
        "round" => CornerRelief::Round(3.0 * t),
        "square" => CornerRelief::Square(3.0 * t),
        _ => CornerRelief::Plain,
    };

    stage.step("Outline", "A flat sheet of 150 x 96 mm with two rows of vent slots, cut out in one go.");
    let mut outline = vec![rectangle(at(0.0, 0.0), at(L, W))?];
    for row in [30.0, 58.0] {
        for slot in 0..7 {
            let x = 24.0 + 15.0 * f64::from(slot);
            outline.push(rounded_rectangle(at(x, row), at(x + 5.0, row + 18.0), 2.4)?);
        }
    }
    outline.iter_mut().skip(1).for_each(|hole| reverse(hole));
    let flat = Sheet::flat(&rule, &Frame::WORLD, &outline)?;

    stage.step("Four walls", "One flange step at all four edges: a quarter turn up, the corners closed.");
    let mut case = flat.flanges(&flat.edges()?[..4], &Flange::new(height), Some(corner), relief)?;

    stage.step("Openings", "Holes for a power plug, a data plug and two lights in the front wall.");
    let mut openings = Vec::new();
    for (x, wide, high) in [(26.0, 24.0, 12.0), (60.0, 16.0, 9.0)] {
        let p = flat_of(&case, Vec3::new(x + wide / 2.0, 0.0, 14.0))?;
        openings.push(rounded_rectangle(
            at(p.x - wide / 2.0, p.y - high / 2.0),
            at(p.x + wide / 2.0, p.y + high / 2.0),
            2.0,
        )?);
    }
    for x in [108.0, 122.0] {
        openings.push(round_hole(at2(flat_of(&case, Vec3::new(x, 0.0, 14.0))?), 2.5));
    }
    case = case.cut(&openings)?;
    let body = case.body(&mut stage.shapes)?;
    stage.show("Base", Look::Steel, body.clone())?;

    // Without cuts at the corners the folded sheet differs from the flat one only by what the bends stretch
    if relief == CornerRelief::Plain {
        let flat_body = case.flat_body(&mut stage.shapes)?;
        let (flat, folded) = (volume(stage, &flat_body)?, volume(stage, &body)?);
        // Each bend is shortened by the setback of 2 t and half a gap of t at both of its ends
        let bends = 2.0 * (L + W) - 8.0 * 2.5 * t;
        let more = bends * std::f64::consts::FRAC_PI_2 * t * t * (0.5 - 0.44);
        stage.proof("Volume of the folded base", folded, "mm³", flat + more);
    }

    stage.step("Flat pattern", "What the laser cuts out of the sheet before it is bent, beside the case.");
    let pattern = case.flat_body(&mut stage.shapes)?;
    let aside = Matrix { origin: Vec3::new(0.0, -(W + 2.0 * height + 25.0), 0.0), ..Matrix::IDENTITY };
    let pattern = moved(&mut stage.shapes, &pattern, &aside)?;
    stage.show("Flat pattern of the base", Look::Grey, pattern)?;

    stage.step("Board", "A circuit board on four spacers, with a few parts on it.");
    board(stage, t)?;

    stage.step("Lid", "A second sheet, a little wider than the base, with four short flanges down.");
    lid(stage, &rule, height, values.number("lift")?)
}

/// The borders of a hole run the other way round than the outline.
fn reverse(hole: &mut [(u32, echoes_kernel::curve::Segment)]) {
    hole.reverse();
    hole.iter_mut().for_each(|(_, piece)| *piece = piece.reversed());
}

fn at2(p: Vec2) -> Vec3 {
    at(p.x, p.y)
}

/// Where a point on the outer face of a wall lies in the flat pattern.
fn flat_of(sheet: &Sheet, point: Vec3) -> Result<Vec2> {
    Ok(sheet.flat_point(point)?.0)
}

fn volume(stage: &Stage, body: &Body) -> Result<f64> {
    Ok(examine(&stage.shapes, body)?.1?.volume)
}

fn board(stage: &mut Stage, t: f64) -> Result<()> {
    let floor = t + 6.0;
    let mut spacers = Vec::new();
    for (x, y) in [(20.0, 20.0), (130.0, 20.0), (20.0, 76.0), (130.0, 76.0)] {
        spacers.push(rod(&mut stage.shapes, Vec3::new(x, y, t), Vec3::new(x, y, floor), 3.5)?);
    }
    let spacers = together(&spacers)?;
    stage.show("Spacers", Look::Brass, spacers)?;
    let board = block(&mut stage.shapes, Vec3::new(14.0, 14.0, floor), Vec3::new(136.0, 82.0, floor + 1.6))?;
    stage.show("Circuit board", Look::Green, board)?;
    let top = floor + 1.6;
    let mut chips = Vec::new();
    for (x, y, wide, deep) in [(30.0, 30.0, 24.0, 24.0), (66.0, 46.0, 16.0, 16.0), (96.0, 26.0, 28.0, 10.0)] {
        chips.push(block(&mut stage.shapes, Vec3::new(x, y, top), Vec3::new(x + wide, y + deep, top + 4.0))?);
    }
    let chips = together(&chips)?;
    stage.show("Chips", Look::Black, chips)?;
    let mut posts = Vec::new();
    for x in [98.0, 110.0, 122.0] {
        posts.push(rod(&mut stage.shapes, Vec3::new(x, 60.0, top), Vec3::new(x, 60.0, top + 10.0), 4.5)?);
    }
    let posts = together(&posts)?;
    stage.show("Capacitors", Look::Aluminium, posts)
}

fn lid(stage: &mut Stage, rule: &Rule, height: f64, lift: f64) -> Result<()> {
    let out = rule.thickness + 0.3;
    // Its underside is the inner side, a little above the top of the walls
    let place = Frame { origin: Vec3::Z * (height + 0.2 + lift), ..Frame::WORLD };
    let mut outline = vec![rectangle(at(-out, -out), at(L + out, W + out))?];
    for slot in 0..9 {
        let x = 36.0 + 9.0 * f64::from(slot);
        let mut hole = rounded_rectangle(at(x, 26.0), at(x + 3.5, 70.0), 1.7)?;
        reverse(&mut hole);
        outline.push(hole);
    }
    let flat = Sheet::flat(rule, &place, &outline)?;
    let flange = Flange { angle: -std::f64::consts::FRAC_PI_2, ..Flange::new(RIM) };
    let lid = flat.flanges(&flat.edges()?[..4], &flange, Some(Corner::Meet { gap: 0.5 }), CornerRelief::Plain)?;
    let body = lid.body(&mut stage.shapes)?;
    stage.show("Lid", Look::Blue, body)
}
