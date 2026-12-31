// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A clock dial from somebody else's DXF file: drawn in inches, with blocks in blocks that are turned and scaled, layers
//! with colours and depths, a filled star and words. The file is read and the clock is made from it.

use super::clock_file::{DIAL, STROKES, drawing};
use super::sheet::{Sheet, look_of, show_at, standing};
use super::words::{font, words};
use crate::draw::{level, raise, rod, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Frame, Matrix, Result, Vec2, Vec3, cut,
    file::dxf::{self, Choice, Colour, Document, Entity, Insert, LayerStyle, Shape, Text, Units},
    measure,
};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "clock_dial",
    name: "Clock dial from a sign maker's file",
    about: "A wall clock cut from a drawing that came from another program. The file counts in inches. Its roman numbers \
            are blocks made of blocks, the minute marks are turned copies, one hand block is stretched into both hands, \
            the star is a filled area, and every entity has a depth.",
    look_at: "The clock on the left is made from the file alone; the sheet on the right shows the blocks that the file \
              holds, each once. Change the time, or cut the numbers into the dial instead of raising them.",
    variants: &["read"],
    settings: &[
        Setting::count("hour", "Hour", 10, 1, 12),
        Setting::count("minute", "Minute", 8, 0, 59),
        Setting::switch("sunk", "Numbers cut into the dial", false),
        Setting::length("size", "Size relative to the drawing", 1.0, 0.8, 1.25),
    ],
    build,
};

/// The bodies of the areas of a layer, raised from a level by the depth that the file gives to the layer.
fn layer(stage: &mut Stage, read: &Document, name: &str, size: f64, low: impl Fn(f64) -> f64) -> Result<Vec<Body>> {
    let placed = read.placed()?;
    let deep = placed.iter().filter(|e| e.layer == name).map(|e| e.thickness).fold(0.0, f64::max);
    let layers = [name];
    let choice = Choice { layers: Some(&layers), hatches: true, scale: size, ..Choice::default() };
    let areas = read.sketch(&choice)?.filled()?;
    areas.iter().map(|area| raise(&mut stage.shapes, &level(low(deep)), &area.borders, deep)).collect()
}

fn volume(stage: &Stage, bodies: &[Body]) -> Result<f64> {
    bodies.iter().try_fold(0.0, |sum, body| Ok(sum + measure(&stage.shapes, body)?.volume))
}

/// The shoelace sum of a closed line with straight sides.
fn shoelace(corners: &[(f64, f64)]) -> f64 {
    let next = corners.iter().cycle().skip(1);
    corners.iter().zip(next).map(|(a, b)| (a.0 * b.1 - a.1 * b.0) / 2.0).sum::<f64>().abs()
}

