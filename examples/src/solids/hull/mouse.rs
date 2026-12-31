// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A computer mouse: the palm shell is the convex hull of a few balls and flat discs.

use crate::draw::{block, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Result, Shapes, Vec3, cut, intersect, measure,
    solid::{Hulled, hull, sphere, torus},
};

pub(super) const EXAMPLE: Example = Example {
    key: "mouse",
    name: "Computer mouse",
    about: "An ergonomic mouse shaped by seven things only: four low discs make the flat foot, three balls the palm and \
            the fingers. The hull spans them with cones and tubes that meet without a kink. A dark base and a light top \
            are cut from it, with a wheel between the two keys.",
    look_at: "Switch on the balls and discs to see what the shell was made of, then change the height of the palm and \
              the width.",
    variants: &["of round bodies (balls, cylinders), with exact round faces"],
    settings: &[
        Setting::length("palm", "Height of the palm", 38.0, 30.0, 44.0),
        Setting::length("width", "Width", 62.0, 54.0, 72.0),
        Setting::length("length", "Length", 110.0, 95.0, 125.0),
    ],
    build,
};

/// Where the seam between base and top lies.
const SEAM: f64 = 9.0;
/// Radius of the wheel and of its tread.
const WHEEL: f64 = 9.0;
const TREAD: f64 = 2.5;

fn foot(shapes: &mut Shapes, x: f64, y: f64, radius: f64) -> Result<Body> {
    rod(shapes, Vec3::new(x, y, 0.0), Vec3::new(x, y, 4.0), radius)
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (palm, width, length) = (values.number("palm")?, values.number("width")?, values.number("length")?);
    let half = width / 2.0;

    stage.step(
        "Balls and discs",
        "Four discs for the foot, a big ball for the palm, two small ones for the fingertips.",
    );
    let back = 24.0;
    let front = length - 18.0;
    let mut parts = vec![
        foot(&mut stage.shapes, back - 6.0, half - 18.0, 18.0)?,
        foot(&mut stage.shapes, back - 6.0, 18.0 - half, 18.0)?,
        foot(&mut stage.shapes, front, half - 14.0, 14.0)?,
        foot(&mut stage.shapes, front, 14.0 - half, 14.0)?,
    ];
    parts.push(sphere(&mut stage.shapes, Vec3::new(back + 12.0, 0.0, palm - 22.0), 22.0)?);
    for side in [-1.0, 1.0] {
        parts.push(sphere(&mut stage.shapes, Vec3::new(front - 2.0, side * (half - 16.0), 8.0), 10.0)?);
    }
    for (number, part) in parts.iter().enumerate() {
        stage.tool(format!("Ball or disc {}", number + 1), part.clone())?;
    }

    stage.step("Hull", "One smooth skin around all of them: flat below, round everywhere else.");
    let all: Vec<Hulled> = parts.iter().map(Hulled::Body).collect();
    let shell = hull(&mut stage.shapes, &all)?;
    stage.before("Hull", shell.clone())?;

    stage.step("Base and top", "Below 9 mm the dark base, above it the light top, with a groove of 0.8 mm between.");
    let low = block(&mut stage.shapes, Vec3::new(-50.0, -80.0, -5.0), Vec3::new(200.0, 80.0, SEAM))?;
    let base = intersect(&stage.shapes, &shell, &low)?;
    let high = block(&mut stage.shapes, Vec3::new(-50.0, -80.0, SEAM + 0.8), Vec3::new(200.0, 80.0, 90.0))?;
    let top = intersect(&stage.shapes, &shell, &high)?;
    let core = block(&mut stage.shapes, Vec3::new(back, -10.0, SEAM - 0.5), Vec3::new(front - 24.0, 10.0, SEAM + 0.8))?;

    stage.step(
        "Keys and wheel",
        "A slit of 1.2 mm down over the nose parts the two keys. The wheel stands in a slot between them.",
    );
    let at = front - 12.0;
    // How high the shell is where the wheel goes
    let probe = block(&mut stage.shapes, Vec3::new(at - 0.5, -0.5, 0.0), Vec3::new(at + 0.5, 0.5, 90.0))?;
    let probe = intersect(&stage.shapes, &shell, &probe)?;
    let height = measure(&stage.shapes, &probe)?.high.z;
    let middle = height - (WHEEL + TREAD) + 4.0;
    let floor = middle - (WHEEL + TREAD) - 1.0;
    let slit = block(&mut stage.shapes, Vec3::new(at - 22.0, -0.6, SEAM + 3.0), Vec3::new(200.0, 0.6, 90.0))?;
    let slot = block(&mut stage.shapes, Vec3::new(at - 13.0, -4.0, floor), Vec3::new(at + 13.0, 4.0, 90.0))?;
    let core = echoes_kernel::join(&stage.shapes, &[&base, &core])?;
    let base = cut(&stage.shapes, &core, &[&slot])?;
    stage.show("Base", Look::Black, base)?;
    let top = cut(&stage.shapes, &top, &[&slit, &slot])?;
    stage.show("Top", Look::White, top)?;
    let axis = echoes_kernel::Axis { origin: Vec3::new(at, 0.0, middle), direction: Vec3::Y };
    let wheel = torus(&mut stage.shapes, &axis, WHEEL, TREAD)?;
    let hub = rod(&mut stage.shapes, axis.origin - Vec3::Y * 2.0, axis.origin + Vec3::Y * 2.0, WHEEL)?;
    let wheel = echoes_kernel::join(&stage.shapes, &[&wheel, &hub])?;
    stage.show("Wheel", Look::Red, wheel)
}
