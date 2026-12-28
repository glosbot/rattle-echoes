// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The front panel of a desk console, drawn on its sloping face.

use super::{OUTLINE, largest, lifted, on_face, pieces, sketch_on};
use crate::draw::{at, circle, polygon, raise, rod, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Error, Frame, Result, Vec3,
    sketch::shapes::{circle as whole, rectangle as frame_of},
};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "console_panel",
    name: "Sloping panel of a desk console",
    about: "A desk box with a sloping front, as for a small mixer. The panel that covers the slope is drawn in a sketch \
            on the sloping face itself: the sketch takes the outline of the face, however the slope is tilted, and the \
            holes for knobs and switches are drawn inside it.",
    look_at: "The yellow line on the slope is the outline the sketch took over. The panel floats a little above, on \
              the same slope, with orange holes that were drawn new. Tilt the face or change the width.",
    variants: &[OUTLINE],
    settings: &[
        Setting::angle("slope", "Slope of the front", 32.0, 20.0, 45.0),
        Setting::length("wide", "Width of the console", 130.0, 100.0, 160.0),
        Setting::length("front", "Length of the slope", 80.0, 70.0, 95.0),
        Setting::count("knobs", "Knobs", 4, 2, 5),
    ],
    build,
};

const LOW: f64 = 18.0;
const BACK: f64 = 34.0;
const PANEL: f64 = 2.0;
const LIFT: f64 = 42.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (slope, wide) = (values.angle("slope")?, values.number("wide")?);
    let (length, knobs) = (values.number("front")?, values.count("knobs")?);
    // The side view: a low front edge, the slope up to the back, and a flat top behind it.
    let top = LOW + length * slope.sin();
    let run = length * slope.cos();
    let side = [at(0.0, 0.0), at(run + BACK, 0.0), at(run + BACK, top), at(run, top), at(0.0, LOW)];

    stage.step(
        "Body",
        format!("The side view with a slope of {} degrees, pushed to a width of {wide} mm.", slope.to_degrees()),
    );
    // The side view stands in the plane of y and z; it is pushed along x.
    let wall = Frame::new(Vec3::new(-wide / 2.0, 0.0, 0.0), Vec3::X, Vec3::Y).ok_or_else(|| Error::broken("a side"))?;
    let body = raise(&mut stage.shapes, &wall, &[polygon(&side)?], wide)?;
    stage.show("Console", Look::Wood, body.clone())?;

    stage.step("Sketch on the slope", "A sketch on the sloping face begins with the outline of the face.");
    let up = Vec3::new(0.0, -slope.sin(), slope.cos());
    let near = Vec3::new(0.0, run / 2.0, (LOW + top) / 2.0);
    let (mut drawing, place, face) = sketch_on(&stage.shapes, &body, up, near)?;
    stage.proof("Area of the slope that was taken", face.size, "mm²", wide * length);
    let taken = on_face(&mut stage.shapes, &place, &pieces(&face.borders), 1.2)?;
    stage.show("Outline taken from the face", Look::Yellow, taken)?;

    stage.step("Draw the holes", format!("{knobs} round holes for knobs and a slot for a switch are drawn inside."));
    let c = face.centre;
    // In the sketch x runs along the width; y up the slope.
    let step = (wide - 24.0) / f64::from(knobs);
    let knob = |k: u32| at(c.x - (wide - 24.0) / 2.0 + step * (f64::from(k) + 0.5), c.y - length * 0.18);
    let first = drawing.curves.len();
    for k in 0..knobs {
        whole(&mut drawing, knob(k), 4.0)?;
    }
    let slot = [at(c.x - 24.0, c.y + length * 0.18), at(c.x + 24.0, c.y + length * 0.18 + 12.0)];
    frame_of(&mut drawing, slot[0], slot[1])?;
    let drawn: Vec<_> = (first..drawing.curves.len()).map(|k| drawing.segment(k as u32)).collect::<Result<_>>()?;
    let panel = largest(&drawing)?;

    stage.step("Panel", format!("The sketch pushed up to a panel of {PANEL} mm, held above the slope."));
    let above = lifted(&place, LIFT);
    let plate = raise(&mut stage.shapes, &above, &panel.borders, PANEL)?;
    stage.show("Panel", Look::Aluminium, plate)?;
    let holes = f64::from(knobs) * PI * 16.0 + 48.0 * 12.0;
    stage.proof("Area of the panel", panel.size, "mm²", wide * length - holes);
    let marks = on_face(&mut stage.shapes, &lifted(&above, PANEL), &drawn, 0.9)?;
    stage.mark("Drawn new: holes", marks)?;

    stage.step("Knobs and switch", "A knob sits over each hole, and a slide switch in the slot.");
    let on_panel = lifted(&above, PANEL + 0.05);
    let mut grips = Vec::new();
    let mut lines = Vec::new();
    for k in 0..knobs {
        let foot = on_panel.point(knob(k));
        grips.push(rod(&mut stage.shapes, foot, foot + on_panel.z * 11.0, 7.0)?);
        let tick = circle(knob(k) + at(0.0, 3.5), 1.4);
        let mark = raise(&mut stage.shapes, &lifted(&on_panel, 11.0), &[tick], 0.8)?;
        lines.push(mark);
    }
    stage.show("Knobs", Look::Black, together(&grips)?)?;
    stage.show("Pointers", Look::White, together(&lines)?)?;
    let slide = [at(c.x - 8.0, slot[0].y + 1.0), at(c.x + 8.0, slot[1].y - 1.0)];
    let slide = raise(&mut stage.shapes, &lifted(&above, 0.0), &[crate::draw::rectangle(slide[0], slide[1])?], 8.0)?;
    stage.show("Switch", Look::Red, slide)?;
    Ok(())
}
