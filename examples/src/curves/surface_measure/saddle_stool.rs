// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A saddle stool: the seat rises to the front and back and falls to the sides, and crosses on it show how.

use super::cross::{arms, reach, under};
use crate::draw::{rod, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Result, Vec3,
    solid::sphere,
    surface::{
        self, Surface,
        patches::{bend, bezier},
    },
};
use std::sync::Arc;

pub(super) const EXAMPLE: Example = Example {
    key: "saddle_stool",
    name: "Saddle stool with its bends marked",
    about: "A stool with a seat like a saddle. The operation is asked at a grid of places how the seat bends there. \
            Each cross lies along the two directions of the strongest and the weakest bend: red arms curve up, blue \
            arms curve down. An arm is longer where the seat bends less.",
    look_at: "See the red arms run from front to back and the blue ones from side to side, turning a little near the \
              corners. Raise the front and back or let the sides fall more, and the arms grow shorter where it curves \
              more.",
    variants: &["curvature at a point"],
    settings: &[
        Setting::length("rise", "Rise of the front and back", 28.0, 12.0, 40.0),
        Setting::length("fall", "Fall of the sides", 32.0, 12.0, 45.0),
        Setting::count("marks", "Crosses in each row", 4, 3, 5),
    ],
    build,
};

/// Half the length and half the width of the seat, the height of the middle of its top and half its depth.
const LONG: f64 = 130.0;
const WIDE: f64 = 100.0;
const HIGH: f64 = 260.0;
const SKIN: f64 = 4.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (rise, fall, count) = (values.number("rise")?, values.number("fall")?, values.count("marks")?);

    stage.step(
        "Seat",
        format!("A saddle of 260 x 200 mm: up {rise} mm at front and back, down {fall} mm at the sides."),
    );
    // The height is exactly rise (x/130)² - fall (y/100)². The seat is built from four patches that meet in its middle,
    // each a parabola both ways (degree 2): the shares of the parabola's ends in its points are 1, 0 and 0.
    let patches = [(-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)].map(|(front, side)| {
        let mut points = Vec::new();
        // From the low end of each direction to the high one, so that all four look upwards.
        let line = |sign: f64| {
            if sign < 0.0 { [(-1.0, 1.0), (-0.5, 0.0), (0.0, 0.0)] } else { [(0.0, 0.0), (0.5, 0.0), (1.0, 1.0)] }
        };
        for (x, up) in line(front) {
            for (y, down) in line(side) {
                points.push(Vec3::new(LONG * x, WIDE * y, HIGH + rise * up - fall * down));
            }
        }
        bezier(&points, 3, &[])
    });
    let patches = patches.into_iter().collect::<Result<Vec<_>>>()?;
    // The same height as one surface, for asking how it bends.
    let square = [1.0, -1.0, 1.0];
    let mut points = Vec::new();
    for i in 0..3 {
        for j in 0..3 {
            let (x, y) = (LONG * (i as f64 - 1.0), WIDE * (j as f64 - 1.0));
            points.push(Vec3::new(x, y, HIGH + rise * square[i] - fall * square[j]));
        }
    }
    let patch = bezier(&points, 3, &[])?;
    let surface = Surface::Spline(Arc::new(patch.clone()));
    let seat = under(&mut stage.shapes, &patches, |p| p.z - 2.0 * SKIN)?;
    // The seat is as deep everywhere, measured straight down: footprint times depth.
    let held = echoes_kernel::measure(&stage.shapes, &seat)?.volume;
    stage.proof("Volume of the seat", held, "mm³", 4.0 * LONG * WIDE * 2.0 * SKIN);
    stage.show("Seat", Look::Black, seat)?;

    stage.step("How it bends", "At each place the two main curvatures and their directions are asked for.");
    let (mut up, mut down, mut dots) = (Vec::new(), Vec::new(), Vec::new());
    let step = 1.6 / f64::from(count - 1);
    for i in 0..count {
        for j in 0..count {
            // As shares of the half length and half width, from the middle.
            let (a, b) = (-0.8 + step * f64::from(i), -0.8 + step * f64::from(j));
            let here = bend(&surface, (a + 1.0) / 2.0, (b + 1.0) / 2.0)?;
            for (number, curvature) in [here.least, here.most].into_iter().enumerate() {
                let long = reach(curvature, 13.0, 75.0 / f64::from(count), 150.0);
                let pair = arms(&mut stage.shapes, &here, number, 1.2, 3.6, long, 2.6)?;
                if curvature > 0.0 { up.extend(pair) } else { down.extend(pair) }
            }
            dots.push(sphere(&mut stage.shapes, here.point + here.normal * (1.2), 4.0)?);
            if i == 0 && j == 1 {
                prove(stage, &here, [a * LONG, b * WIDE], rise, fall);
            }
        }
    }
    stage.show("Arms that curve up", Look::Red, together(&up)?)?;
    stage.show("Arms that curve down", Look::Blue, together(&down)?)?;
    stage.show("Places asked", Look::White, together(&dots)?)?;

    stage.step("Frame", "A post with a gas spring, five legs and their rollers.");
    let under = HIGH - 2.0 * SKIN - 0.5;
    let plate = rod(&mut stage.shapes, Vec3::Z * (under - 8.0), Vec3::Z * under, 16.0)?;
    stage.show("Seat plate", Look::Steel, plate)?;
    let post = rod(&mut stage.shapes, Vec3::Z * 40.0, Vec3::Z * (under - 8.0), 12.0)?;
    stage.show("Post", Look::Steel, post)?;
    let hub = rod(&mut stage.shapes, Vec3::Z * 25.0, Vec3::Z * 40.0, 24.0)?;
    let (mut legs, mut rollers) = (vec![hub], Vec::new());
    for number in 0..5 {
        let angle = std::f64::consts::TAU * f64::from(number) / 5.0 + 0.3;
        let way = Vec3::new(angle.cos(), angle.sin(), 0.0);
        legs.push(rod(&mut stage.shapes, way * 24.5 + Vec3::Z * 32.0, way * 110.0 + Vec3::Z * 32.0, 7.0)?);
        rollers.push(sphere(&mut stage.shapes, way * 110.0 + Vec3::Z * 22.0, 14.5)?);
    }
    stage.show("Legs", Look::Aluminium, together(&legs)?)?;
    stage.show("Rollers", Look::Grey, together(&rollers)?)?;
    Ok(())
}

/// The same curvatures by the textbook formula for a height z = f(x, y), whose slopes are fx and fy.
fn prove(stage: &mut Stage, here: &surface::patches::Bend, [x, y]: [f64; 2], rise: f64, fall: f64) {
    let (xx, yy) = (2.0 * rise / (LONG * LONG), -2.0 * fall / (WIDE * WIDE));
    let (fx, fy) = (xx * x, yy * y);
    let under = 1.0 + fx * fx + fy * fy;
    let mean = ((1.0 + fx * fx) * yy + (1.0 + fy * fy) * xx) / (2.0 * under.powf(1.5));
    let gauss = xx * yy / (under * under);
    let half = (mean * mean - gauss).sqrt();
    stage.proof("Largest curvature near one corner", here.most, "1/mm", mean + half);
    stage.proof("Smallest curvature there", here.least, "1/mm", mean - half);
}
