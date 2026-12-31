// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! An oval wash tub with water and a jug: walls that open upwards, as cones over an ellipse.

use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Frame, Result, Shapes, Vec3, cut, join, measure,
    solid::{End, elliptical_cone, torus_slice},
};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "wash_tub",
    name: "Oval wash tub with a jug",
    about: "The wall of the tub is a cone over an ellipse, hollowed out by a second one, and the water in it is a third. \
            The jug is made of two such cones: one opens upwards, and the one above it closes.",
    look_at: "Make the tub open wider or stand straight, and rounder or longer. Every level cut through it is an ellipse \
              of the same shape.",
    variants: &["elliptical cone"],
    settings: &[
        Setting::length("foot", "Long radius at the floor", 150.0, 120.0, 180.0),
        Setting::length("open", "How much wider the top is", 45.0, 0.0, 70.0),
        Setting::factor("shape", "Short radius as a part of the long one", 0.68, 0.5, 1.0),
        Setting::factor("water", "Filling with water", 0.65, 0.2, 0.9),
    ],
    build,
};

/// The height of the tub, the thickness of its sheet, and that of its floor.
const HEIGHT: f64 = 130.0;
const SHEET: f64 = 6.0;
const FLOOR: f64 = 8.0;

/// A cone over an ellipse: two heights with a long radius each, and the shape of the ellipse.
struct Oval {
    middle: Vec3,
    ends: [(f64, f64); 2],
    shape: f64,
}

impl Oval {
    fn body(&self, shapes: &mut Shapes) -> Result<Body> {
        let [bottom, top] = self.ends.map(|(z, radius)| End { centre: self.middle + Vec3::Z * z, radius });
        elliptical_cone(shapes, bottom, top, Vec3::X, bottom.radius * self.shape)
    }

    /// π h (a² + ac + c²) / 3 for a round one, and as much less as the ellipse is narrower.
    fn volume(&self) -> f64 {
        let [(low, a), (high, c)] = self.ends;
        PI * self.shape * (high - low) * (a * a + a * c + c * c) / 3.0
    }
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (foot, open) = (values.number("foot")?, values.number("open")?);
    let (shape, water) = (values.number("shape")?, values.number("water")?);
    let slope = open / HEIGHT;
    let wall = |low: f64, high: f64, more: f64| Oval {
        middle: Vec3::ZERO,
        ends: [(low, foot + slope * low + more), (high, foot + slope * high + more)],
        shape,
    };

    stage.step("Wall", format!("From {foot} mm at the floor to {} mm at the top along the long axis.", foot + open));
    let outside = wall(0.0, HEIGHT, 0.0);
    let solid = outside.body(&mut stage.shapes)?;
    stage.proof("Tub, still solid", measure(&stage.shapes, &solid)?.volume, "mm³", outside.volume());
    stage.before("Tub, still solid", solid.clone())?;

    stage.step("Rim and handles", "The rim is a short piece of a wider cone. The handles are slices of a ring.");
    let rim = wall(HEIGHT - 9.0, HEIGHT, 7.0).body(&mut stage.shapes)?;
    let mut parts = vec![solid, rim];
    let high = 0.68 * HEIGHT;
    for side in [-1.0, 1.0] {
        let origin = Vec3::new(side * (foot + slope * high - 7.0), 0.0, high);
        let place = Frame { origin, x: Vec3::Y * -side, y: Vec3::X * side, z: Vec3::Z };
        parts.push(torus_slice(&mut stage.shapes, &place, 28.0, 5.0, PI)?);
    }
    let raw = join(&stage.shapes, &parts.iter().collect::<Vec<_>>())?;

    stage.step("Hollow", "A second cone of the same shape, a little smaller, takes the room out.");
    let room = wall(FLOOR, HEIGHT + 5.0, -SHEET / shape).body(&mut stage.shapes)?;
    let tub = cut(&stage.shapes, &raw, &[&room])?;
    stage.tool("Room", room)?;
    stage.show("Tub", Look::Steel, tub)?;

    stage.step("Water", "The lower part of the room, up to the level.");
    let level = FLOOR + water * (HEIGHT - FLOOR - 6.0);
    let filling = wall(FLOOR, level, -SHEET / shape);
    let liquid = filling.body(&mut stage.shapes)?;
    stage.proof("Water", measure(&stage.shapes, &liquid)?.volume, "mm³", filling.volume());
    let bar = Vec3::new(0.35 * foot, -0.15 * foot, level);
    let soap = Oval { middle: bar, ends: [(-6.0, 32.0), (9.0, 26.0)], shape: 0.6 }.body(&mut stage.shapes)?;
    let liquid = cut(&stage.shapes, &liquid, &[&soap])?;
    stage.show("Water", Look::Blue, liquid)?;
    stage.show("Soap", Look::Yellow, soap)?;

    stage.step("Jug", "Two cones over ellipses that meet at the belly, hollowed out by two smaller ones.");
    let middle = Vec3::new(foot + open + 130.0, -60.0, 0.0);
    let oval = |low: (f64, f64), high: (f64, f64)| Oval { middle, ends: [low, high], shape: 0.75 };
    let s = &mut stage.shapes;
    let belly = oval((0.0, 42.0), (70.0, 64.0)).body(s)?;
    let neck = oval((70.0, 64.0), (165.0, 30.0)).body(s)?;
    let lip = oval((165.0, 30.0), (185.0, 40.0)).body(s)?;
    let grip = Frame { origin: middle + Vec3::new(38.0, 0.0, 112.0), x: -Vec3::Z, y: Vec3::X, z: -Vec3::Y };
    let grip = torus_slice(s, &grip, 40.0, 5.5, PI)?;
    let jug = join(s, &[&belly, &neck, &lip, &grip])?;
    let low = oval((6.0, 37.0), (70.0, 58.0)).body(s)?;
    let up = oval((70.0, 58.0), (165.0, 24.5)).body(s)?;
    let mouth = oval((165.0, 24.5), (187.0, 35.5)).body(s)?;
    let jug = cut(&stage.shapes, &jug, &[&low, &up, &mouth])?;
    stage.show("Jug", Look::Copper, jug)
}
