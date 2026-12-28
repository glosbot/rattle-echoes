// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! An orange taken apart: the peel divided from the flesh by a ball, then both divided into slices by planes.

use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Error, Frame, Matrix, Result, Vec3, measure, moved,
    solid::sphere,
    split::{Knife, split},
    turn,
};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "orange",
    name: "Peeled orange",
    about: "A ball is divided by a smaller ball inside it into peel and flesh. Planes through its axis then cut the flesh \
            into slices and the peel into four flaps. Nothing gets lost: the volumes of the parts add up to the ball.",
    look_at: "The peel is folded down and the slices are pulled a little apart. Switch on the whole ball to see where it \
              all came from. Change the number of slices and the thickness of the peel.",
    variants: &["by a solid", "by a plane"],
    settings: &[
        Setting::count("slices", "Pairs of slices", 5, 3, 7),
        Setting::length("peel", "Thickness of the peel", 5.0, 2.0, 9.0),
        Setting::angle("open", "How far the peel is folded down", 62.0, 0.0, 80.0),
        Setting::length("gap", "Room between the slices", 3.0, 0.5, 7.0),
    ],
    build,
};

/// Radius of the whole orange.
const RADIUS: f64 = 40.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (pairs, peel) = (values.count("slices")?, values.number("peel")?);
    let (open, gap) = (values.angle("open")?, values.number("gap")?);
    let inner = RADIUS - peel;

    stage.step("Ball", format!("A ball of {RADIUS} mm radius, the whole fruit."));
    let whole = sphere(&mut stage.shapes, Vec3::ZERO, RADIUS)?;
    stage.before("Whole orange", whole.clone())?;

    stage.step("Peel and flesh", format!("Divided by a ball of {inner} mm radius: inside is flesh, outside is peel."));
    let core = sphere(&mut stage.shapes, Vec3::ZERO, inner)?;
    stage.tool("Ball that divides", core.clone())?;
    let parts = split(&mut stage.shapes, &whole, Knife::Body { body: &core, extend: false })?;
    let [flesh, skin] = <[Body; 2]>::try_from(parts).map_err(|_| Error::broken("not two parts"))?;
    let flesh_volume = 4.0 / 3.0 * PI * inner.powi(3);
    stage.proof("Volume of the flesh", measure(&stage.shapes, &flesh)?.volume, "mm³", flesh_volume);
    let peel_volume = 4.0 / 3.0 * PI * RADIUS.powi(3) - flesh_volume;
    stage.proof("Volume of the peel", measure(&stage.shapes, &skin)?.volume, "mm³", peel_volume);

    stage.step("Slices", format!("{pairs} planes through the upright axis cut the flesh into {} slices.", 2 * pairs));
    // A quarter of a slice, so that no plane runs through the middle of the picture.
    let start = PI / f64::from(2 * pairs);
    let slices = divided(stage, flesh, (0..pairs).map(|n| start + f64::from(n) * PI / f64::from(pairs)))?;
    stage.proof("Number of slices", slices.len() as f64, "", f64::from(2 * pairs));
    for (number, slice) in (1..).zip(slices) {
        let size = measure(&stage.shapes, &slice)?;
        stage.proof(format!("Volume of slice {number}"), size.volume, "mm³", flesh_volume / f64::from(2 * pairs));
        // Each moves away from the axis, so that they do not collide.
        let out = Vec3::new(size.centre.x, size.centre.y, 0.0).unit().unwrap_or(Vec3::X);
        let away = Matrix { origin: out * (gap * f64::from(pairs) / 3.0), ..Matrix::IDENTITY };
        let slice = moved(&mut stage.shapes, &slice, &away)?;
        stage.show(format!("Slice {number}"), Look::Yellow, slice)?;
    }

    stage.step("Flaps", "Two planes cut the peel into four flaps, which are folded down around the lowest point.");
    let flaps = divided(stage, skin, [0.0, PI / 2.0].into_iter())?;
    stage.proof("Number of flaps", flaps.len() as f64, "", 4.0);
    for (number, flap) in (1..).zip(flaps) {
        let size = measure(&stage.shapes, &flap)?;
        stage.proof(format!("Volume of flap {number}"), size.volume, "mm³", peel_volume / 4.0);
        let out = Vec3::new(size.centre.x, size.centre.y, 0.0).unit().unwrap_or(Vec3::X);
        let foot = Vec3::Z * -RADIUS;
        let hinge = Axis { origin: foot, direction: Vec3::Z.cross(out) };
        let fold = turn(&hinge, open % TAU)?;
        let mut flap = moved(&mut stage.shapes, &flap, &fold)?;
        let away = Matrix { origin: out * (gap * f64::from(pairs) / 3.0 + 3.0), ..Matrix::IDENTITY };
        flap = moved(&mut stage.shapes, &flap, &away)?;
        stage.show(format!("Peel {number}"), Look::Copper, flap)?;
    }
    Ok(())
}

/// Every part of the body between planes through the z axis at these angles.
fn divided(stage: &mut Stage, body: Body, angles: impl Iterator<Item = f64>) -> Result<Vec<Body>> {
    let mut parts = vec![body];
    for angle in angles {
        let normal = Vec3::new(-angle.sin(), angle.cos(), 0.0);
        let plane = Frame::around(Vec3::ZERO, normal).ok_or_else(|| Error::argument("a plane without a normal"))?;
        let mut next = Vec::new();
        for part in &parts {
            next.extend(split(&mut stage.shapes, part, Knife::Plane(&plane))?);
        }
        parts = next;
    }
    Ok(parts)
}
