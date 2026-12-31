// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A flanged joint of an upright pipe, made from a shop drawing in inches with the holes drawn once, as blocks.

use super::dxf_help::{VARIANT, areas, bytes, layer_curves, raised, shifted, show_curves, size};
use super::flange_drawing::{BORE, FACE, HOLE, INCH, PIPE, drawing};
use crate::draw::{at, level, polygon, raise, rod, round_hole, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Matrix, Result, Vec3,
    curve::{Curve, Segment},
    file::dxf::{self, Choice},
    join, measure, moved,
    sketch::Area,
};
use std::f64::consts::{PI, TAU};

/// The thickness of the foot plate, the length of the pipes, the flanges, the raised face and the gasket, in mm.
const FOOT: f64 = 12.0;
const STUB: f64 = 55.0;
const THICK: f64 = 16.0;
const RAISE: f64 = 1.6;
const GASKET: f64 = 3.0;

pub(super) const EXAMPLE: Example = Example {
    key: "flange",
    name: "Pipe flanges from an inch drawing",
    about: "Two flanges, a gasket, bolts and the foot plate of an upright pipe. The draughtsman worked in inches, drew \
            the bolt hole once and placed it around the circle, and placed the anchor slot in rows and columns. The \
            reader turns all of it into millimetres.",
    look_at: "The drawing lies in front of the joint: red holes come from the blocks, blue outlines are cut, green rings are \
              the raised face, pipe and gasket, and the yellow centre lines are left aside. Move the bolts and the gap.",
    variants: &[VARIANT],
    settings: &[
        Setting::count("bolts", "Bolts around the flange", 6, 4, 8),
        Setting::length("rim", "Diameter of the flange in the drawing (times 25.4)", 165.1, 146.0, 178.0),
        Setting::count("rows", "Rows of anchor slots", 2, 2, 3),
        Setting::length("gap", "Parts moved apart", 40.0, 0.0, 55.0),
    ],
    build,
};

/// A nut or a bolt head with six sides around a place.
fn hex(stage: &mut Stage, at_point: Vec3, bottom: f64, high: f64, hole: f64) -> Result<Body> {
    let corner = |k: u32| {
        let angle = TAU * f64::from(k) / 6.0;
        at_point + at(angle.cos(), angle.sin()) * 14.0
    };
    let mut borders = vec![polygon(&(0..6).map(corner).collect::<Vec<_>>())?];
    if hole > 0.0 {
        borders.push(round_hole(at_point, hole));
    }
    raise(&mut stage.shapes, &level(bottom), &borders, high)
}

/// The curves of the layers, each kind in its colour, in front of the joint: the flange left, the foot plate right.
fn show_drawing(stage: &mut Stage, file: &dxf::Document) -> Result<()> {
    let flange = shifted(Vec3::new(-125.0, -235.0, 0.0));
    let foot = shifted(Vec3::new(125.0, -235.0 + 9.0 * INCH, 0.0));
    let groups: [(&str, Look, &[&str], &Matrix); 6] = [
        ("Drawing: flange outline", Look::Blue, &["OUTLINE"], &flange),
        ("Drawing: bolt holes from a block", Look::Red, &["HOLES"], &flange),
        ("Drawing: face, pipe and gasket", Look::Green, &["FACE", "PIPE", "GASKET"], &flange),
        ("Drawing: centre lines, left aside", Look::Yellow, &["CENTRE"], &flange),
        ("Drawing: foot plate", Look::Blue, &["FOOT"], &foot),
        ("Drawing: slots from a block", Look::Red, &["SLOTS"], &foot),
    ];
    for (name, look, layers, place) in groups {
        let mut curves: Vec<Segment> = Vec::new();
        for layer in layers {
            curves.extend(layer_curves(file, layer, 1.0)?);
        }
        show_curves(stage, name, look, &curves, place, 2.0)?;
    }
    Ok(())
}

