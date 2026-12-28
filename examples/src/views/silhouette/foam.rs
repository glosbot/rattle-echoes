// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A foam bed for a ball valve: the outline seen from above is cut into the foam.

use super::{plates, touched};
use crate::draw::{arc, at, border, level, line, polygon, raise, rod, rounded_rectangle};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Frame, Result, Shapes, Vec3, cut, join, measure,
    solid::{Revolve, revolve},
    topology,
    view::{Look as Seen, shadow},
};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "foam",
    name: "Foam bed for a ball valve",
    about: "A valve needs a bed in a foam insert that holds it in its case. The operation looks straight down on the valve \
            and gives its outline as a flat area. This area is cut into the foam as the pocket. The lines on the round \
            faces show where the outline comes from: they are the widest places of the valve.",
    look_at: "The valve floats above its pocket. Compare the yellow floor of the pocket with the valve: every step of the \
              outline is there. Turn the lever and the pocket follows. Set the depth of the bed.",
    variants: &[
        "the curves on round and free faces where the look only touches them",
        "the shadow of a body as a flat area",
    ],
    settings: &[
        Setting::angle("lever", "Turn of the lever", 55.0, 0.0, 90.0),
        Setting::length("reach", "Length of the lever", 56.0, 40.0, 68.0),
        Setting::length("depth", "Depth of the pocket", 10.0, 6.0, 18.0),
    ],
    build,
};

/// How high the axis of the valve floats above the foam.
const HEIGHT: f64 = 52.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (turn, reach, depth) = (values.angle("lever")?, values.number("reach")?, values.number("depth")?);

    stage.step("Ball valve", "A round body with two hexagon ends, the stem and the lever.");
    let (valve, lever) = valve(&mut stage.shapes, turn, reach)?;
    stage.show("Valve", Look::Brass, valve.clone())?;
    stage.show("Lever", Look::Red, lever.clone())?;
    let whole = join(&stage.shapes, &[&valve, &lever])?;

    stage.step("Widest places", "Seen from above, the round faces turn away along these lines.");
    let down = Seen::Along(-Vec3::Z);
    let (lines, length) = touched(&mut stage.shapes, &whole, down, 1.2)?;
    stage.mark("Widest lines", lines)?;
    stage.note("Length of these lines", length, "mm");

    stage.step("Outline", "The shadow of the whole valve straight down, as one flat area.");
    let parts = topology(&stage.shapes, &whole)?;
    let areas = shadow(&stage.shapes, &whole, &parts, down, &level(-depth))?;
    let size: f64 = areas.iter().map(|area| area.size).sum();
    stage.note("Area of the outline", size, "mm²");
    // The second way: looked at from below, the outline has the same size.
    let above = Frame { origin: Vec3::Z * 100.0, x: Vec3::X, y: -Vec3::Y, z: -Vec3::Z };
    let other = shadow(&stage.shapes, &whole, &parts, Seen::Along(Vec3::Z), &above)?;
    stage.proof("Outline seen from below", other.iter().map(|area| area.size).sum(), "mm²", size);

    stage.step("Pocket", "The outline is cut into the foam as deep as set, and its floor is laid in yellow.");
    let outline = rounded_rectangle(at(-62.0, -36.0), at(68.0, 68.0), 12.0)?;
    let foam = raise(&mut stage.shapes, &level(-24.0), &[outline], 24.0)?;
    let tool = areas.iter().map(|area| raise(&mut stage.shapes, &level(-depth), &area.borders, depth + 2.0));
    let tool = tool.collect::<Result<Vec<_>>>()?;
    let bed = cut(&stage.shapes, &foam, &tool.iter().collect::<Vec<_>>())?;
    let gone = measure(&stage.shapes, &foam)?.volume - measure(&stage.shapes, &bed)?.volume;
    stage.proof("Foam taken out", gone, "mm³", size * depth);
    stage.show("Foam", Look::Blue, bed)?;
    let floor = plates(&mut stage.shapes, &level(-depth), &areas, 0.8)?;
    stage.show("Floor of the pocket", Look::Yellow, floor)
}

/// The valve without its lever, and the lever on top of the stem, turned from the line of the pipe.
fn valve(shapes: &mut Shapes, turn: f64, reach: f64) -> Result<(Body, Body)> {
    let up = |x: f64, y: f64| Vec3::new(x, y, HEIGHT);
    let mut all = vec![ball(shapes, up(0.0, 0.0), 19.0)?, rod(shapes, up(-44.0, 0.0), up(44.0, 0.0), 11.0)?];
    for x in [-44.0, 32.0] {
        // A hexagon across the pipe, so that a spanner can hold the end.
        let across = Frame { origin: Vec3::new(x, 0.0, HEIGHT), x: Vec3::Y, y: Vec3::Z, z: Vec3::X };
        let corners: Vec<Vec3> =
            (0..6).map(|i| f64::from(i) * TAU / 6.0).map(|a| at(15.5 * a.cos(), 15.5 * a.sin())).collect();
        all.push(raise(shapes, &across, &[polygon(&corners)?], 12.0)?);
    }
    all.push(rod(shapes, up(0.0, 0.0), up(0.0, 0.0) + Vec3::Z * 23.0, 8.0)?);
    all.push(rod(shapes, up(0.0, 0.0) + Vec3::Z * 22.0, up(0.0, 0.0) + Vec3::Z * 30.0, 5.0)?);
    let body = join(shapes, &all.iter().collect::<Vec<_>>())?;
    let bore = rod(shapes, up(-50.0, 0.0), up(50.0, 0.0), 7.0)?;
    let body = cut(shapes, &body, &[&bore])?;

    let along = Vec3::new(turn.cos(), turn.sin(), 0.0);
    let flat = Frame { origin: Vec3::Z * (HEIGHT + 30.0), x: along, y: Vec3::Z.cross(along), z: Vec3::Z };
    let handle = rounded_rectangle(at(-9.0, -7.0), at(reach, 7.0), 6.5)?;
    let handle = raise(shapes, &flat, &[handle], 5.0)?;
    let low = HEIGHT + 30.0;
    let boss = rod(shapes, Vec3::Z * low, Vec3::Z * (low + 8.0), 6.0)?;
    let lever = join(shapes, &[&handle, &boss])?;
    Ok((body, lever))
}

/// A ball turned about the line of the pipe, so that the pipe goes in at its two tips.
fn ball(shapes: &mut Shapes, centre: Vec3, radius: f64) -> Result<Body> {
    let half = border([arc(at(0.0, 0.0), radius, 0.0, PI), line(at(-radius, 0.0), at(radius, 0.0))?]);
    let place = Frame { origin: centre, x: Vec3::X, y: -Vec3::Z, z: Vec3::Y };
    let axis = Axis { origin: centre, direction: Vec3::X };
    revolve(shapes, &Revolve { place, borders: &[half], axis, start: 0.0, end: TAU, solid: true })
}
