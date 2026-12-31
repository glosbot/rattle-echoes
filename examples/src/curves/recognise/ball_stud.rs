// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A ball stud whose walls are splines: which of them are still a plane, a cylinder, a cone, a ball or a ring?

use crate::draw::{arc, at, border, dots, line, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Error, Frame, Matrix, Result, Shapes, Vec3,
    convert::{self, recognise},
    curve::{Curve, Segment, Spline},
    file::exact,
    moved,
    solid::{Revolve, revolve},
    surface::Surface,
};
use std::f64::consts::{FRAC_PI_2, PI, TAU};
use std::sync::Arc;

pub(super) const EXAMPLE: Example = Example {
    key: "ball_stud",
    name: "Worn ball stud",
    about: "The ball stud of a steering rod was measured and comes back as spline surfaces. Asked for its simple shape, \
            each wall answers with a plane, a cylinder, a cone, a ball or a ring and its sizes, or says that it is none \
            of them. A ball worn flat by a few hundredths is no ball any more.",
    look_at: "Left the measured stud. Right its walls apart, coloured by what was found: blue planes, green cylinder, \
              yellow cone, white ring, red ball. Black is a wall without a name. Set the wear to 0, or allow a larger \
              distance, and the ball turns red.",
    variants: &["a NURBS surface that is a plane, cylinder, cone, ball or ring"],
    settings: &[
        Setting::factor("wear", "Wear at the top in mm", 0.4, 0.0, 1.5),
        Setting::factor("within", "Distance allowed in mm", 0.1, 0.05, 1.0),
        Setting::length("ball", "Radius of the ball", 16.0, 14.0, 20.0),
        Setting::length("gap", "Walls apart by", 9.0, 5.0, 14.0),
    ],
    build,
};

