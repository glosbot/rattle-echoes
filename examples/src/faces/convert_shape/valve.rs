// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A valve body from another program that writes splines only: its simple surfaces are found again.

use super::{alone, shifted};
use crate::draw::rod;
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Edge, Result, Vec3,
    convert::{self, recognised, splines},
    cut,
    edge::{Radius, Rounding, fillet},
    file::exact,
    join,
    solid::{End, cone, sphere},
    surface::Surface,
    topology,
};
use std::f64::consts::TAU;

pub(super) const EXAMPLE: Example = Example {
    key: "valve",
    name: "Valve body from a spline file",
    about: "Some programs write every face as a spline. Such a valve body looks right, but no face knows that it is a \
            bore, so nothing can be measured or bored to size. Each face is compared with the simple shapes and gets the \
            name and sizes it really has.",
    look_at: "Grey stands the body with splines only. In front each colour is one kind that was found: blue \
              planes, green cylinders, yellow cones, a red ball and white rings. Hide one kind to look inside.",
    variants: &[
        "NURBS faces recognised as planes, cylinders, cones, balls, rings",
        "all faces as NURBS or Bezier patches",
    ],
    settings: &[
        Setting::length("bore", "Diameter of the bore", 13.0, 8.0, 17.0),
        Setting::length("ball", "Radius of the housing", 18.0, 16.5, 21.0),
        Setting::length("rounding", "Rounding behind the flanges", 2.0, 1.5, 2.5),
        Setting::count("bolts", "Bolt holes", 4, 4, 8),
    ],
    build,
};

/// Half the length, radius and thickness of the flanges, radius of the pipe, radius of the ring of bolts.
const HALF: f64 = 37.0;
const FLANGE: f64 = 20.0;
const THICK: f64 = 5.5;
const PIPE: f64 = 11.5;
const BOLTS: f64 = 16.0;

/// The name of a kind of surface, its look, and how it is told.
type Kind = (&'static str, Look, fn(&Surface) -> bool);

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (bore, ball) = (values.number("bore")? / 2.0, values.number("ball")?);

    stage.step("Valve body", "A ball housing with a pipe through it, two flanges and a neck for the spindle.");
    let shapes = &mut stage.shapes;
    let x = |at: f64| Vec3::X * at;
    let mut pieces = vec![sphere(shapes, Vec3::ZERO, ball)?, rod(shapes, x(-HALF + 1.0), x(HALF - 1.0), PIPE)?];
    for side in [-1.0, 1.0] {
        pieces.push(rod(shapes, x(side * HALF), x(side * (HALF - THICK)), FLANGE)?);
    }
    let foot = End { centre: Vec3::Z * (ball - 4.0), radius: 10.0 };
    pieces.push(cone(shapes, foot, End { centre: Vec3::Z * (ball + 8.0), radius: 6.5 })?);
    let whole = join(shapes, &pieces.iter().collect::<Vec<_>>())?;
    let mut holes = vec![rod(shapes, x(-HALF - 1.0), x(HALF + 1.0), bore)?];
    holes.push(rod(shapes, Vec3::ZERO, Vec3::Z * (ball + 9.0), 3.0)?);
    let bolts = values.count("bolts")?;
    for side in [-1.0, 1.0] {
        for bolt in 0..bolts {
            let (y, z) = (TAU * (f64::from(bolt) + 0.5) / f64::from(bolts)).sin_cos();
            let at = Vec3::new(0.0, y, z) * BOLTS;
            holes.push(rod(shapes, x(side * (HALF - THICK - 1.0)) + at, x(side * (HALF + 1.0)) + at, 1.75)?);
        }
    }
    let body = cut(shapes, &whole, &holes.iter().collect::<Vec<_>>())?;
    let parts = topology(shapes, &body)?;
    let is_inner = |edge: &Edge| {
        let p = edge.curve.start_point();
        ((p.x.abs() - HALF + THICK).abs() < 1e-6) && (p.y.hypot(p.z) - PIPE).abs() < 1e-6
    };
    let edges = (0..).zip(&parts.edges).filter(|(_, edge)| is_inner(edge)).map(|(number, _)| number).collect();
    let radius = Radius::Constant(values.number("rounding")?);
    let rounding = Rounding { edges, radius, smooth: false };
    let body = fillet(&mut stage.shapes, &body, &parts, &[rounding], true)?;

    stage.step("Splines only", "The way it comes from the other program: planes, bores and all as spline surfaces.");
    let known = convert::exact(&stage.shapes, &body)?;
    let file = splines(&known)?;
    let grey = convert::body(&mut stage.shapes, &file)?;
    let grey = shifted(&mut stage.shapes, &grey, Vec3::Y * 62.0)?;
    stage.show("Body from the file", Look::Grey, grey)?;

    stage.step("Recognised", "Each face gets its simple surface back, when it lies within 0.000001 mm of one.");
    let found = recognised(&file, 1e-6)?;
    let farthest = found.faces.iter().map(|(_, gap)| *gap).fold(0.0, f64::max);
    stage.proof("Farthest from its spline", farthest, "mm", 0.0);
    let kinds: [Kind; 5] = [
        ("Planes", Look::Blue, |s| matches!(s, Surface::Plane { .. })),
        ("Cylinders", Look::Green, |s| matches!(s, Surface::Cylinder { .. })),
        ("Cones", Look::Yellow, |s| matches!(s, Surface::Cone { .. })),
        ("Balls", Look::Red, |s| matches!(s, Surface::Sphere { .. })),
        ("Rings", Look::White, |s| matches!(s, Surface::Torus { .. })),
    ];
    for (name, look, is_one) in kinds {
        let own = |body: &exact::Body| -> Vec<usize> {
            (0..body.faces.len()).filter(|&k| is_one(&body.faces[k].surface)).collect()
        };
        let faces = own(&found.body);
        stage.proof(format!("{name} found"), faces.len() as f64, "", own(&known).len() as f64);
        let sheet = alone(&mut stage.shapes, &found.body, &faces)?;
        stage.show(name, look, sheet)?;
    }
    Ok(())
}
