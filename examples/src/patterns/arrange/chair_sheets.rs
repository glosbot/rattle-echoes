// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A child's chair from plywood sheets: the parts laid out for the router, and the chair put together from them.

use crate::draw::{arc, at, border, level, line, polygon, raise, rectangle, rounded_rectangle};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Frame, Matrix, Result, Vec3,
    area::{Area, cut, join},
    arrange::{Nesting, Part, Plate, arrange, turns_every},
    moved,
    sketch::{self, Border, Corners},
};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "chair_sheets",
    name: "Flat-pack chair on plywood sheets",
    about: "A child's chair of 12 mm plywood: two sides, a seat, two rails, two back boards and eight wedges that hold \
            the tongues. The router cuts them from half sheets of 800 x 600 mm; one sheet is not enough, so a second one \
            is opened. The long sides interlock, one upright and one upside down.",
    look_at: "The sheets lie on the left with their offcuts, the finished chair stands on the right. The sides stand \
              upright or upside down only, so that the grain of the wood runs the same way. Ask for two chairs.",
    variants: &["outlines or boxes packed on a plane or in a box, with a gap"],
    settings: &[
        Setting::count("chairs", "Chairs", 1, 1, 2),
        Setting::length("gap", "Width of the router bit", 8.0, 6.0, 10.0),
        Setting::length("lift", "Height of the cut parts over the offcuts", 14.0, 0.0, 40.0),
    ],
    build,
};

/// Width and depth of a half sheet, and the thickness of the plywood.
const SHEET: Vec3 = Vec3::new(800.0, 600.0, 12.0);
const MARGIN: f64 = 8.0;
/// The inner width of the chair, between its sides.
const INNER: f64 = 280.0;
/// Depth and height of the place of the boards, their height and their number: the two rails under the seat and the two
/// boards of the back.
const BOARDS: [(f64, f64, f64); 4] =
    [(30.0, 200.0, 40.0), (285.0, 200.0, 40.0), (292.0, 360.0, 62.0), (292.0, 440.0, 62.0)];
