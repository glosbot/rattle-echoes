// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A plug and a socket whose outlines are keyed by two different distances, so that they go together one way only.

use super::{Corner, VARIANT, bevel, on_face, only_area};
use crate::draw::{at, level, polygon, raise, rectangle, rod, round_hole, rounded_rectangle, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Frame, Result, Vec3, cut,
    sketch::{Corners, Drawing, edit::Bevel, offset_areas, shapes::outline},
};

pub(super) const EXAMPLE: Example = Example {
    key: "keyed_plug",
    name: "Keyed plug and socket",
    about: "A small power connector. Its face is a rectangle whose two upper corners are cut far along the top and \
            less far down the sides, the two lower ones only a little. So it fits the socket in one way and cannot be \
            turned round.",
    look_at: "The orange pieces are the sharp corners of the rectangle, the yellow lines the cuts. Both parts lie with \
              their faces up, side by side. Change the two distances: the cuts get steeper or flatter.",
    variants: &[VARIANT],
    settings: &[
        Setting::length("along", "Cut along the top of the face", 12.0, 5.0, 14.0),
        Setting::length("down", "Cut down the sides of the face", 7.0, 3.0, 10.0),
        Setting::length("small", "Cut of the lower corners", 3.0, 1.0, 4.0),
        Setting::count("pins", "Pins in each row", 3, 2, 4),
    ],
    build,
};

/// The face of the plug, and the gap around it in the socket.
const WIDE: f64 = 40.0;
const HIGH: f64 = 24.0;
const PLAY: f64 = 0.6;
/// How high the shell and the grip are.
const SHELL: f64 = 14.0;
const GRIP: f64 = 16.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (along, down, small) = (values.number("along")?, values.number("down")?, values.number("small")?);
    let pins = values.count("pins")?;

    stage.step("Face", format!("The face of the connector as a rectangle of {WIDE} x {HIGH} mm."));
    let places = [at(0.0, 0.0), at(WIDE, 0.0), at(WIDE, HIGH), at(0.0, HIGH)];
    let mut raw = Drawing::default();
    let sides = outline(&mut raw, &places, true)?;
    let square = raise(&mut stage.shapes, &level(GRIP), &[polygon(&places)?], SHELL)?;
    stage.before("Face without a key", square)?;

    stage.step(
        "Key it",
        format!("The upper corners are cut {along} mm along the top and {down} mm down, the lower ones {small} mm."),
    );
    // The first curve of a corner at the top is the top side, so that the first distance runs along it.
    let cuts = [
        (sides[3], sides[0], 0, Bevel::Distances(small, small)),
        (sides[0], sides[1], 1, Bevel::Distances(small, small)),
        (sides[2], sides[1], 2, Bevel::Distances(along, down)),
        (sides[2], sides[3], 3, Bevel::Distances(along, down)),
    ];
    let corners: Vec<Corner> =
        cuts.iter().map(|&(first, second, k, size)| Corner { first, second, at: places[k], size }).collect();
    let keyed = bevel(&raw, &corners)?;
    let face = only_area(&keyed.drawing)?;
    let expected = WIDE * HIGH - along * down - small * small;
    stage.proof("Area of the keyed face", face.size, "mm²", expected);

    let holes = |gap: f64| -> Vec<Vec3> {
        let step = (WIDE - 16.0) / f64::from(pins - 1);
        let row = move |y: f64| (0..pins).map(move |k| at(8.0 + f64::from(k) * step + gap, y));
        row(7.0).chain(row(15.0)).collect()
    };

    stage.step("Plug", "A grip with the keyed shell on it; its sockets for the pins are round holes.");
    let grip = rounded_rectangle(at(-4.0, -4.0), at(WIDE + 4.0, HIGH + 4.0), 6.0)?;
    let grip = raise(&mut stage.shapes, &level(0.0), &[grip], GRIP)?;
    stage.show("Grip of the plug", Look::Black, grip)?;
    let mut borders = face.borders.clone();
    borders.extend(holes(0.0).into_iter().map(|hole| round_hole(hole, 2.2)));
    let shell = raise(&mut stage.shapes, &level(GRIP + 0.05), &borders, SHELL)?;
    stage.show("Keyed shell", Look::White, shell)?;
    let cable = rod(&mut stage.shapes, Vec3::new(-4.05, HIGH / 2.0, 7.0), Vec3::new(-26.0, HIGH / 2.0, 7.0), 5.5)?;
    stage.show("Cable", Look::Black, cable)?;

    stage.step("Socket", format!("The same outline, grown by {PLAY} mm, is the cavity of the socket."));
    let cavity = offset_areas(std::slice::from_ref(&face), PLAY, Corners::Sharp)?;
    let shift = WIDE + 30.0;
    let place = echoes_kernel::Frame { origin: Vec3::new(shift, 0.0, 0.0), ..Frame::WORLD };
    let block = rounded_rectangle(at(-7.0, -7.0), at(WIDE + 7.0, HIGH + 7.0), 5.0)?;
    let block = raise(&mut stage.shapes, &place, &[block], GRIP + SHELL)?;
    let floor = echoes_kernel::Frame { origin: Vec3::new(shift, 0.0, GRIP), ..Frame::WORLD };
    let hollow = cavity.first().map(|area| area.borders.clone()).unwrap_or_default();
    let hollow = raise(&mut stage.shapes, &floor, &hollow, SHELL + 2.0)?;
    let block = cut(&stage.shapes, &block, &[&hollow])?;
    stage.show("Socket", Look::Grey, block)?;
    let mut metal = Vec::new();
    for hole in holes(shift) {
        let foot = hole + Vec3::Z * (GRIP + 0.05);
        metal.push(rod(&mut stage.shapes, foot, foot + Vec3::Z * (SHELL - 3.0), 1.6)?);
    }
    stage.show("Pins", Look::Brass, together(&metal)?)?;
    let ears = rectangle(at(-14.0, HIGH / 2.0 - 8.0), at(-7.05, HIGH / 2.0 + 8.0))?;
    let second = rectangle(at(WIDE + 7.05, HIGH / 2.0 - 8.0), at(WIDE + 14.0, HIGH / 2.0 + 8.0))?;
    let mut lugs = Vec::new();
    for (border, x) in [(ears, -10.5), (second, WIDE + 10.5)] {
        let lug = raise(&mut stage.shapes, &place, &[border], 4.0)?;
        let screw = raise(&mut stage.shapes, &place, &[crate::draw::circle(at(x, HIGH / 2.0), 2.2)], 6.0)?;
        lugs.push(cut(&stage.shapes, &lug, &[&screw])?);
    }
    stage.show("Screw lugs", Look::Steel, together(&lugs)?)?;

    for (name, x, top) in [("plug", 0.0, GRIP + SHELL + 0.05), ("socket", shift, GRIP + SHELL)] {
        let on = echoes_kernel::Frame { origin: Vec3::new(x, 0.0, top), ..Frame::WORLD };
        let off = on_face(&mut stage.shapes, &on, &keyed.cut_off, 0.8)?;
        stage.mark(format!("Corners cut off, {name}"), off)?;
        let new = on_face(&mut stage.shapes, &on, &keyed.lines, 1.4)?;
        stage.show(format!("New lines, {name}"), Look::Yellow, new)?;
    }
    Ok(())
}