/// The stud from below: radius of the pin, its height, height and upper radius of the taper, radius of the neck and its
/// hollow.
const PIN: f64 = 7.0;
const PIN_TOP: f64 = 22.0;
const TAPER_TOP: f64 = 50.0;
const TAPER: f64 = 11.0;
const HOLLOW: f64 = 4.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (wear, within) = (values.number("wear")?, values.number("within")?);
    let (radius, gap) = (values.number("ball")?, values.number("gap")?);

    stage.step("Stud", "Pin, taper, hollow neck and ball, turned around one axis.");
    let neck = TAPER - 2.0;
    let above = TAPER_TOP + 2.0 * HOLLOW;
    let middle = above + (radius * radius - neck * neck).sqrt();
    // The worn ball: an arc in 24 steps whose upper half is lower by a part of the wear
    let low = (above - middle).atan2(neck);
    let steps = 24;
    let places: Vec<Vec3> = (0..=steps)
        .map(|k| {
            let angle = low + (FRAC_PI_2 - low) * k as f64 / steps as f64;
            let flat = wear * angle.sin().max(0.0).powi(3);
            at(if k == steps { 0.0 } else { radius * angle.cos() }, middle + radius * angle.sin() - flat)
        })
        .collect();
    let mut ways = vec![None; places.len()];
    ways[0] = Some(at(-low.sin(), low.cos()));
    ways[steps] = Some(-Vec3::X);
    let worn = Spline::through_with(&places, false, &ways)?;
    let (start, end) = worn.domain();
    let worn = Segment { curve: Curve::Spline(Arc::new(worn)), start, end };
    let top = places[steps];
    let outline = border([
        line(at(0.0, 0.0), at(PIN, 0.0))?,
        line(at(PIN, 0.0), at(PIN, PIN_TOP))?,
        line(at(PIN, PIN_TOP), at(TAPER, TAPER_TOP))?,
        line(at(TAPER, TAPER_TOP), at(neck, TAPER_TOP))?,
        arc(at(neck, TAPER_TOP + HOLLOW), HOLLOW, -FRAC_PI_2, -FRAC_PI_2 - PI),
        worn,
        line(top, at(0.0, 0.0))?,
    ]);
    let place = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    let step = Revolve { place, borders: &[outline], axis, start: 0.0, end: TAU, solid: true };
    let stud = revolve(&mut stage.shapes, &step)?;
    let file = convert::splines(&convert::exact(&stage.shapes, &stud)?)?;
    let aside = Matrix { origin: Vec3::X * -3.5 * radius, ..Matrix::IDENTITY };
    let left = moved(&mut stage.shapes, &stud, &aside)?;
    stage.show("Measured stud", Look::Steel, left)?;

    stage.step("Asked wall by wall", "Each spline surface is compared with the five simple shapes.");
    let mut order: Vec<(f64, usize)> = Vec::new();
    for face in 0..file.faces.len() {
        let wall = wall(&mut stage.shapes, &file, face)?;
        order.push((echoes_kernel::measure(&stage.shapes, &wall)?.centre.z, face));
    }
    order.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut marks = Vec::new();
    let mut names = Vec::new();
    for (place, (_, face)) in order.into_iter().enumerate() {
        let known = recognise::surface(&file.faces[face].surface, within)?;
        let up = Vec3::Z * (gap * place as f64);
        let (name, look, centre) = match known.as_ref().map(|known| &known.shape) {
            Some(Surface::Plane { .. }) => ("Plane", Look::Blue, None),
            Some(Surface::Cylinder { radius, .. }) => {
                stage.proof("Radius of the pin", *radius, "mm", PIN);
                ("Cylinder", Look::Green, None)
            }
            Some(Surface::Cone { half_angle, .. }) => {
                let slope = (TAPER - PIN).atan2(TAPER_TOP - PIN_TOP).to_degrees();
                stage.proof("Half the angle of the taper", half_angle.abs().to_degrees(), "deg", slope);
                ("Cone", Look::Yellow, None)
            }
            Some(Surface::Sphere { frame, radius: found }) => {
                stage.note("Radius of the ball that was found", *found, "mm");
                ("Ball", Look::Red, Some(frame.origin))
            }
            Some(Surface::Torus { minor, .. }) => {
                stage.proof("Radius of the hollow", *minor, "mm", HOLLOW);
                ("Ring", Look::White, None)
            }
            _ => ("Without a name", Look::Black, None),
        };
        if let Some(known) = &known
            && name == "Ball"
        {
            stage.note("The ball lies off its wall by at most", known.gap, "mm");
        }
        names.push(name);
        let wall = wall(&mut stage.shapes, &file, face)?;
        let wall = moved(&mut stage.shapes, &wall, &Matrix { origin: up, ..Matrix::IDENTITY })?;
        stage.show(format!("{name} {}", place + 1), look, wall)?;
        marks.extend(centre.map(|p| p + up));
    }
    stage.proof(
        "Walls with a name below the ball",
        names[..5].iter().filter(|n| **n != "Without a name").count() as f64,
        "",
        5.0,
    );

    stage
        .step("Axis and centre", "What a spline does not tell: where the axis runs and where the ball has its centre.");
    let line = [line(Vec3::Z * -8.0, Vec3::Z * (top.y + 6.0 * gap))?];
    let axis = wires(&mut stage.shapes, &line, 0.8)?;
    stage.mark("Axis", axis)?;
    if !marks.is_empty() {
        let centre = dots(&mut stage.shapes, &marks, 3.0)?;
        stage.mark("Centre of the ball", centre)?;
    }
    Ok(())
}

/// One face of a body as a surface body.
fn wall(shapes: &mut Shapes, body: &exact::Body, face: usize) -> Result<Body> {
    let mut sheet = exact::Body { faces: vec![body.faces[face].clone()], solid: false, ..body.clone() };
    sheet.shells = vec![exact::Shell { closed: false, faces: vec![0] }];
    if sheet.faces.is_empty() {
        return Err(Error::argument("no face"));
    }
    convert::body(shapes, &sheet)
}
