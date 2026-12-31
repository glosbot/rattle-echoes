// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Half a mould for a door knob: how its hollow bends, and where a ball mill of a given size gets.

use super::painted;
use crate::draw::{arc, at, block, border, line, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Error, Frame, Matrix, Result, Shapes, Vec3, cut,
    inspect::{Subject, Toward},
    join, moved,
    solid::{Revolve, revolve, sphere},
    topology,
};
use std::f64::consts::{FRAC_PI_2, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "knob_mould",
    name: "Which cutter for the mould of a door knob?",
    about: "A ball mill cuts a hollow only where the hollow bends less than its ball, and where its shaft has room. Both \
            are read off the mould: the bend in every place, and whether the ball reaches it from above.",
    look_at: "Front: green is hollow like a bowl, blue bends one way only or not at all, yellow is a saddle, red is \
              a dome. Back: green is where the cutter gets, red is what a smaller one has to finish. Take \
              a larger or a smaller cutter.",
    variants: &["draft angle, bend and smoothness of borders over a whole body"],
    settings: &[
        Setting::length("cutter", "Diameter of the ball mill", 25.0, 8.0, 32.0),
        Setting::length("neck", "Radius of the hollow of the neck", 9.0, 6.0, 14.0),
    ],
    build,
};

/// The knob along its axis: the ball, the neck, the plate at the door.
const BALL: f64 = 24.0;
const NECK: f64 = 10.0;
const LONG: f64 = 34.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (cutter, hollow) = (values.number("cutter")?, values.number("neck")?);

    stage.step("Knob", "Turned: a flat ball on a neck that widens in a round hollow, 48 mm across.");
    let (knob, foot) = knob(&mut stage.shapes, hollow)?;
    stage.tool("Knob", knob.clone())?;

    stage.step("Lower half of the mould", "A steel block from which the lower half of the knob is taken.");
    let low = Vec3::new(-34.0, -36.0, -32.0);
    let raw = block(&mut stage.shapes, low, Vec3::new(foot, 36.0, 0.0))?;
    let mould = cut(&stage.shapes, &raw, &[&knob])?;

    stage.step("Read the bend", "The product of both main bends says how the skin bends: bowl, roll, saddle or dome.");
    let faces = topology(&stage.shapes, &mould)?;
    let subject = Subject::new(&stage.shapes, &mould, &faces)?;
    let kind = |spot: &_| -> Result<usize> {
        let Some(bend) = subject.bend(spot)? else { return Ok(1) };
        Ok(if bend.gauss().abs() < 1e-9 {
            1
        } else if bend.gauss() < 0.0 {
            2
        } else if bend.most < 0.0 {
            0
        } else {
            3
        })
    };
    let kinds = subject.sorted(1.5, 4, kind)?;
    let map = subject.map(1.5, None, |spot| Ok(subject.bend(spot)?.map(|bend| bend.least)))?;
    let worst = map.least().ok_or_else(|| Error::broken("a mould without a skin"))?;
    let worst =
        subject.climb(&worst.spot, 1.0, Toward::Least, |spot| Ok(subject.bend(spot)?.map(|bend| bend.least)))?;
    let worst = worst.ok_or_else(|| Error::broken("a mould without a bend"))?;

    let reach = subject.sorted(4.0, 2, |spot| Ok(usize::from(!subject.is_reached(spot, Vec3::Z, cutter / 2.0)?)))?;

    let bends = [("Bowl", Look::Green), ("Flat or rolled", Look::Blue), ("Saddle", Look::Yellow), ("Dome", Look::Red)];
    let pieces = bends.into_iter().zip(kinds).map(|((name, look), body)| (name.to_owned(), look, body)).collect();
    painted(stage, pieces, Vec3::ZERO)?;
    stage.step("Try the cutter", format!("Does a ball of {cutter} mm on a straight shaft touch the place from above?"));
    let reached = [("The cutter gets there", Look::Green), ("A smaller one is needed", Look::Red)];
    let pieces = reached.into_iter().zip(reach).map(|((name, look), body)| (name.to_owned(), look, body)).collect();
    painted(stage, pieces, Vec3::Y * 84.0)?;
    let ball = sphere(&mut stage.shapes, Vec3::new(0.0, 84.0, cutter / 2.0 - BALL), cutter / 2.0)?;
    let shaft =
        rod(&mut stage.shapes, Vec3::new(0.0, 84.0, cutter / 2.0 - BALL), Vec3::new(0.0, 84.0, 40.0), cutter / 2.0)?;
    let tool = join(&stage.shapes, &[&ball, &shaft])?;
    stage.show("Ball mill", Look::Steel, tool)?;
    let whole = aside(&mut stage.shapes, &mould)?;
    stage.show("Mould, whole", Look::Grey, whole)?;

    stage.note("Smallest hollow radius", -1.0 / worst.value, "mm");
    Ok(())
}

fn aside(shapes: &mut Shapes, body: &Body) -> Result<Body> {
    moved(shapes, body, &Matrix { origin: Vec3::Y * -84.0, ..Matrix::IDENTITY })
}

/// The knob around the x axis, and where it ends.
fn knob(shapes: &mut Shapes, hollow: f64) -> Result<(Body, f64)> {
    // The ball and the hollow touch: their centres lie as far apart as both radii together.
    let across = NECK + hollow;
    let centre = ((BALL + hollow).powi(2) - across.powi(2)).sqrt();
    let (x, y) = (centre * BALL / (BALL + hollow), across * BALL / (BALL + hollow));
    let start = (y - 0.0).atan2(x);
    let end = centre + hollow;
    let foot = end.max(LONG);
    let mut outline = vec![line(at(-BALL, 0.0), at(foot, 0.0))?, line(at(foot, 0.0), at(foot, across))?];
    if foot > end {
        outline.push(line(at(foot, across), at(end, across))?);
    }
    // Along the hollow back to the ball, and over the ball to its front
    outline.push(arc(at(centre, across), hollow, TAU, start + std::f64::consts::PI));
    outline.push(arc(Vec3::ZERO, BALL, start, 2.0 * FRAC_PI_2));
    let step = Revolve {
        place: Frame::WORLD,
        borders: &[border(outline)],
        axis: Axis { origin: Vec3::ZERO, direction: Vec3::X },
        start: 0.0,
        end: TAU,
        solid: true,
    };
    Ok((revolve(shapes, &step)?, foot))
}
