// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! An instrument dial: a flat scale ring with marks and numbers, and a knob with a raised pointer.

use super::{bold_font, face_on, words};
use crate::draw::{at, circle, level, polygon, raise, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Frame, Result, Shapes, Vec2, Vec3, cut,
    deform::{Emboss, Stamp, emboss},
    join,
    relief::{Relief, Seat},
    sketch::Area,
    surface::Surface,
};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "dial_knob",
    name: "Instrument dial and knob",
    about: "The setting dial of an instrument. Its flat ring carries a scale over three quarters of a turn, sunk in or \
            raised, with numbers; the knob on it carries a raised arrow. The walls of the marks lean, so that a mould \
            would let go of them.",
    look_at: "Look from above and then from the side: the marks have sloping walls. Change the lean, the depth or the \
              number of steps of the scale.",
    variants: &["on a flat face, raised or sunk"],
    settings: &[
        Setting::choice("scale", "Scale", &["Sunk", "Raised"]),
        Setting::count("steps", "Numbered steps", 6, 4, 10),
        Setting::length("depth", "Depth or height of the scale", 1.0, 0.6, 1.4),
        Setting::length("pointer", "Height of the pointer", 1.6, 0.6, 3.0),
        Setting::angle("lean", "Lean of the walls", 15.0, 0.0, 20.0),
    ],
    build,
};

/// The radius of the ring and its thickness, the radius of the knob and its height above the ring.
const RING: f64 = 36.0;
const THICK: f64 = 6.0;
const KNOB: f64 = 18.0;
const HIGH: f64 = 14.0;
/// Marks between two numbers.
const BETWEEN: u32 = 4;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (steps, depth) = (values.count("steps")?, values.number("depth")?);
    let (pointer, lean) = (values.number("pointer")?, values.number("lean")?.to_radians());
    let relief = if values.choice("scale")? == "Raised" { Relief::Raised } else { Relief::Cut };

    stage.step("Blank", "A ring of 72 mm across with a knob whose side has twelve finger grooves.");
    let plain = blank(&mut stage.shapes)?;
    stage.before("Blank", plain.clone())?;

    // The marks run from 225 degrees clockwise over 270 degrees.
    let angle = |share: f64| (1.25 - 1.5 * share) * PI;
    let way = |angle: f64| Vec3::new(angle.cos(), angle.sin(), 0.0);
    let count = steps * (BETWEEN + 1);
    let mut marks = Vec::new();
    let mut numbers = Vec::new();
    let font = bold_font()?;
    for i in 0..=count {
        let turn = angle(f64::from(i) / f64::from(count));
        let numbered = i % (BETWEEN + 1) == 0;
        let (from, wide) = if numbered { (28.0, 1.8) } else { (30.5, 1.2) };
        let (out, side) = (way(turn), way(turn + FRAC_PI_2) * (wide / 2.0));
        let corners = [out * from - side, out * 34.0 - side, out * 34.0 + side, out * from + side];
        marks.push(Area {
            place: Frame::WORLD,
            borders: vec![polygon(&corners)?],
            size: (34.0 - from) * wide,
            centre: out * (from + 34.0) * 0.5,
        });
        if numbered {
            let middle = out * 23.5;
            let number = (i / (BETWEEN + 1)).to_string();
            numbers.extend(words(&font, &number, 4.2, Vec2::new(middle.x, middle.y), 0.0)?);
        }
    }

    stage.step("Marks", format!("{} marks, {depth} mm deep or high, with leaning walls.", count + 1));
    let done = on_top(stage, &plain, THICK, &marks, depth, lean, relief)?;
    stage.step("Numbers", format!("The numbers 0 to {steps}, with upright walls."));
    let done = on_top(stage, &done, THICK, &numbers, depth, 0.0, relief)?;
    stage.step("Pointer", format!("An arrow on the knob, {pointer} mm high, points at the last third of the scale."));
    let out = way(angle(0.7));
    let side = way(angle(0.7) + FRAC_PI_2);
    let tip = [out * -10.0 - side * 1.8, out * 4.0 - side * 1.8, out * 4.0 - side * 5.0, out * 15.0];
    let back = [out * 4.0 + side * 5.0, out * 4.0 + side * 1.8, out * -10.0 + side * 1.8];
    let arrow = polygon(&[tip.as_slice(), back.as_slice()].concat())?;
    let arrow = [Area { place: Frame::WORLD, borders: vec![arrow], size: 102.8, centre: Vec3::ZERO }];
    let done = on_top(stage, &done, THICK + HIGH, &arrow, pointer, lean, Relief::Raised)?;
    stage.show("Dial", Look::Aluminium, done.clone())?;

    // Paint: the pointer red, the scale black.
    stage.step("Paint", "The pointer is painted red and the scale black, so that both are read from far away.");
    let above =
        |shapes: &mut Shapes, z: f64, radius: f64| rod(shapes, Vec3::Z * (z + 0.02), Vec3::Z * (z + 4.0), radius);
    let top = above(&mut stage.shapes, THICK + HIGH, KNOB + 1.0)?;
    let paint = echoes_kernel::intersect(&stage.shapes, &done, &top)?;
    stage.change("Dial", cut(&stage.shapes, &done, &[&top])?)?;
    stage.show("Pointer", Look::Red, paint)?;
    if relief == Relief::Cut {
        // Ink that fills every mark and number nearly up to the face.
        let pockets = cut(&stage.shapes, &plain, &[&done])?;
        let low = rod(&mut stage.shapes, Vec3::Z * (THICK - depth - 1.0), Vec3::Z * (THICK - 0.15), RING + 1.0)?;
        let coat = echoes_kernel::intersect(&stage.shapes, &pockets, &low)?;
        stage.show("Scale", Look::Black, coat)?;
    }
    if relief == Relief::Raised {
        let ring = above(&mut stage.shapes, THICK, RING)?;
        let knob = rod(&mut stage.shapes, Vec3::Z * THICK, Vec3::Z * (THICK + 5.0), KNOB + 0.1)?;
        let ring = cut(&stage.shapes, &ring, &[&knob])?;
        let marks = echoes_kernel::intersect(&stage.shapes, &done, &ring)?;
        let rest = stage.parts().iter().find(|part| part.name == "Dial").map(|part| part.body.clone());
        if let Some(rest) = rest {
            let rest = cut(&stage.shapes, &rest, &[&ring])?;
            stage.change("Dial", rest)?;
        }
        stage.show("Scale", Look::Black, marks)?;
    }
    Ok(())
}

