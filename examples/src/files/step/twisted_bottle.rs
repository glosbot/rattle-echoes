// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A twisted bottle: its five bulging sides are free forms, taken through a STEP file and back.

use super::{Named, count, file_of, read_back};
use crate::draw::{at, circle, level, polygon, raise, round_hole};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Frame, Matrix, Result, Shapes, Vec3, join, measure, moved,
    sketch::Border,
    solid::{End, Loft, LoftWays, Section, cone, loft_with},
    turn,
};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "twisted_bottle",
    name: "Twisted perfume bottle",
    about: "A star-shaped bottle whose top is turned against its foot, so its sides wind around it. Such winding faces are free forms, \
            described by splines. The bottle, its shoulder and its cap are written to a STEP file and read again: the \
            free forms come back as they were, not as flat pieces.",
    look_at: "The bottle on the left was drawn, the one on the right came out of the file, with its cap lifted to show \
              the neck. Change the twist, the number of sides and the height.",
    variants: &["read bodies with exact faces, names, colours, parts", "write the same"],
    settings: &[
        Setting::angle("twist", "Twist from bottom to top", 70.0, 30.0, 90.0),
        Setting::count("lobes", "Points of the star", 5, 4, 6),
        Setting::length("height", "Height of the glass", 44.0, 36.0, 52.0),
        Setting::length("lift", "Cap of the read bottle lifted", 14.0, 0.0, 24.0),
    ],
    build,
};

/// How far the sides reach at their middle and at the seams between them, and the radius of the neck.
const TIP: f64 = 17.0;
const VALLEY: f64 = 13.0;
const NECK: f64 = 5.0;

/// The floor plan: a star with blunt points, one for each side.
fn flower(lobes: u32) -> Result<Border> {
    let corner = |k: u32| {
        let angle = PI * f64::from(k) / f64::from(lobes);
        at(angle.cos(), angle.sin()) * if k.is_multiple_of(2) { TIP } else { VALLEY }
    };
    polygon(&(0..2 * lobes).map(corner).collect::<Vec<_>>())
}

/// The glass: straight lines from the floor plan to a copy of it higher up that is turned.
fn glass(shapes: &mut Shapes, lobes: u32, twist: f64, height: f64) -> Result<Body> {
    let borders = [flower(lobes)?];
    let turned = turn(&Axis { origin: Vec3::ZERO, direction: Vec3::Z }, twist)?;
    let above = Frame { origin: Vec3::Z * height, x: turned.x, y: turned.y, z: Vec3::Z };
    let sections = [Section { place: level(0.0), borders: &borders }, Section { place: above, borders: &borders }];
    let step = Loft { sections: &sections, rails: &[], centre_line: None, closed: false, solid: true };
    // One seam is told where it goes, so that the sides really wind instead of finding the nearest one.
    let half = PI / f64::from(lobes);
    let seam = at(half.cos(), half.sin()) * VALLEY;
    let joined = [vec![seam, turned.point(seam) + Vec3::Z * height]];
    loft_with(shapes, &step, &LoftWays { ruled: true, joined: &joined, ..LoftWays::default() })
}

/// A round cap whose hollow underside fits over the neck.
fn cap(shapes: &mut Shapes, low: f64) -> Result<Body> {
    let ring = [circle(Vec3::ZERO, 10.0), round_hole(Vec3::ZERO, NECK + 0.1)];
    let skirt = raise(shapes, &level(low), &ring, 8.0)?;
    let end = |z: f64, radius: f64| End { centre: Vec3::Z * z, radius };
    let top = cone(shapes, end(low + 8.0, 10.0), end(low + 15.0, 7.0))?;
    join(shapes, &[&skirt, &top])
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (twist, lobes) = (values.angle("twist")?, values.count("lobes")?);
    let (height, lift) = (values.number("height")?, values.number("lift")?);
    stage.step("Draw the glass", format!("A star with {lobes} points is swept straight up and turned on the way."));
    let bottle = glass(&mut stage.shapes, lobes, twist, height)?;

    stage.step("Shoulder, neck and cap", "A cone leads in to the neck, and a round cap sits over it.");
    let end = |z: f64, radius: f64| End { centre: Vec3::Z * z, radius };
    let shoulder = cone(&mut stage.shapes, end(height + 0.05, VALLEY - 1.0), end(height + 6.0, NECK + 1.0))?;
    let neck = raise(&mut stage.shapes, &level(height + 6.05), &[circle(Vec3::ZERO, NECK)], 9.0)?;
    let cap = cap(&mut stage.shapes, height + 9.0)?;
    let parts = [
        Named { name: "Glass", look: Look::Green, body: bottle },
        Named { name: "Shoulder", look: Look::Aluminium, body: shoulder },
        Named { name: "Neck", look: Look::Steel, body: neck },
        Named { name: "Cap", look: Look::Brass, body: cap },
    ];
    for part in &parts {
        stage.show(part.name, part.look, part.body.clone())?;
    }

    stage.step("Write and read", "Four parts with their names and colours into a STEP file, and back.");
    let places: Vec<_> = parts.iter().enumerate().map(|(i, p)| (p.name.to_string(), i, Matrix::IDENTITY)).collect();
    let file = file_of(&stage.shapes, &parts, &places)?;
    stage.note("Size of the file", file.len() as f64, "bytes");
    stage.proof("Spline surfaces in the file", count(&file, "B_SPLINE_SURFACE_WITH_KNOTS("), "", f64::from(2 * lobes));
    let back = read_back(&mut stage.shapes, &file)?;
    let drawn = parts.iter().map(|part| measure(&stage.shapes, &part.body)).collect::<Result<Vec<_>>>()?;
    let read = back.iter().map(|one| measure(&stage.shapes, &one.body)).collect::<Result<Vec<_>>>()?;
    let total = |all: &[echoes_kernel::Measure]| all.iter().map(|one| one.volume).sum::<f64>();
    stage.proof("Volume of the read parts", total(&read), "mm³", total(&drawn));
    stage.note("Area of the glass as read", read[0].area, "mm²");
    stage.note("Area of the glass as drawn", drawn[0].area, "mm²");
    for one in back {
        let raised = if one.name == "Cap" { lift } else { 0.0 };
        let shift = Matrix { origin: Vec3::new(52.0, 0.0, raised), ..Matrix::IDENTITY };
        let body = moved(&mut stage.shapes, &one.body, &shift)?;
        stage.show(format!("{} from the file", one.name), one.look, body)?;
    }
    Ok(())
}