fn colour(read: &Document, name: &str) -> Result<Colour> {
    read.layer(name).map(|layer| layer.colour).ok_or_else(|| Error::broken("a layer is missing"))
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (hour, minute) = (values.count("hour")?, values.count("minute")?);
    let (sunk, size) = (values.is_on("sunk")?, values.number("size")?);
    let front = standing(Vec3::ZERO);

    stage.step("The file", "A DXF file in inches: seven layers, blocks in blocks, a filled star and a line of words.");
    let text = drawing(hour, minute);
    stage.note("Size of the file", text.len() as f64, "bytes");

    stage.step("Read", "The file is read: everything is converted to millimetres and the blocks stay blocks.");
    let read = dxf::read(text.as_bytes())?;
    if read.units != Units::Inches {
        return Err(Error::broken("the file counts in inches"));
    }
    stage.proof("Blocks in the file", read.blocks.len() as f64, "", 18.0);
    stage.proof("Things left out", read.left_out.iter().map(|l| l.count).sum::<usize>() as f64, "", 0.0);
    let strokes = read.placed()?.iter().filter(|e| e.layer == "NUMBERS").count();
    stage.proof("Strokes of the numbers", strokes as f64, "", 28.0);

    // Millimetres in one inch of the drawing, at the size that is asked for. Depths are not stretched.
    let inch = 25.4 * size;
    let top = 0.25 * 25.4;
    stage.step("Dial", "The two circles of the layer DIAL give the plate with the hole for the arbor.");
    let dial = layer(stage, &read, "DIAL", size, |_| 0.0)?;
    let [dial] = &dial[..] else { return Err(Error::broken("one plate")) };
    let ring = PI * (DIAL * DIAL - 0.14 * 0.14) * inch * inch;
    stage.proof("Volume of the dial", measure(&stage.shapes, dial)?.volume, "mm³", ring * top);

    stage.step("Numbers", "Each roman number is a block of the strokes I, V and X, placed and turned around the dial.");
    let deep = 0.1 * 25.4;
    let numbers = layer(stage, &read, "NUMBERS", size, |_| if sunk { top - deep } else { top - 0.05 })?;
    let [i, v, x] = STROKES.map(|(_, _, corners)| shoelace(corners) * inch * inch);
    stage.proof("Volume of the numbers", volume(stage, &numbers)?, "mm³", (20.0 * i + 4.0 * v + 4.0 * x) * deep);
    if sunk {
        let tools: Vec<&Body> = numbers.iter().collect();
        let carved = cut(&stage.shapes, dial, &tools)?;
        show_at(stage, "Dial with sunk numbers", Look::White, carved, &front)?;
    } else {
        show_at(stage, "Dial", Look::White, dial.clone(), &front)?;
        show_at(stage, "Roman numbers", look_of(colour(&read, "NUMBERS")?), together(&numbers)?, &front)?;
    }

    stage.step("Minute marks", "Twelve turned copies of a block that itself holds five copies of one mark.");
    let ticks = layer(stage, &read, "MINUTES", size, |_| top - 0.05)?;
    stage.proof("Marks around the dial", ticks.len() as f64, "", 60.0);
    show_at(stage, "Minute marks", look_of(colour(&read, "MINUTES")?), together(&ticks)?, &front)?;

    stage.step("Star and words", "The filled area of the file with its hole, and its line of words.");
    let star = layer(stage, &read, "STAR", size, |_| top - 0.05)?;
    show_at(stage, "Star", look_of(colour(&read, "STAR")?), together(&star)?, &front)?;
    let said = read.entities.iter().find_map(|entity| match &entity.shape {
        Shape::Text(text) => Some(text.clone()),
        _ => None,
    });
    let mut said = said.ok_or_else(|| Error::broken("the file has a line of words"))?;
    said.place.origin = said.place.origin * size;
    said.height *= size;
    let motto = words(stage, &said, &font()?)?;
    let raised = Matrix { origin: front.origin + front.z * top, ..front };
    show_at(stage, "Motto", look_of(colour(&read, "WORDS")?), motto, &raised)?;

    stage.step("Hands", format!("One hand block, stretched into two: it is {hour} o'clock and {minute} minutes."));
    let low = top + deep + 0.5;
    let hour_hand = layer(stage, &read, "HOURHAND", size, |_| low)?;
    let minute_hand = layer(stage, &read, "MINUTEHAND", size, |_| low + 2.0)?;
    // Stretched by 1.5 and 0.72, against 1 and 1.2, the areas are in this ratio.
    let ratio = volume(stage, &hour_hand)? / volume(stage, &minute_hand)?;
    stage.proof("Hour hand against minute hand", ratio, "", 1.5 * 0.72 / 1.2);
    show_at(stage, "Hour hand", Look::Black, together(&hour_hand)?, &front)?;
    show_at(stage, "Minute hand", Look::Black, together(&minute_hand)?, &front)?;
    let pin = rod(&mut stage.shapes, Vec3::Z * -4.0, Vec3::Z * (low + 5.0), 0.12 * inch)?;
    show_at(stage, "Arbor", Look::Brass, pin, &front)?;

    stage.step("Blocks of the file", "Each block that the drawing is built from, once, on a sheet beside the clock.");
    library(stage, &read, &standing(Vec3::new(DIAL * inch + 25.0, 0.0, 0.0)))
}

/// The blocks that the file holds, each placed once: the strokes in a row, the numbers made of them below, then the mark
/// and the hand.
fn library(stage: &mut Stage, read: &Document, place: &Matrix) -> Result<()> {
    let mut entities = Vec::new();
    let mut put = |name: &str, x: f64, y: f64, scale: f64| {
        let mut insert = Insert::new(name, Frame { origin: Vec3::new(x, y, 0.0) * 25.4, ..Frame::WORLD });
        insert.scale = Vec3::new(scale, scale, 1.0);
        entities.push(Entity::new("SHEET", Shape::Insert(insert)));
    };
    for (k, name) in ["I", "V", "X"].into_iter().enumerate() {
        put(name, 0.4 + 0.7 * k as f64, 2.4, 1.0);
    }
    for k in 0..12 {
        put(&format!("N{}", k + 1), 0.4 + 1.3 * f64::from(k % 4), 1.0 - 1.0 * f64::from(k / 4), 1.0);
    }
    put("TICK", 3.0, 2.4, 2.0);
    put("HAND", 5.9, 0.0, 1.0);
    let once = Document { blocks: read.blocks.clone(), entities, ..Document::default() };
    let curves = once.curves(&Choice::default())?;
    let mut flat = Document { layers: vec![LayerStyle::new("SHEET")], ..Document::default() };
    flat.entities = curves.into_iter().map(|(_, piece)| Entity::new("SHEET", Shape::Curve(piece))).collect();
    let paper = Sheet { low: Vec2::new(-10.0, -55.0), size: Vec2::new(190.0, 155.0), wire: 1.0 };
    paper.paper(stage, place)?;
    paper.layers(stage, &flat, place)?;
    let face = font()?;
    let mut names = Vec::new();
    for (name, x, y) in [("I  V  X", 1.1, 3.0), ("TICK", 3.0, 3.0), ("HAND", 5.9, 3.3), ("N1 to N12", 2.3, -1.6)] {
        let spot = Frame { origin: Vec3::new(x, y, 0.0) * 25.4, ..Frame::WORLD };
        names.push(words(stage, &Text::new(spot, name, 7.0), &face)?);
    }
    let names = together(&names)?;
    let names = echoes_kernel::moved(&mut stage.shapes, &names, place)?;
    stage.mark("Names of the blocks", names)
}
