// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A handwheel in the sun: its shadow on the floor keeps the openings between the spokes.

use super::{faces, touched};
use crate::draw::{arc, arrow, at, block, border, level, line, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Error, Frame, Result, Shapes, Vec3, cut, join,
    solid::{Revolve, revolve, sphere},
    topology,
    view::{Look as Seen, shadow},
};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "handwheel",
    name: "Handwheel in the sun",
    about: "A handwheel with a rim that is round outside, a hub, spokes and a turning knob stands on the floor in the sun. The operation \
            finds the lines on the ring and on the round spokes where the sunlight only touches them, and the shadow on \
            the floor as a flat area, with a hole for each opening that the light falls through.",
    look_at: "The dark shape on the floor is one flat area with exact borders. Count its holes between the spokes. The \
              orange lines on the wheel part sunlight from shade. Lower the sun and the shadow grows long.",
    variants: &[
        "the curves on round and free faces where the look only touches them",
        "the shadow of a body as a flat area",
    ],
    settings: &[
        Setting::angle("height", "Height of the sun", 45.0, 38.0, 65.0),
        Setting::angle("turn", "Sun from behind, towards the side", 55.0, 40.0, 65.0),
        Setting::count("spokes", "Spokes", 5, 3, 7),
    ],
    build,
};

/// The rim: its radius and the radius of its round section.
const RIM: f64 = 46.0;
const THICK: f64 = 6.0;
/// The shadow is shown as a flat face this high above the floor.
const PLATE: f64 = 0.8;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (height, turn) = (values.angle("height")?, -values.angle("turn")?);
    let spokes = values.count("spokes")?;
    let sun = Vec3::new(height.cos() * turn.cos(), height.cos() * turn.sin(), -height.sin());

    stage.step("Handwheel", "A rim of 104 mm on spokes around a bored hub, with a knob to turn it quickly.");
    let wheel = wheel(&mut stage.shapes, spokes)?;
    stage.show("Handwheel", Look::Aluminium, wheel.clone())?;

    stage.step(
        "Lines where the sun touches",
        "On the ring these are two long free curves, on the spokes straight lines.",
    );
    let (lines, length) = touched(&mut stage.shapes, &wheel, Seen::Along(sun), 2.0)?;
    stage.mark("Lines on the wheel", lines)?;
    stage.note("Length of these lines", length, "mm");
    let tip = Vec3::new(-50.0, 10.0, 2.0 * (RIM + THICK) - 6.0);
    let light = arrow(&mut stage.shapes, tip - sun * 34.0, tip, 3.0)?;
    stage.mark("Sunlight", light)?;

    stage.step("Shadow on the floor", "What the wheel keeps from the floor, as a flat area with holes.");
    let parts = topology(&stage.shapes, &wheel)?;
    let areas = shadow(&stage.shapes, &wheel, &parts, Seen::Along(sun), &level(0.0))?;
    let size: f64 = areas.iter().map(|area| area.size).sum();
    let holes = areas.iter().map(|area| area.borders.len() - 1).sum::<usize>();
    stage.note("Holes in the shadow", holes as f64, "");
    let (flat, drawn) = faces(&mut stage.shapes, &level(0.0), &areas, PLATE)?;
    stage.proof("Area of the flat face of the shadow", drawn, "mm²", size);
    stage.show("Shadow", Look::Black, flat)?;
    // The second way: on a screen square to the sunlight the shadow is smaller by the slope of the floor.
    let screen = Frame::around(sun * 300.0, -sun).ok_or_else(|| Error::argument("no sun"))?;
    let square = shadow(&stage.shapes, &wheel, &parts, Seen::Along(sun), &screen)?;
    let square: f64 = square.iter().map(|area| area.size).sum();
    stage.proof("Area of the shadow on the floor", size, "mm²", square / height.sin());

    stage.step("Floor", "The floor under the wheel, so that the shadow has a ground.");
    let floor = block(&mut stage.shapes, Vec3::new(-70.0, -130.0, -4.0), Vec3::new(150.0, 30.0, 0.0))?;
    stage.show("Floor", Look::White, floor)
}

/// The wheel upright in the x and z of space, resting on the floor, its axle along y.
fn wheel(shapes: &mut Shapes, spokes: u32) -> Result<Body> {
    // It rests at the height of the shadow face, 0.8 mm above the floor.
    let middle = Vec3::Z * (RIM + THICK + PLATE);
    let place = Frame { origin: middle, x: Vec3::X, y: Vec3::Y, z: Vec3::Z };
    // The rim: flat on the inside, where the spokes enter, and half round on the outside, where one grips it.
    let (inner, half) = (RIM - THICK, PI / 2.0);
    let section = border([
        line(at(inner, -THICK), at(RIM, -THICK))?,
        arc(at(RIM, 0.0), THICK, -half, half),
        line(at(RIM, THICK), at(inner, THICK))?,
        line(at(inner, THICK), at(inner, -THICK))?,
    ]);
    let axis = Axis { origin: middle, direction: Vec3::Y };
    let step = Revolve { place, borders: &[section], axis, start: 0.0, end: TAU, solid: true };
    let mut all = vec![revolve(shapes, &step)?];
    all.push(rod(shapes, middle - Vec3::Y * 10.0, middle + Vec3::Y * 8.0, 13.0)?);
    for spoke in 0..spokes {
        let angle = TAU * (f64::from(spoke) + 0.25) / f64::from(spokes);
        let way = Vec3::new(angle.cos(), 0.0, angle.sin());
        all.push(rod(shapes, middle + way * 9.0, middle + way * (RIM - 3.0), 4.0)?);
    }
    // The knob stands out of the rim at the upper right.
    let on_rim = middle + Vec3::new(0.6, 0.0, 0.8) * RIM;
    all.push(rod(shapes, on_rim, on_rim - Vec3::Y * 24.0, 4.0)?);
    all.push(sphere(shapes, on_rim - Vec3::Y * 26.0, 6.5)?);
    let body = join(shapes, &all.iter().collect::<Vec<_>>())?;
    let bore = rod(shapes, middle - Vec3::Y * 20.0, middle + Vec3::Y * 20.0, 6.0)?;
    cut(shapes, &body, &[&bore])
}
