// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A door knocker: its oval ring is one smooth loft along a closed centre line, twisted on the way.

use crate::draw::{arc, at, border, circle, line, raise, round_hole, rounded_rectangle, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Error, Frame, Matrix, Result, Vec3,
    curve::{Curve, Segment},
    cut, measure,
    sketch::Border,
    solid::{Loft, LoftWays, PathCorners, Pipe, PipeSection, Section, loft_with, pipe, sphere},
};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "door_knocker",
    name: "Door knocker with a twisted ring",
    about: "Square outlines with round corners stand across an oval line, each turned by 30 degrees more than the one \
            before. The loft follows the line all around, joins every outline to the next one where it twists least, \
            and arrives at the corner where it began.",
    look_at: "Follow one of the round edges around the ring. Change the number of turns, and switch on the oval line and the squares \
              to see what the ring was made from.",
    variants: &["closed centre line", "back to the first outline (closed)", "many outlines"],
    settings: &[
        Setting::count("turns", "Whole turns of the outline", 2, 1, 3),
        Setting::length("thick", "Thickness of the ring", 8.0, 6.0, 9.0),
        Setting::length("wide", "Half width of the ring", 24.0, 20.0, 28.0),
    ],
    build,
};

/// Half the height of the ring, and how far it hangs before the door.
const HIGH: f64 = 28.0;
const BEFORE: f64 = 16.0;
/// Thickness of the plate on the door.
const PLATE: f64 = 4.0;
/// The way from one outline to the next, as a part of a whole turn.
const STEPS: u32 = 12;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (turns, thick, wide) = (values.count("turns")?, values.number("thick")?, values.number("wide")?);

    stage.step("Oval", "The line that the ring follows: an ellipse that hangs before the door.");
    let middle = Vec3::new(0.0, -BEFORE, 0.0);
    let frame = Frame { origin: middle, x: Vec3::Z, y: Vec3::X, z: Vec3::Y };
    let oval = Segment { curve: Curve::Ellipse { frame, major: HIGH, minor: wide }, start: 0.0, end: TAU };
    let thread = wires(&mut stage.shapes, [&oval], 0.5)?;
    stage.tool("Oval line", thread)?;

    let count = STEPS * turns;
    stage.step("Ring", format!("{count} squares, each 30 degrees further around the line than the one before."));
    let (half, round) = (thick / 2.0, thick / 5.0);
    let square = [rounded_rectangle(at(-half, -half), at(half, half), round)?];
    let mut places = Vec::new();
    let mut drawn = Vec::new();
    for i in 0..count {
        let t = f64::from(i) / f64::from(count) * TAU;
        let way = (Vec3::X * (wide * t.cos()) - Vec3::Z * (HIGH * t.sin())).unit();
        let way = way.ok_or_else(|| Error::broken("a place on the oval"))?;
        let (sin, cos) = (f64::from(i) / f64::from(STEPS) * TAU).sin_cos();
        let side = way.cross(Vec3::Y);
        let place =
            Frame { origin: oval.curve.point(t), x: Vec3::Y * cos + side * sin, y: side * cos - Vec3::Y * sin, z: way };
        let moved = Matrix { origin: place.origin, x: place.x, y: place.y, z: place.z };
        for (_, piece) in &square[0] {
            drawn.push(piece.moved(&moved).ok_or_else(|| Error::broken("a side of a square"))?);
        }
        places.push(place);
    }
    let squares = wires(&mut stage.shapes, &drawn, 0.4)?;
    stage.tool("Squares", squares)?;
    let sections: Vec<Section> = places.iter().map(|place| Section { place: *place, borders: &square }).collect();
    let way = [oval.clone()];
    let step = Loft { sections: &sections, rails: &[], centre_line: Some(&way), closed: true, solid: true };
    let ring = loft_with(&mut stage.shapes, &step, &LoftWays::default())?;
    let area = thick * thick - (4.0 - PI) * round * round;
    stage.note("Volume of the ring", measure(&stage.shapes, &ring)?.volume, "mm³");
    stage.note("The same outline along the line without a twist", area * oval.length(), "mm³");
    stage.show("Twisted ring", Look::Brass, ring)?;

    stage.step("Plate", "It is screwed to the door through two holes.");
    let door = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let mut outline = vec![rounded_rectangle(at(-20.0, -50.0), at(20.0, 50.0), 12.0)?];
    outline.extend([44.0, -44.0].map(|z| round_hole(at(0.0, z), 2.5)));
    let plate = raise(&mut stage.shapes, &door, &outline, PLATE)?;
    let right = (40.0 * 100.0 - (4.0 - PI) * 144.0 - 2.0 * PI * 6.25) * PLATE;
    stage.proof("Volume of the plate", measure(&stage.shapes, &plate)?.volume, "mm³", right);
    stage.show("Plate", Look::Black, plate)?;

    stage.step("Eye", "A strap in front of the plate. The ring hangs loosely in its hole.");
    let free = half * 2f64.sqrt() + 0.8;
    let outer = free + 3.0;
    let place = Frame { origin: Vec3::new(5.0, 0.0, HIGH), x: -Vec3::Y, y: Vec3::Z, z: -Vec3::X };
    let strap: Border = border([
        line(at(PLATE, -outer), at(BEFORE, -outer))?,
        arc(at(BEFORE, 0.0), outer, -FRAC_PI_2, FRAC_PI_2),
        line(at(BEFORE, outer), at(PLATE, outer))?,
        line(at(PLATE, outer), at(PLATE, -outer))?,
    ]);
    let eye = raise(&mut stage.shapes, &place, &[strap, round_hole(at(BEFORE, 0.0), free)], 10.0)?;
    stage.show("Eye", Look::Black, eye)?;

    stage.step("Knob", "A ball around the lowest part of the ring strikes a round stud on the plate.");
    let low = middle - Vec3::Z * HIGH;
    let ball = sphere(&mut stage.shapes, low, 10.0)?;
    let below = [Segment { start: PI - 1.0, end: PI + 1.0, ..oval }];
    let room = Pipe {
        path: &below,
        section: PipeSection::Round,
        size: thick * 2f64.sqrt() + 0.4,
        wall: None,
        corners: PathCorners::Cut,
        part: 1.0,
    };
    let room = pipe(&mut stage.shapes, &room)?;
    let knob = cut(&stage.shapes, &ball, &[&room])?;
    stage.show("Knob", Look::Brass, knob)?;
    let stud = Frame { origin: Vec3::new(0.0, -PLATE, -HIGH), ..door };
    let stud = raise(&mut stage.shapes, &stud, &[circle(Vec3::ZERO, 6.0)], BEFORE - PLATE - 10.0)?;
    stage.show("Stud", Look::Steel, stud)
}