/// The stamp on the flat face that looks up at this height, seated on the axis.
fn on_top(
    stage: &mut Stage,
    body: &Body,
    z: f64,
    areas: &[Area],
    height: f64,
    slope: f64,
    relief: Relief,
) -> Result<Body> {
    let face = face_on(
        &stage.shapes,
        body,
        |surface| matches!(surface, Surface::Plane { frame } if frame.z.z.abs() > 0.9 && (frame.origin.z - z).abs() < 1e-6),
    )?;
    // The seat is where the face is, not in its middle: the knob stands there.
    let seat = Seat { point: Vec3::new(0.0, 0.0, z), direction: Vec3::X };
    let stamp = Stamp::Areas { areas, height, slope };
    Ok(emboss(&mut stage.shapes, body, &Emboss { face, seat, stamp, relief }, 0.002)?.body)
}

/// The ring with the knob on it.
fn blank(shapes: &mut Shapes) -> Result<Body> {
    let ring = raise(shapes, &level(0.0), &[circle(at(0.0, 0.0), RING)], THICK)?;
    let knob = raise(shapes, &level(THICK), &[circle(at(0.0, 0.0), KNOB)], HIGH)?;
    let mut grooves = Vec::new();
    for i in 0..12 {
        let turn = TAU * f64::from(i) / 12.0;
        let centre = Vec3::new(turn.cos(), turn.sin(), 0.0) * (KNOB + 1.5);
        grooves.push(rod(shapes, centre + Vec3::Z * (THICK + 1.5), centre + Vec3::Z * (THICK + HIGH + 2.0), 3.5)?);
    }
    let knob = cut(shapes, &knob, &grooves.iter().collect::<Vec<_>>())?;
    join(shapes, &[&ring, &knob])
}
