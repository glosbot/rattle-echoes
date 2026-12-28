// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Letters along two arcs and in the middle, once mirrored and once readable: a round office stamp and its print.

use super::{about, by_font, covered, face, fonts, letters, plates};
use crate::draw::{arc, at, block, circle, level, raise, rod, round_hole, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Frame, Matrix, Result, Shapes, Vec3,
    file::font::Face,
    join, measure, moved,
    sketch::{
        Area,
        letters::{Align, Fit, Place, Style, TextAlong, TextPath},
    },
    solid::{End, cone, sphere},
};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "office_stamp",
    name: "Round office stamp",
    about: "A rubber stamp with a wooden handle, and the print that it leaves. One text runs over the top of the ring, \
            one below it, and both are stretched to the length of their arcs. The letters of the stamp are the mirror \
            image, so that the print can be read.",
    look_at: "The stamp lies on its side and shows its red rubber face: there the letters are mirrored. Change the arc, and the \
              room between the letters grows or shrinks until the text fills it again.",
    variants: &[
        "along an arc or a line",
        "underlined, stretched to the length of the path, mirrored along a path",
        "bold, slanted and narrow by computation",
        "lines under and through",
    ],
    settings: &[
        Setting::choice("word", "Word in the middle", &["PAID", "SENT", "COPY", "URGENT"]),
        Setting::angle("arc", "Arc of the upper text", 200.0, 170.0, 215.0),
        Setting::length("height", "Height of the letters on the ring", 3.5, 2.5, 4.0),
        Setting::choice("line", "Line at the word", &["Under it", "Through it", "None"]),
    ],
    build,
};

/// The outer radius of the ring, the radius on which its letters stand, and how high the rubber letters are.
const RING: f64 = 22.0;
const TRACK: f64 = 15.5;
const RUBBER: f64 = 1.2;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let font = face(&fonts()?, &["DejaVu Sans", "Liberation Sans", "Arial"], true, false)?;

    stage.step("Letters", "Two texts along arcs of one ring and a leaning word in the middle, drawn once readable.");
    let print = drawn(values, &font, false)?;

    stage.step("Print", "The readable letters and two rings as blue ink on a sheet of paper.");
    let sheet = block(&mut stage.shapes, Vec3::new(-29.0, -27.0, -0.6), Vec3::new(29.0, 27.0, 0.0))?;
    stage.show("Paper", Look::White, sheet)?;
    let ink =
        [plates(&mut stage.shapes, &level(0.05), &print, 0.0, 0.3)?, rings(&mut stage.shapes, &level(0.05), 0.3)?];
    let ink = together(&ink)?;
    stage.show("Print", Look::Blue, ink)?;

    stage.step("Rubber face", "The same texts mirrored, 1.2 mm high on a plate that carries them.");
    let mirrored = drawn(values, &font, true)?;
    stage.proof("Area of the mirrored letters", covered(&mirrored), "mm²", covered(&print));
    let letters = [
        plates(&mut stage.shapes, &level(0.0), &mirrored, 0.0, RUBBER)?,
        rings(&mut stage.shapes, &level(0.0), RUBBER)?,
    ];
    let plate = rod(&mut stage.shapes, Vec3::Z * -3.0, Vec3::ZERO, RING + 1.0)?;
    let rubber = join(&stage.shapes, &[&plate, &letters[0], &letters[1]])?;
    let ring = PI * (RING.powi(2) - (RING - 0.9).powi(2) + (TRACK - 1.2).powi(2) - (TRACK - 1.8).powi(2));
    let whole = 3.0 * PI * (RING + 1.0).powi(2) + RUBBER * (covered(&mirrored) + ring);
    stage.proof("Rubber", measure(&stage.shapes, &rubber)?.volume, "mm³", whole);

    stage.step(
        "Handle",
        "A brass collar and a turned wooden handle. The stamp hovers behind the paper to show its face.",
    );
    let collar = rod(&mut stage.shapes, Vec3::Z * -9.0, Vec3::Z * -3.0, RING + 2.0)?;
    let grip = handle(&mut stage.shapes)?;
    // The face looks to the front, the handle away from it.
    let (z, x) = (Vec3::new(-0.25, -0.95, -0.18), Vec3::new(1.0, -0.26, 0.0));
    let lean = Frame::new(Vec3::new(-8.0, 40.0, 30.0), z, x).unwrap_or(Frame::WORLD);
    let lean = Matrix { x: lean.x, y: lean.y, z: lean.z, origin: lean.origin };
    for (name, look, body) in
        [("Rubber", Look::Red, rubber), ("Collar", Look::Brass, collar), ("Handle", Look::Wood, grip)]
    {
        let body = moved(&mut stage.shapes, &body, &lean)?;
        stage.show(name, look, body)?;
    }
    Ok(())
}

/// All letters of the stamp around the origin, readable or as their mirror image.
fn drawn(values: &Values, font: &Face, mirrored: bool) -> Result<Vec<Area>> {
    let (half, height) = (values.angle("arc")? / 2.0, values.number("height")?);
    let line = values.choice("line")?;
    let along = |path, across| {
        Place::Along(TextAlong {
            on: TextPath { path: vec![path], above: true, across },
            fit: Fit::Spaces,
            mirrored,
            upside_down: false,
        })
    };
    // The upper text walks clockwise and stands outside of its arc. The lower one walks the other way, so it stands inside
    // of a larger arc and fills the same ring.
    let over = arc(Vec3::ZERO, TRACK, PI / 2.0 + half, PI / 2.0 - half);
    let left = (TAU - 2.0 * half) / 2.0 - 0.22;
    let under = arc(Vec3::ZERO, TRACK + height, -PI / 2.0 - left, -PI / 2.0 + left);
    let mut all = letters("TOWN HALL POST ROOM", height, along(over, Align::Middle), &by_font(), font)?;
    all.extend(letters("WEST GATE No. 7", height, along(under, Align::Middle), &by_font(), font)?);
    let word = values.choice("word")?;
    let narrow = if word.len() > 4 { 0.62 } else { 0.95 };
    let style = Style {
        slant: 12f64.to_radians(),
        width: narrow,
        underlined: line == "Under it",
        struck: line == "Through it",
        ..by_font()
    };
    let Place::Point(mut middle) = about(0.0, 0.0) else { return Ok(all) };
    middle.mirrored = mirrored;
    all.extend(letters(word, 6.0, Place::Point(middle), &style, font)?);
    Ok(all)
}

/// The two rings between which the letters stand.
fn rings(shapes: &mut Shapes, place: &Frame, height: f64) -> Result<echoes_kernel::Body> {
    let ring = |outer: f64, inner: f64| [circle(at(0.0, 0.0), outer), round_hole(at(0.0, 0.0), inner)];
    let large = raise(shapes, place, &ring(RING, RING - 0.9), height)?;
    let small = raise(shapes, place, &ring(TRACK - 1.2, TRACK - 1.8), height)?;
    together(&[large, small])
}

/// A neck that widens to a ball.
fn handle(shapes: &mut Shapes) -> Result<echoes_kernel::Body> {
    let end = |z: f64, radius: f64| End { centre: Vec3::Z * z, radius };
    let foot = cone(shapes, end(-9.0, 15.0), end(-16.0, 7.0))?;
    let neck = cone(shapes, end(-16.0, 7.0), end(-40.0, 9.0))?;
    let ball = sphere(shapes, Vec3::Z * -46.0, 13.0)?;
    join(shapes, &[&foot, &neck, &ball])
}