/// Height of a tongue.
const TONGUE: f64 = 24.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let chairs = values.count("chairs")? as usize;
    let (gap, lift) = (values.number("gap")?, values.number("lift")?);
    let kinds = [
        ("Sides", side()?, 2, vec![0.0, PI]),
        ("Seat", vec![rounded_rectangle(at(0.2, 0.0), at(INNER - 0.2, 280.0), 18.0)?], 1, vec![0.0, PI]),
        ("Rails", board(40.0)?, 2, vec![0.0, PI]),
        ("Back boards", board(62.0)?, 2, vec![0.0, PI]),
        ("Wedges", vec![wedge()?], 8, turns_every(PI / 2.0)?),
    ];
    let outlines = kinds.iter().map(|(_, borders, ..)| area_of(borders)).collect::<Result<Vec<Area>>>()?;
    let parts: Vec<Part> = kinds
        .iter()
        .zip(&outlines)
        .map(|((_, _, count, turns), outline)| Part {
            outline: outline.clone(),
            count: count * chairs,
            turns: turns.clone(),
            mirror: false,
        })
        .collect();

    stage.step("Sheets", "Half sheets of birch plywood, 800 x 600 x 12 mm.");
    let outline = rectangle(at(0.0, 0.0), at(SHEET.x, SHEET.y))?;
    let sheet = raise(&mut stage.shapes, &Frame::WORLD, std::slice::from_ref(&outline), SHEET.z)?;
    stage.before("Whole sheet", sheet)?;

    stage.step(
        "Arrange",
        "The parts get their places with the width of the router bit between them. A further sheet is opened only when a \
         part fits on none of those before.",
    );
    let nesting = Nesting { gap, margin: MARGIN, rounds: 10, tolerance: 0.25, all: true };
    let plates = [Plate { outline: area_of(std::slice::from_ref(&outline))?, count: 3 * chairs }];
    let layout = arrange(&parts, &plates, &nesting)?;
    let mut slots = vec![Vec::new(); layout.plates.len()];
    let beside = |sheet: usize| Matrix { origin: Vec3::X * (sheet as f64 * (SHEET.x + 60.0)), ..Matrix::IDENTITY };
    for (kind, (name, ..)) in kinds.iter().enumerate() {
        let mut bodies = Vec::new();
        for placed in layout.placed.iter().filter(|p| p.part == kind) {
            let borders = placed.borders(&outlines[kind])?;
            let body = raise(&mut stage.shapes, &level(lift), &borders, SHEET.z)?;
            bodies.push(moved(&mut stage.shapes, &body, &beside(placed.plate))?);
            slots[placed.plate].extend(widened(&borders, 2.0)?);
        }
        stage.show(format!("{name}, cut"), Look::Yellow, crate::draw::together(&bodies)?)?;
    }
    stage.note("Sheets opened", layout.plates.len() as f64, "");
    for (number, used) in layout.plates.iter().enumerate() {
        stage.note(format!("Part of sheet {} that becomes chair", number + 1), 100.0 * used.density(), "");
    }

    stage.step("Offcuts", "What is left of every sheet, with the router's slot around each part.");
    let mut rests = Vec::new();
    for (number, slots) in slots.iter().enumerate() {
        let rest = cut(std::slice::from_ref(&outline), slots)?;
        let rest = rest.iter().max_by(|a, b| a.size.total_cmp(&b.size)).ok_or_else(|| Error::broken("no offcut"))?;
        let body = raise(&mut stage.shapes, &Frame::WORLD, &rest.borders, SHEET.z)?;
        rests.push(moved(&mut stage.shapes, &body, &beside(number))?);
    }
    stage.show("Offcuts of the sheets", Look::Wood, crate::draw::together(&rests)?)?;

    stage.step("Chair", "The same outlines stood up: tongues through the slots of the sides, a wedge in each tongue.");
    let first = layout.plates.len() as f64 * (SHEET.x + 60.0) + 260.0;
    for number in 0..chairs {
        let place = Matrix { origin: Vec3::new(first + number as f64 * 460.0, 100.0, 0.0), ..Matrix::IDENTITY };
        for (name, look, body) in chair(stage, kinds.each_ref().map(|(_, borders, ..)| borders.as_slice()))? {
            let body = moved(&mut stage.shapes, &body, &place)?;
            let label = if chairs == 1 { name.to_string() } else { format!("{name}, chair {}", number + 1) };
            stage.show(label, look, body)?;
        }
    }
    Ok(())
}

