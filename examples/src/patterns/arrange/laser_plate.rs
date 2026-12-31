// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A steel strip for the laser cutter: flanges, gears, brackets and small parts, the small ones inside the large ones.

use crate::draw::{at, circle, level, polygon, raise, rectangle, round_hole, rounded_rectangle};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Error, Frame, Matrix, Result, Vec3,
    area::{Area, cut, join},
    arrange::{Nesting, Part, Plate, arrange, turns_every},
    measure, moved,
    sketch::{self, Border, Corners},
};
use std::f64::consts::{FRAC_PI_2, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "laser_plate",
    name: "Laser-cut plate",
    about: "Flanges, gears, angle brackets, gussets, tabs and washers on one strip of 6 mm steel. The outlines are laid \
            out as they are: the small parts go into the bores of the flanges and into the bays of the brackets. What \
            is left of the strip is shown as the skeleton with a cut slot around every part.",
    look_at: "Look into the bores of the two flanges. Then raise the parts out of the skeleton, change the gap, and \
              switch the quarter turns off: the strip gets longer.",
    variants: &["outlines or boxes packed on a plane or in a box, with a gap"],
    settings: &[
        Setting::length("gap", "Gap between the parts", 5.0, 3.0, 9.0),
        Setting::count("brackets", "Angle brackets", 4, 2, 6),
        Setting::count("washers", "Washers", 8, 4, 12),
        Setting::switch("turns", "Parts may be turned by quarters", true),
        Setting::length("lift", "Height of the cut parts over the skeleton", 14.0, 0.0, 40.0),
    ],
    build,
};

/// Length and width of the strip, its thickness, the distance to its edge and half the width of the cut slot.
const STRIP: Vec3 = Vec3::new(720.0, 330.0, 6.0);
const MARGIN: f64 = 8.0;
const SLOT: f64 = 1.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (gap, lift) = (values.number("gap")?, values.number("lift")?);
    let quarters = if values.is_on("turns")? { turns_every(FRAC_PI_2)? } else { vec![0.0] };
    let kinds = [
        ("Flanges", flange()?, 2),
        ("Gears", gear()?, 2),
        ("Angle brackets", bracket()?, values.count("brackets")? as usize),
        ("Gussets", gusset()?, 6),
        ("Tabs", tab()?, 4),
        ("Washers", vec![circle(at(0.0, 0.0), 14.0), round_hole(at(0.0, 0.0), 6.5)], values.count("washers")? as usize),
    ];
    let outlines = kinds.iter().map(|(_, borders, _)| area_of(borders)).collect::<Result<Vec<Area>>>()?;
    let parts: Vec<Part> = kinds
        .iter()
        .zip(&outlines)
        .map(|((_, _, count), outline)| Part {
            outline: outline.clone(),
            count: *count,
            turns: quarters.clone(),
            mirror: false,
        })
        .collect();

    stage.step("Strip", "A strip of 6 mm steel, 720 x 330 mm. The parts to be cut from it are only outlines yet.");
    let outline = rectangle(at(0.0, 0.0), at(STRIP.x, STRIP.y))?;
    let strip = raise(&mut stage.shapes, &Frame::WORLD, std::slice::from_ref(&outline), STRIP.z)?;
    stage.before("Whole strip", strip)?;

    stage.step(
        "Arrange",
        "Every outline gets a place with the gap to all others and 8 mm to the edge, as far to the left as it goes. Large \
         parts first, so that the small ones fill the holes and bays that are left.",
    );
    let nesting = Nesting { gap, margin: MARGIN, rounds: 12, tolerance: 0.25, all: true };
    let plates = [Plate { outline: area_of(std::slice::from_ref(&outline))?, count: 1 }];
    let layout = arrange(&parts, &plates, &nesting)?;
    let mut slots = Vec::new();
    let mut volume = 0.0;
    for (kind, (name, ..)) in kinds.iter().enumerate() {
        let mut bodies = Vec::new();
        for placed in layout.placed.iter().filter(|p| p.part == kind) {
            let borders = placed.borders(&outlines[kind])?;
            let body = raise(&mut stage.shapes, &level(0.0), &borders, STRIP.z)?;
            volume += measure(&stage.shapes, &body)?.volume;
            let up = Matrix { origin: Vec3::Z * lift, ..Matrix::IDENTITY };
            bodies.push(moved(&mut stage.shapes, &body, &up)?);
            slots.extend(widened(&borders, SLOT)?);
        }
        let look = [Look::Blue, Look::Green, Look::Yellow, Look::Red, Look::White, Look::Brass][kind];
        stage.show(*name, look, crate::draw::together(&bodies)?)?;
    }
    let used = layout.plates[0];
    stage.proof("Volume of the cut parts", volume, "mm³", used.used * STRIP.z);
    stage.note("Length of the strip that is used", used.length, "mm");
    stage.note("Part of that length filled by parts", 100.0 * used.used / (used.length * STRIP.y), "");
    stage.note("Parts laid out", layout.placed.len() as f64, "");

    stage.step(
        "Skeleton",
        "The laser leaves a slot of 1 mm around every part. What still hangs together is the skeleton.",
    );
    let rest = cut(std::slice::from_ref(&outline), &slots)?;
    let skeleton = rest.iter().max_by(|a, b| a.size.total_cmp(&b.size)).ok_or_else(|| Error::broken("no skeleton"))?;
    let skeleton = raise(&mut stage.shapes, &Frame::WORLD, &skeleton.borders, STRIP.z)?;
    stage.show("Skeleton of the strip", Look::Steel, skeleton)
}

