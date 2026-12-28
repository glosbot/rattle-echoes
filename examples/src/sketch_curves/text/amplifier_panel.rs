// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Every way to put words on a flat plate: frames, points, tabs, columns and arcs on the front of an amplifier.

use super::{about, beside, by_font, covered, face, fonts, letters, plates, upright};
use crate::draw::{at, circle, raise, rounded_rectangle, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Frame, Result, Shapes, Vec2, Vec3,
    file::font::Face,
    join, measure,
    relief::{Ends, Relief, letters_straight},
    sketch::{
        Area,
        letters::{Align, Flow, Level, Place, Setting as Rules, Shaping, Side, Style, TextBox, Words},
    },
};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "amplifier_panel",
    name: "Front of an amplifier",
    about: "The brushed front plate of a small amplifier. All words are cut into the metal and filled with black paint, as \
            an engraver does it: a leaning title, numbers around two knobs, a table with tabs, columns of letters \
            below each other, and notes in frames that break their lines by themselves.",
    look_at: "Hide the paint to see the empty letters in the plate. Make the frames narrower and the notes break into more \
              lines; choose left, middle or right and they move to that side of their frames.",
    variants: &[
        "in a box: left, centre, right; top, middle, bottom; several lines",
        "in a frame, aligned, long words broken",
        "beside a point, several lines, tabs",
        "bold, slanted and narrow by computation",
        "lines under and through",
        "letters below each other",
        "raised from flat and round faces or cut into them",
    ],
    settings: &[
        Setting::choice("side", "Notes in their frames", &["Middle", "Left", "Right"]),
        Setting::length("frame", "Width of the frames", 26.0, 14.0, 30.0),
        Setting::length("deep", "Depth of the letters", 0.8, 0.5, 1.5),
        Setting::factor("bold", "Strength of the title", 1.0, 0.0, 2.0),
    ],
    build,
};

/// The width and height of the plate, and its thickness.
const WIDE: f64 = 160.0;
const HIGH: f64 = 70.0;
const THICK: f64 = 4.0;
/// Where the two knobs sit, and the radius on which their numbers stand.
const KNOBS: [f64; 2] = [-50.0, -8.0];
const NUMBERS: f64 = 16.5;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let font = face(&fonts()?, &["DejaVu Sans", "Liberation Sans", "Arial"], false, false)?;
    let front = upright(Vec3::new(0.0, 0.0, HIGH / 2.0), 0.25);
    let deep = values.number("deep")?;

    stage.step("Plate", "160 x 70 mm, 4 mm thick, with round corners, on a black case.");
    let half = at(WIDE / 2.0, HIGH / 2.0);
    let outline = rounded_rectangle(-half, half, 5.0)?;
    let plate = raise(&mut stage.shapes, &front, &[outline], -THICK)?;
    stage.before("Plate without letters", plate.clone())?;
    let back = Frame { origin: front.origin - front.z * (THICK + 0.05), ..front };
    let half = half - at(3.0, 3.0);
    let case = raise(&mut stage.shapes, &back, &[rounded_rectangle(-half, half, 3.0)?], -45.0)?;
    stage.show("Case", Look::Black, case)?;

    stage.step(
        "Words",
        "Each text has its own place: beside a point, in a frame, in a column, or as a number of a scale.",
    );
    let words = words(values, &font)?;
    stage.note("Area of all letters", covered(&words), "mm²");

    stage.step("Engraving", format!("The words cut {deep} mm deep into the plate."));
    let cut = letters_straight(&mut stage.shapes, &plate, &words, &front, deep, Relief::Cut, Ends::Flat)?;
    let gone = measure(&stage.shapes, &plate)?.volume - measure(&stage.shapes, &cut)?.volume;
    stage.proof("Metal taken away", gone, "mm³", covered(&words) * deep);
    stage.show("Plate", Look::Aluminium, cut)?;

    stage.step("Paint", "Black paint fills the letters up to just below the metal.");
    let paint = plates(&mut stage.shapes, &front, &words, 0.02 - deep, -0.05)?;
    stage.show("Paint", Look::Black, paint)?;

    stage.step("Knobs", "Two knobs with a red mark, and a red lamp.");
    let mut marks = Vec::new();
    for (x, turn, name) in [(KNOBS[0], 0.35, "Volume knob"), (KNOBS[1], 0.65, "Tone knob")] {
        let place = Frame { origin: front.point(at(x, -2.0)), ..front };
        let knob = knob(&mut stage.shapes, &place)?;
        stage.show(name, Look::Steel, knob)?;
        let way = scale(turn);
        let top = Frame { origin: place.origin + front.z * 11.1, ..front };
        marks.push(raise(&mut stage.shapes, &top, &[circle(way * 6.5, 1.1)], 0.4)?);
    }
    stage.show("Marks of the knobs", Look::Red, together(&marks)?)?;
    let lamp = Frame { origin: front.point(at(70.0, 20.0)) + front.z * 0.05, ..front };
    let lamp = raise(&mut stage.shapes, &lamp, &[circle(Vec3::ZERO, 2.5)], 2.0)?;
    stage.show("Lamp", Look::Red, lamp)
}