/// The parts of one chair in their places: x across, y from front to back, z up.
fn chair(stage: &mut Stage, borders: [&[Border]; 5]) -> Result<Vec<(&'static str, Look, Body)>> {
    let [side, seat, rail, back, wedge] = borders;
    let upright = |x: f64| Frame { origin: Vec3::new(x, 0.0, 0.0), x: Vec3::Y, y: Vec3::Z, z: Vec3::X };
    let mut sides = Vec::new();
    for x in [-SHEET.z, INNER] {
        sides.push(raise(&mut stage.shapes, &upright(x), side, SHEET.z)?);
    }
    let seat = raise(&mut stage.shapes, &level(BOARDS[0].1 + 40.0), &moved_to(seat, 0.0, 10.0)?, SHEET.z)?;
    let mut rails = Vec::new();
    let mut backs = Vec::new();
    let mut wedges = Vec::new();
    for (number, (depth, height, _)) in BOARDS.into_iter().enumerate() {
        let across = Frame { origin: Vec3::new(0.0, depth + SHEET.z, height), x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
        let body = raise(&mut stage.shapes, &across, if number < 2 { rail } else { back }, SHEET.z)?;
        if number < 2 {
            rails.push(body)
        } else {
            backs.push(body)
        }
        let tall = BOARDS[number].2;
        for x in [-28.0, INNER + 16.0] {
            let lies = Frame { origin: Vec3::new(x, depth - 24.0, height + (tall - 16.0) / 2.0 + 0.05), ..upright(x) };
            wedges.push(raise(&mut stage.shapes, &lies, wedge, SHEET.z)?);
        }
    }
    Ok(vec![
        ("Sides of the chair", Look::Yellow, crate::draw::together(&sides)?),
        ("Seat of the chair", Look::Yellow, seat),
        ("Rails of the chair", Look::Yellow, crate::draw::together(&rails)?),
        ("Back of the chair", Look::Yellow, crate::draw::together(&backs)?),
        ("Wedges of the chair", Look::Red, crate::draw::together(&wedges)?),
    ])
}

fn moved_to(borders: &[Border], x: f64, y: f64) -> Result<Vec<Border>> {
    let matrix = Matrix { origin: Vec3::new(x, y, 0.0), ..Matrix::IDENTITY };
    let one = |(n, s): &(u32, _)| {
        let s: &echoes_kernel::curve::Segment = s;
        Ok((*n, s.moved(&matrix).ok_or_else(|| Error::broken("a shift keeps shapes"))?))
    };
    borders.iter().map(|b| b.iter().map(one).collect()).collect()
}

/// A side of the chair in its own plane: x is the depth from the front, y the height. An arch between the legs, a window
/// above it, and a slot for every tongue.
fn side() -> Result<Vec<Border>> {
    let outline = border([
        line(at(0.0, 0.0), at(55.0, 0.0))?,
        arc(at(155.0, 0.0), 100.0, PI, 0.0),
        line(at(255.0, 0.0), at(320.0, 0.0))?,
        line(at(320.0, 0.0), at(320.0, 260.0))?,
        line(at(320.0, 260.0), at(335.0, 540.0))?,
        arc(at(307.5, 540.0), 27.5, 0.0, PI),
        line(at(280.0, 540.0), at(265.0, 300.0))?,
        line(at(265.0, 300.0), at(30.0, 300.0))?,
        arc(at(30.0, 270.0), 30.0, PI / 2.0, PI),
        line(at(0.0, 270.0), at(0.0, 0.0))?,
    ]);
    let mut borders = vec![outline, reversed(rounded_rectangle(at(75.0, 122.0), at(245.0, 188.0), 30.0)?)];
    for (depth, height, tall) in BOARDS {
        let low = height + (tall - TONGUE) / 2.0;
        let slot = rectangle(at(depth - 0.2, low - 0.2), at(depth + SHEET.z + 0.2, low + TONGUE + 0.2))?;
        borders.push(reversed(slot));
    }
    Ok(borders)
}

/// A board across the chair, its tongues through both sides, a slot for a wedge in each tongue.
fn board(tall: f64) -> Result<Vec<Border>> {
    let (low, high) = ((tall - TONGUE) / 2.0, (tall + TONGUE) / 2.0);
    let corners = [
        (0.0, 0.0),
        (INNER, 0.0),
        (INNER, low),
        (INNER + 32.0, low),
        (INNER + 32.0, high),
        (INNER, high),
        (INNER, tall),
        (0.0, tall),
        (0.0, high),
        (-32.0, high),
        (-32.0, low),
        (0.0, low),
    ];
    let mut borders = vec![polygon(&corners.map(|(x, y)| at(x, y)))?];
    for x in [-28.2, INNER + 15.8] {
        let slot = rectangle(at(x, (tall - 16.0) / 2.0), at(x + SHEET.z + 0.4, (tall + 16.0) / 2.0))?;
        borders.push(reversed(slot));
    }
    Ok(borders)
}

/// A wedge of 46 mm that rises from 12 to 18 mm, so that it pulls the joint tight.
fn wedge() -> Result<Border> {
    polygon(&[at(0.0, 0.0), at(46.0, 0.0), at(46.0, 12.0), at(0.0, 15.8)])
}

fn reversed(mut border: Border) -> Border {
    border.reverse();
    border.iter_mut().for_each(|(_, s)| *s = s.reversed());
    border
}

fn area_of(borders: &[Border]) -> Result<Area> {
    join(borders)?.into_iter().next().ok_or_else(|| Error::broken("an outline encloses nothing"))
}

/// The borders of an outline moved outward, holes made smaller, with round corners.
fn widened(borders: &[Border], by: f64) -> Result<Vec<Border>> {
    let area = area_of(borders)?;
    let centre = Vec3::new(area.centre.x, area.centre.y, 0.0);
    let flat = sketch::Area { place: Frame::WORLD, borders: area.borders, size: area.size, centre };
    let grown = sketch::offset_areas(&[flat], by, Corners::Round)?;
    Ok(grown.into_iter().flat_map(|a| a.borders).collect())
}