/// The areas between the circles and outlines of these layers.
fn take(file: &dxf::Document, layers: &[&str]) -> Result<Vec<Area>> {
    areas(file, Choice { layers: Some(layers), ..Choice::default() })
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (bolts, rows) = (values.count("bolts")?, values.count("rows")?);
    let (rim, gap) = (values.number("rim")?, values.number("gap")?);

    stage.step("Draw", "The draughtsman sends one DXF file in inches: flange, pipe, gasket and foot plate.");
    let file = bytes(&drawing(bolts, rim, rows)?)?;
    let read = dxf::read(&file)?;
    let all = take(&read, &["OUTLINE", "HOLES"])?;
    stage.note("Size of the file", file.len() as f64, "bytes");
    let bore = read.measured("bore", &Choice::default())?;
    stage.proof("Bore that the size in the drawing gives", bore, "mm", 2.0 * BORE * INCH);
    show_drawing(stage, &read)?;

    stage.step(
        "Flange",
        format!("The layers OUTLINE and HOLES make a disc of {rim:.1} mm with a bore and {bolts} holes."),
    );
    let exact = PI * (rim * rim / 4.0 - (BORE * INCH).powi(2) - f64::from(bolts) * (HOLE * INCH).powi(2));
    stage.proof("Area of the flange face", size(&all), "mm²", exact);
    let disc = raised(stage, &all, 0.0, THICK)?;
    let face = raised(stage, &take(&read, &["FACE"])?, THICK, RAISE)?;
    let tube = raised(stage, &take(&read, &["PIPE"])?, -STUB, STUB)?;
    let flange = join(&stage.shapes, &[&disc, &face])?;
    let flange = join(&stage.shapes, &[&flange, &tube])?;
    let pipe = PI * (PIPE * PIPE - BORE * BORE) * INCH * INCH * STUB;
    let raised_face = PI * (FACE * FACE - BORE * BORE) * INCH * INCH * RAISE;
    stage.proof(
        "Volume of a flange with its pipe",
        measure(&stage.shapes, &flange)?.volume,
        "mm³",
        exact * THICK + pipe + raised_face,
    );
    let low = FOOT + STUB;
    let shift = |z: f64| Matrix { origin: Vec3::Z * z, ..Matrix::IDENTITY };
    let lower = moved(&mut stage.shapes, &flange, &shift(low))?;
    stage.show("Lower flange", Look::Steel, lower)?;

    stage.step("Gasket", "The ring of the layer GASKET seals between the two raised faces.");
    let seal = low + THICK + RAISE;
    let ring = raised(stage, &take(&read, &["GASKET"])?, seal + gap, GASKET)?;
    stage.show("Gasket", Look::Copper, ring)?;

    stage.step("Upper flange", "The same flange, turned over, closes the joint from above.");
    let top = seal + GASKET + RAISE + THICK + 2.0 * gap;
    let turn = Matrix { x: Vec3::X, y: -Vec3::Y, z: -Vec3::Z, origin: Vec3::Z * top };
    let upper = moved(&mut stage.shapes, &flange, &turn)?;
    stage.show("Upper flange", Look::Aluminium, upper)?;

    stage.step("Foot plate", format!("The layer FOOT with the slot block in 2 columns and {rows} rows."));
    let plate = take(&read, &["FOOT", "SLOTS"])?;
    let back = Matrix { origin: Vec3::Y * (9.0 * INCH), ..Matrix::IDENTITY };
    let foot = raised(stage, &plate, 0.0, FOOT)?;
    let foot = moved(&mut stage.shapes, &foot, &back)?;
    let (w, h, r) = (4.25 * INCH, (1.25 + f64::from(rows)) * INCH, 0.5 * INCH);
    let slot = 0.6 * INCH * 0.5 * INCH + PI * (0.25 * INCH).powi(2);
    let holes = PI * (BORE * INCH).powi(2) + 2.0 * f64::from(rows) * slot;
    stage.proof("Area of the foot plate", size(&plate), "mm²", 4.0 * w * h - (4.0 - PI) * r * r - holes);
    stage.show("Foot plate", Look::Green, foot)?;

    stage.step("Bolts", "Bolts and nuts stand on the places where the file put its holes.");
    let centres: Vec<Vec3> = read
        .curves(&Choice { layers: Some(&["HOLES"]), ..Choice::default() })?
        .into_iter()
        .filter_map(|(_, piece)| match piece.curve {
            Curve::Circle { frame, radius } if (radius - HOLE * INCH).abs() < 1e-3 => Some(frame.origin),
            _ => None,
        })
        .collect();
    stage.proof("Places of bolts that the file holds", centres.len() as f64, "", f64::from(bolts));
    let (mut screws, mut nuts) = (Vec::new(), Vec::new());
    let shank = 0.3125 * INCH;
    for centre in centres {
        let under = low - 14.0;
        let head = top + 1.5 * gap;
        let bar = rod(&mut stage.shapes, centre + Vec3::Z * (under + 1.5 * gap - 3.0), centre + Vec3::Z * head, shank)?;
        let cap = hex(stage, centre, head, 10.0, 0.0)?;
        screws.push(join(&stage.shapes, &[&bar, &cap])?);
        nuts.push(hex(stage, centre, under - gap / 2.0, 14.0, shank)?);
    }
    stage.show("Bolts", Look::Brass, together(&screws)?)?;
    stage.show("Nuts", Look::Brass, together(&nuts)?)?;
    Ok(())
}