/// All words of the plate.
fn words(values: &Values, font: &Face) -> Result<Vec<Area>> {
    let title = Style { bold: values.number("bold")? / 14.0, slant: 14f64.to_radians(), ..by_font() };
    let mut all = letters("Valve Amplifier", 7.0, beside(-74.0, 22.0, Side::Left, Level::Baseline), &title, font)?;

    // Numbers from 0 to 10 around each knob, each one upright.
    for (x, name) in [(KNOBS[0], "VOLUME"), (KNOBS[1], "TONE")] {
        for number in 0..=10 {
            let place = at(x, -2.0) + scale(f64::from(number) / 10.0) * NUMBERS;
            all.extend(letters(&number.to_string(), 2.4, about(place.x, place.y), &by_font(), font)?);
        }
        let under = Style { underlined: true, ..by_font() };
        all.extend(letters(name, 3.0, beside(x, -25.0, Side::Middle, Level::Baseline), &under, font)?);
    }

    // A table: a tab leads to the next column.
    let table = Style { tab: Some(16), ..by_font() };
    let rows = "Bass\t+3 dB\nMiddle\t0 dB\nTreble\t-2 dB";
    all.extend(letters(rows, 2.6, beside(22.0, 22.0, Side::Left, Level::Baseline), &table, font)?);
    let struck = Style { struck: true, width: 0.75, ..by_font() };
    all.extend(letters("110 V", 3.0, beside(22.0, -28.0, Side::Left, Level::Baseline), &struck, font)?);
    let narrow = Style { width: 0.75, ..by_font() };
    all.extend(letters("230 V  50 Hz", 3.0, beside(36.0, -28.0, Side::Left, Level::Baseline), &narrow, font)?);

    // Letters below each other, beside the lamp.
    let down = Style { setting: Rules::Font { shaping: Shaping::default(), flow: Flow::Down }, ..Style::default() };
    all.extend(letters("POWER", 3.0, beside(68.0, 14.0, Side::Left, Level::Top), &down, font)?);

    // Two notes in frames: lines break where the frame ends, and words that are too long are broken, too.
    let side = match values.choice("side")? {
        "Left" => Align::Start,
        "Right" => Align::End,
        _ => Align::Middle,
    };
    let broken = Style { words: Words::Break, ..by_font() };
    let wide = values.number("frame")?;
    let note = |low: Vec2, high: Vec2, down| {
        Place::Box(TextBox { low, high, across: side, down, mirrored: false, upside_down: false, angle: 0.0 })
    };
    let place = note(Vec2::new(43.0 - wide / 2.0, -22.0), Vec2::new(43.0 + wide / 2.0, 3.0), Align::Middle);
    all.extend(letters("Switch off before cleaning", 2.4, place, &broken, font)?);
    Ok(all)
}

/// The direction in which a share of the scale lies, from 0 at the lower left, clockwise.
fn scale(share: f64) -> Vec3 {
    let angle = PI * (1.25 - 1.5 * share);
    at(angle.cos(), angle.sin())
}

/// A round knob with a wider foot.
fn knob(shapes: &mut Shapes, place: &Frame) -> Result<Body> {
    let foot = Frame { origin: place.origin + place.z * 0.05, ..*place };
    let foot = raise(shapes, &foot, &[circle(Vec3::ZERO, 11.0)], 2.0)?;
    let grip = raise(shapes, &Frame { origin: place.origin + place.z, ..*place }, &[circle(Vec3::ZERO, 9.0)], 10.0)?;
    join(shapes, &[&foot, &grip])
}
