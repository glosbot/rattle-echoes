// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A shelf bracket milled from an old stock of L profiles: balls lie over its bevels and stepped corner.

use super::{flat, painted};
use crate::draw::{at, polygon, raise, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Frame, Matrix, Result, Vec3, cut, edge::round_between, face::open_face, measure, moved, topology,
};
use std::f64::consts::{FRAC_PI_4, PI};

pub(super) const EXAMPLE: Example = Example {
    key: "shelf_bracket",
    name: "Shelf bracket",
    about: "A bracket for a shelf, sawn from a profile that has a stepped inner corner and bevels at the other corners. \
            A ball rolls between the two faces beside each of them, which do not touch each other. The steps and bevels \
            go away under it and the corner is one smooth round, as if it had been drawn so.",
    look_at: "On the left, yellow is what goes away; in the middle, red is what the balls leave behind; on the right the \
              bracket as it is. The stepped inner corner gets material, the bevels lose some. No edge had to be chosen, only the two faces beside each corner.",
    variants: &["between two faces that do not touch"],
    settings: &[
        Setting::length("inner", "Radius of the inner corner", 9.0, 5.0, 12.0),
        Setting::length("heel", "Radius of the heel", 12.0, 5.0, 14.0),
        Setting::length("bevel", "Size of the old bevels and step", 3.0, 1.0, 3.5),
        Setting::length("width", "Width", 34.0, 24.0, 50.0),
    ],
    build,
};

/// The length of the foot, the height of the wall, the thickness of both, the radius at the two ends, and of the screws.
const FOOT: f64 = 56.0;
const WALL: f64 = 58.0;
const THICK: f64 = 10.0;
const END: f64 = 3.5;
const SCREW: f64 = 3.5;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (inner, heel) = (values.number("inner")?, values.number("heel")?);
    let (c, width) = (values.number("bevel")?, values.number("width")?);
    let t = THICK;

    stage.step(
        "Profile",
        format!(
            "An L of {t} mm, {width} mm wide, with a stair of {c} mm in its corner and bevels of {c} mm elsewhere."
        ),
    );
    let outline = polygon(&[
        at(c, 0.0),
        at(FOOT, 0.0),
        at(FOOT, t - c),
        at(FOOT - c, t),
        at(t + c, t),
        at(t + c, t + c / 2.0),
        at(t + c / 2.0, t + c / 2.0),
        at(t + c / 2.0, t + c),
        at(t, t + c),
        at(t, WALL - c),
        at(t - c, WALL),
        at(c, WALL),
        at(0.0, WALL - c),
        at(0.0, c),
    ])?;
    let shapes = &mut stage.shapes;
    let upright = Frame { origin: Vec3::Y * (width / 2.0), x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let profile = raise(shapes, &upright, &[outline], width)?;
    let mut drills = Vec::new();
    for y in [-width / 4.0, width / 4.0] {
        drills.push(rod(shapes, Vec3::new(41.0, y, -1.0), Vec3::new(41.0, y, t + 1.0), SCREW)?);
        drills.push(rod(shapes, Vec3::new(-1.0, y, 41.0), Vec3::new(t + 1.0, y, 41.0), SCREW)?);
    }
    let raw = cut(shapes, &profile, &drills.iter().collect::<Vec<_>>())?;

    stage.step(
        "Balls between faces",
        format!(
            "Five times two faces are named: {inner} mm in the corner, {heel} mm at the heel, {END} mm at the toe and at \
             both edges of the top. What lies between each pair goes."
        ),
    );
    let first = stage.shapes.surfaces.len();
    let (x, z) = (Vec3::X, Vec3::Z);
    let pairs = [
        ((z, t), (x, t), inner),
        ((-x, 0.0), (-z, 0.0), heel),
        ((x, FOOT), (z, t), END),
        ((x, t), (z, WALL), END),
        ((-x, 0.0), (z, WALL), END),
    ];
    let mut body = raw.clone();
    for (one, other, radius) in pairs {
        let faces = topology(&stage.shapes, &body)?;
        let one = flat(&stage.shapes, &faces, one.0, one.1)?;
        let other = flat(&stage.shapes, &faces, other.0, other.1)?;
        body = round_between(&mut stage.shapes, &body, &faces, &[one], &[other], radius)?;
    }
    let last = stage.shapes.surfaces.len();

    // Yellow is every face of the profile whose surface is no longer in the bracket
    let marked = gone(stage, &raw, &body)?;
    let away = Vec3::X * -78.0;
    for (name, look, skin) in [("goes away", Look::Yellow, marked.0), ("stays", Look::Grey, marked.1)] {
        let aside = Matrix { origin: away, ..Matrix::IDENTITY };
        let skin = moved(&mut stage.shapes, &skin, &aside)?;
        stage.show(format!("Profile as it was: {name}"), look, skin)?;
    }
    painted(stage, "Bracket", &body, Vec3::ZERO, Look::Aluminium, &[("new faces", Look::Red, first..last)])?;

    stage.step("The finished bracket", "The same bracket as one solid, beside the two coloured ones.");
    let by = Matrix { origin: Vec3::X * 78.0, ..Matrix::IDENTITY };
    let solid = moved(&mut stage.shapes, &body, &by)?;
    stage.show("Bracket", Look::Blue, solid)?;

    // By hand: the area of the L, plus or minus what each ball takes of a square corner, times the width, less the holes
    let k = 1.0 - FRAC_PI_4;
    let area = t * (FOOT + WALL - t) + k * (inner * inner - heel * heel - 3.0 * END * END);
    let expected = area * width - 4.0 * PI * SCREW * SCREW * t;
    stage.proof("Volume of the bracket", measure(&stage.shapes, &body)?.volume, "mm³", expected);
    Ok(())
}

/// The faces of the first body whose surfaces the second one has no more, and all others, each as a skin.
fn gone(stage: &Stage, raw: &Body, made: &Body) -> Result<(Body, Body)> {
    let [old, new] = [raw, made].map(|body| topology(&stage.shapes, body));
    let (old, new) = (old?, new?);
    let stays = |face: u32| {
        let own = old.faces[face as usize].surface;
        new.faces.iter().any(|other| other.surface == own)
    };
    let (kept, lost): (Vec<u32>, Vec<u32>) = (0..old.faces.len() as u32).partition(|face| stays(*face));
    Ok((open_face(raw, &old, &kept)?, open_face(raw, &old, &lost)?))
}