fn area_of(borders: &[Border]) -> Result<Area> {
    join(borders)?.pop().ok_or_else(|| Error::broken("an outline encloses nothing"))
}

/// The borders of an outline moved outward, holes made smaller, with round corners.
fn widened(borders: &[Border], by: f64) -> Result<Vec<Border>> {
    let area = area_of(borders)?;
    let centre = Vec3::new(area.centre.x, area.centre.y, 0.0);
    let flat = sketch::Area { place: Frame::WORLD, borders: area.borders, size: area.size, centre };
    let grown = sketch::offset_areas(&[flat], by, Corners::Round)?;
    Ok(grown.into_iter().flat_map(|a| a.borders).collect())
}

/// A ring with a wide bore and six screw holes.
fn flange() -> Result<Vec<Border>> {
    let mut borders = vec![circle(at(0.0, 0.0), 92.0), round_hole(at(0.0, 0.0), 58.0)];
    borders.extend((0..6).map(|k| {
        let angle = f64::from(k) * TAU / 6.0;
        round_hole(at(75.0 * angle.cos(), 75.0 * angle.sin()), 6.0)
    }));
    Ok(borders)
}

/// A wheel of 18 teeth with a bore and four holes to make it lighter.
fn gear() -> Result<Vec<Border>> {
    let teeth = 18;
    let corners: Vec<Vec3> = (0..teeth * 4)
        .map(|k| {
            let angle = (f64::from(k) - 0.5) * TAU / f64::from(teeth * 4);
            let radius = [46.0, 46.0, 39.0, 39.0][(k % 4) as usize];
            at(radius * angle.cos(), radius * angle.sin())
        })
        .collect();
    let mut borders = vec![polygon(&corners)?, round_hole(at(0.0, 0.0), 8.0)];
    borders.extend([(22.0, 0.0), (0.0, 22.0), (-22.0, 0.0), (0.0, -22.0)].map(|(x, y)| round_hole(at(x, y), 8.5)));
    Ok(borders)
}

fn bracket() -> Result<Vec<Border>> {
    let corners = [(0.0, 0.0), (95.0, 0.0), (95.0, 30.0), (30.0, 30.0), (30.0, 95.0), (0.0, 95.0)];
    let mut borders = vec![polygon(&corners.map(|(x, y)| at(x, y)))?];
    borders.extend([(15.0, 15.0), (75.0, 15.0), (15.0, 75.0)].map(|(x, y)| round_hole(at(x, y), 5.5)));
    Ok(borders)
}

fn gusset() -> Result<Vec<Border>> {
    let corners = [at(0.0, 0.0), at(52.0, 0.0), at(52.0, 8.0), at(8.0, 52.0), at(0.0, 52.0)];
    Ok(vec![polygon(&corners)?, round_hole(at(17.0, 17.0), 7.0)])
}

fn tab() -> Result<Vec<Border>> {
    let outline = rounded_rectangle(at(0.0, 0.0), at(52.0, 20.0), 9.0)?;
    Ok(vec![outline, round_hole(at(12.0, 10.0), 4.0), round_hole(at(40.0, 10.0), 4.0)])
}
