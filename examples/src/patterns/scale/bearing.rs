// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A miniature ball bearing, drawn at its real size and shown larger, as a model for a lesson.

use crate::draw::{arc, at, block, border, line, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Frame, Result, Shapes, Vec3, cut, measure, moved, scale,
    solid::{Revolve, revolve, sphere},
};
use std::f64::consts::TAU;

pub(super) const EXAMPLE: Example = Example {
    key: "bearing",
    name: "Ball bearing at 1:1, 3:1 and 10:1",
    about: "A small ball bearing, 4 mm bore and 13 mm across, is drawn once at its real size. A model for a lesson is the \
            same bearing scaled up: the grooves and the balls grow with it and stay round.",
    look_at: "The small one is the real size. The two larger ones are copies, with a quarter of both rings taken away so \
              that the balls in their grooves show. Move the large factor and the number of balls.",
    variants: &["evenly, curved bodies more than 1.25 times as large"],
    settings: &[
        Setting::factor("factor", "Size of the large model", 10.0, 5.0, 12.0),
        Setting::count("balls", "Balls", 7, 6, 9),
        Setting::switch("open", "Cut a quarter out of the rings", true),
    ],
    build,
};

/// Radius of the circle on which the balls run, of a ball, and of the groove around it.
const PITCH: f64 = 4.25;
const BALL: f64 = 1.2;
const GROOVE: f64 = 1.22;
/// Radii of bore, shoulder of the inner ring, shoulder of the outer ring and rim. Half of the width.
const BORE: f64 = 2.0;
const INNER: f64 = 3.6;
const OUTER: f64 = 4.9;
const RIM: f64 = 6.5;
const HALF: f64 = 2.5;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (large, balls) = (values.number("factor")?, values.count("balls")?);

    stage
        .step("The bearing", "Two rings with a round groove each, turned from their outlines, and balls between them.");
    let (mut inner, mut outer) = rings(&mut stage.shapes)?;
    let mut ring = Vec::new();
    for k in 0..balls {
        let angle = TAU * (f64::from(k) + 0.5) / f64::from(balls);
        ring.push(sphere(&mut stage.shapes, Vec3::new(PITCH * angle.cos(), PITCH * angle.sin(), 0.0), BALL)?);
    }
    let ring = together(&ring)?;
    let real = [("inner ring", Look::Steel, inner.clone()), ("outer ring", Look::Steel, outer.clone())];
    stage.before("Bearing at its real size", together(&[inner.clone(), outer.clone(), ring.clone()])?)?;
    // Each copy stands on the table, 8 mm beside the one before.
    let floor = Vec3::new(0.0, 0.0, -HALF);
    let mut x = 0.0;
    let mut last = 0.0;
    let whole = measure(&stage.shapes, &real[1].2)?;
    let mut open = false;
    for (number, factor) in [1.0, 3.0, large].into_iter().enumerate() {
        if number == 1 && values.is_on("open")? {
            let quarter = block(&mut stage.shapes, Vec3::new(0.0, -10.0, -4.0), Vec3::new(10.0, 0.0, 4.0))?;
            stage.tool("Quarter taken away", quarter.clone())?;
            inner = cut(&stage.shapes, &inner, &[&quarter])?;
            outer = cut(&stage.shapes, &outer, &[&quarter])?;
            open = true;
        }
        if number == 1 {
            stage.step(
                "Scale",
                format!("The same bearing 3 and {large} times as large, about the middle of its lower face."),
            );
        }
        x += last + RIM * factor;
        last = RIM * factor + 8.0;
        let place = scale(floor, factor)?;
        let place =
            place.then(&echoes_kernel::Matrix { origin: Vec3::X * x - floor, ..echoes_kernel::Matrix::IDENTITY });
        for (name, look, part) in [("inner ring", Look::Steel, &inner), ("outer ring", Look::Steel, &outer)] {
            let copy = moved(&mut stage.shapes, part, &place)?;
            if name == "outer ring" {
                let size = measure(&stage.shapes, &copy)?;
                if number == 2 {
                    let share = if open { 0.75 } else { 1.0 };
                    let expected = whole.volume * share * factor.powi(3);
                    stage.proof("Volume of the large outer ring", size.volume, "mm³", expected);
                    stage.proof("Width of the large model", size.high.z - size.low.z, "mm", 2.0 * HALF * factor);
                }
            }
            stage.show(format!("{}: {name}", label(number)), look, copy)?;
        }
        let balls = moved(&mut stage.shapes, &ring, &place)?;
        stage.show(format!("{}: balls", label(number)), Look::Brass, balls)?;
    }
    stage.note("Outside diameter of the large model", 2.0 * RIM * large, "mm");
    Ok(())
}

fn label(number: usize) -> &'static str {
    ["Real size", "3 : 1", "Large model"][number]
}

/// The inner and the outer ring, about the z axis, with their middle at z = 0.
fn rings(shapes: &mut Shapes) -> Result<(Body, Body)> {
    let middle = at(PITCH, 0.0);
    // Where the groove cuts the two shoulders.
    let up = |shoulder: f64| (GROOVE * GROOVE - (shoulder - PITCH).powi(2)).sqrt();
    let turned = |shapes: &mut Shapes, outline| {
        let upright = Frame { origin: Vec3::ZERO, x: Vec3::Y, y: Vec3::Z, z: Vec3::X };
        let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
        revolve(shapes, &Revolve { place: upright, borders: &[outline], axis, start: 0.0, end: TAU, solid: true })
    };
    let (a, b) = (up(INNER), up(OUTER));
    let angle = |x: f64, y: f64| y.atan2(x - PITCH).rem_euclid(TAU);
    let inner = border([
        line(at(BORE, -HALF), at(INNER, -HALF))?,
        line(at(INNER, -HALF), at(INNER, -a))?,
        // From the lower edge of the groove the short way round, clockwise, to the upper one.
        arc(middle, GROOVE, angle(INNER, -a), angle(INNER, a)),
        line(at(INNER, a), at(INNER, HALF))?,
        line(at(INNER, HALF), at(BORE, HALF))?,
        line(at(BORE, HALF), at(BORE, -HALF))?,
    ]);
    let outer = border([
        line(at(OUTER, -HALF), at(RIM, -HALF))?,
        line(at(RIM, -HALF), at(RIM, HALF))?,
        line(at(RIM, HALF), at(OUTER, HALF))?,
        line(at(OUTER, HALF), at(OUTER, b))?,
        arc(middle, GROOVE, angle(OUTER, b), angle(OUTER, b) - 2.0 * b.atan2(OUTER - PITCH)),
        line(at(OUTER, -b), at(OUTER, -HALF))?,
    ]);
    Ok((turned(shapes, inner)?, turned(shapes, outer)?))
}
