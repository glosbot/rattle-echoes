// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A table lamp, round, and the same lamp pressed into an oval one.

use crate::draw::{arc, at, border, line, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Frame, Matrix, Result, Shapes, Vec3,
    deform::{scale_along, transformed},
    measure, moved,
    solid::{Revolve, revolve, sphere, torus},
};
use std::f64::consts::{FRAC_PI_2, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "lamp",
    name: "Oval table lamp",
    about: "A round table lamp, turned from its outlines, is made wider and narrower at the same time. The oval lamp is \
            the same lamp with other factors along x and y: circles become ellipses, the round walls of the foot and the \
            shade become free surfaces, and the volume grows by the product of the factors.",
    look_at: "The round lamp stands beside the oval one. Look from above to see the ellipses, and move the three factors.",
    variants: &["unevenly: cylinders become elliptical, faces become splines"],
    settings: &[
        Setting::factor("wide", "Factor along the width", 1.5, 1.2, 1.8),
        Setting::factor("deep", "Factor along the depth", 0.65, 0.55, 0.9),
        Setting::factor("high", "Factor along the height", 1.0, 0.85, 1.2),
        Setting::switch("round", "The round lamp beside it", true),
    ],
    build,
};

/// Heights of the lower and upper edge of the shade, and its radii there.
const SHADE: [f64; 2] = [95.0, 160.0];
const WIDE: [f64; 2] = [62.0, 34.0];
/// Thickness of the sheet of the shade.
const SHEET: f64 = 1.6;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let factors = [values.number("wide")?, values.number("deep")?, values.number("high")?];

    stage.step("Round lamp", "Foot, stem, shade with a bead at both edges, and a knob, all round about one axis.");
    let parts = lamp(&mut stage.shapes)?;
    let oval = scale_along(&Frame::WORLD, factors)?;
    stage.step(
        "Oval lamp",
        format!(
            "Every part with {} along x, {} along y and {} along z, about the middle of the foot.",
            factors[0], factors[1], factors[2]
        ),
    );
    for (name, look, part) in &parts {
        let new = transformed(&mut stage.shapes, part, &oval)?;
        if *name == "foot" || *name == "shade" {
            let (old, size) = (measure(&stage.shapes, part)?, measure(&stage.shapes, &new)?);
            let product = factors[0] * factors[1] * factors[2];
            stage.proof(format!("Volume of the oval {name}"), size.volume, "mm³", old.volume * product);
            stage.proof(format!("Half depth of the oval {name}"), size.high.y, "mm", old.high.y * factors[1]);
        }
        stage.show(format!("Oval lamp: {name}"), *look, new)?;
    }
    if values.is_on("round")? {
        let aside = Matrix { origin: Vec3::X * -(WIDE[0] * (factors[0] + 1.0) + 25.0), ..Matrix::IDENTITY };
        for (name, look, part) in &parts {
            let new = moved(&mut stage.shapes, part, &aside)?;
            stage.show(format!("Round lamp: {name}"), *look, new)?;
        }
    }
    Ok(())
}

/// The parts of the round lamp, standing on z = 0.
fn lamp(shapes: &mut Shapes) -> Result<Vec<(&'static str, Look, Body)>> {
    let turned = |shapes: &mut Shapes, outline| {
        let upright = Frame { origin: Vec3::ZERO, x: Vec3::Y, y: Vec3::Z, z: Vec3::X };
        let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
        revolve(shapes, &Revolve { place: upright, borders: &[outline], axis, start: 0.0, end: TAU, solid: true })
    };
    // A flat plate and a round belly above it.
    let belly = 30.0;
    let foot = border([
        line(at(0.0, 0.0), at(38.0, 0.0))?,
        line(at(38.0, 0.0), at(38.0, 6.0))?,
        line(at(38.0, 6.0), at(belly * 0.8, 6.0))?,
        arc(at(0.0, 24.0), belly, (-0.6f64).asin(), 70f64.to_radians()),
        line(
            at(belly * 70f64.to_radians().cos(), 24.0 + belly * 70f64.to_radians().sin()),
            at(0.0, 24.0 + belly * 70f64.to_radians().sin()),
        )?,
        line(at(0.0, 24.0 + belly * 70f64.to_radians().sin()), at(0.0, 0.0))?,
    ]);
    let foot = turned(shapes, foot)?;
    let slope = (WIDE[0] - WIDE[1]) / (SHADE[1] - SHADE[0]);
    let thick = SHEET * slope.hypot(1.0);
    let shade = border([
        line(at(WIDE[0] - thick, SHADE[0]), at(WIDE[0], SHADE[0]))?,
        line(at(WIDE[0], SHADE[0]), at(WIDE[1], SHADE[1]))?,
        line(at(WIDE[1], SHADE[1]), at(WIDE[1] - thick, SHADE[1]))?,
        line(at(WIDE[1] - thick, SHADE[1]), at(WIDE[0] - thick, SHADE[0]))?,
    ]);
    let shade = turned(shapes, shade)?;
    let axis = |z: f64| Axis { origin: Vec3::Z * z, direction: Vec3::Z };
    let low = torus(shapes, &axis(SHADE[0]), WIDE[0] - thick / 2.0, 2.0)?;
    let top = torus(shapes, &axis(SHADE[1]), WIDE[1] - thick / 2.0, 1.8)?;
    let stem = rod(shapes, Vec3::Z * 50.0, Vec3::Z * 168.0, 3.5)?;
    // Three spokes hold the shade at its upper edge.
    let mut spokes = Vec::new();
    for k in 0..3 {
        let (sin, cos) = (TAU * f64::from(k) / 3.0 + FRAC_PI_2).sin_cos();
        let out = Vec3::new(cos, sin, 0.0);
        let at_stem = out * 2.5 + Vec3::Z * (SHADE[1] - 1.5);
        let at_shade = out * (WIDE[1] - thick / 2.0 - 0.3) + Vec3::Z * (SHADE[1] - 1.5);
        spokes.push(rod(shapes, at_stem, at_shade, 1.2)?);
    }
    let spokes = echoes_kernel::join(shapes, &[&stem, &spokes[0], &spokes[1], &spokes[2]])?;
    let knob = sphere(shapes, Vec3::Z * 171.0, 6.0)?;
    let spokes = echoes_kernel::cut(shapes, &spokes, &[&foot, &knob])?;
    Ok(vec![
        ("foot", Look::Blue, foot),
        ("stem", Look::Brass, spokes),
        ("shade", Look::Yellow, shade),
        ("lower bead", Look::Brass, low),
        ("upper bead", Look::Brass, top),
        ("knob", Look::Brass, knob),
    ])
}
