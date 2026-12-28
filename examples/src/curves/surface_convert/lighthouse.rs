// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A lighthouse twice: once from a cone, a ring, a cylinder and a ball, once from the same shapes written as spline
//! surfaces, with their control points.

use super::{net, sheet};
use crate::draw::{block, rod, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Error, Frame, Result, Vec3, cut,
    solid::{End, cone, sphere, torus},
    surface::{SplineSurface, Surface, patches::as_spline},
};
use std::f64::consts::{FRAC_PI_2, PI, TAU};
use std::sync::Arc;

pub(super) const EXAMPLE: Example = Example {
    key: "lighthouse",
    name: "Lighthouse from round shapes and from splines",
    about: "A model lighthouse: a cone for the tower, a ring for the gallery, a cylinder for the lamp and half a ball \
            for the roof. Beside it stands the same lighthouse, but the operation has written each of these shapes as \
            a spline surface. The shape is the same to the last digit. Now it has control points, so it can be bent, \
            cut and joined like any free form.",
    look_at: "Left the round shapes as they were drawn, right the splines with their nets of control points. The \
              corners of the nets lie outside the surfaces: a spline circle is steered by a square around it. Change \
              the stripes, or float the parts higher apart to see each net by itself.",
    variants: &["cylinder, cone, ball and ring as a spline"],
    settings: &[
        Setting::count("stripes", "Stripes of the tower", 4, 2, 7),
        Setting::length("height", "Height of the tower", 110.0, 80.0, 140.0),
        Setting::length("apart", "Gap between the floating parts", 16.0, 2.0, 30.0),
        Setting::switch("nets", "Show the control points", true),
    ],
    build,
};

/// The tower at its foot and top; the gallery ring; the lamp room; the roof. All radii.
const FOOT: f64 = 27.0;
const NECK: f64 = 16.0;
const RING: (f64, f64) = (21.0, 4.0);
const LAMP: (f64, f64) = (14.0, 24.0);
const ROOF: f64 = 17.0;
/// Where the two lighthouses stand, and the height of the rock below them.
const PLACES: f64 = 62.0;
const ROCK: f64 = 8.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let stripes = values.count("stripes")?;
    let (height, apart, nets) = (values.number("height")?, values.number("apart")?, values.is_on("nets")?);
    // Where each part begins, one gap above the one below
    let ring = ROCK + height + apart + RING.1;
    let lamp = ring + RING.1 + apart;
    let roof = lamp + LAMP.1 + apart;

    stage.step("Rocks", "Two flat rocks of 46 mm radius, one for each lighthouse.");
    let mut rocks = Vec::new();
    for x in [-PLACES, PLACES] {
        let at = |z: f64| Vec3::new(x, 0.0, z);
        rocks.push(cone(
            &mut stage.shapes,
            End { centre: at(0.0), radius: 46.0 },
            End { centre: at(ROCK - 0.2), radius: 40.0 },
        )?);
    }
    stage.show("Rocks", Look::Grey, together(&rocks)?)?;

    stage.step("Round shapes", "Left: a cone, a ring, a cylinder and a ball, each exact.");
    let at = |z: f64| Vec3::new(-PLACES, 0.0, z);
    let tower = cone(
        &mut stage.shapes,
        End { centre: at(ROCK), radius: FOOT },
        End { centre: at(ROCK + height), radius: NECK },
    )?;
    stage.show("Tower, round", Look::White, tower)?;
    let gallery = torus(&mut stage.shapes, &Axis { origin: at(ring), direction: Vec3::Z }, RING.0, RING.1)?;
    stage.show("Gallery, round", Look::Black, gallery)?;
    let room = rod(&mut stage.shapes, at(lamp), at(lamp + LAMP.1), LAMP.0)?;
    stage.show("Lamp room, round", Look::Yellow, room)?;
    let ball = sphere(&mut stage.shapes, at(roof), ROOF)?;
    let lower = block(
        &mut stage.shapes,
        at(roof - ROOF - 1.0) - Vec3::new(20.0, 20.0, 0.0),
        at(roof) + Vec3::new(20.0, 20.0, 0.0),
    )?;
    let ball = cut(&stage.shapes, &ball, &[&lower])?;
    stage.show("Roof, round", Look::Red, ball)?;

    stage.step("The same as splines", "Right: each shape is written as a spline surface, with the same sizes.");
    let frame = |z: f64| Frame { origin: Vec3::new(PLACES, 0.0, z), ..Frame::WORLD };
    let lean = ((NECK - FOOT) / height).atan();
    let shapes = [
        ("tower", Surface::Cone { frame: frame(ROCK), radius: FOOT, half_angle: lean }, (0.0, height)),
        ("gallery", Surface::Torus { frame: frame(ring), major: RING.0, minor: RING.1 }, (0.0, TAU)),
        ("lamp room", Surface::Cylinder { frame: frame(lamp), radius: LAMP.0 }, (0.0, LAMP.1)),
        ("roof", Surface::Sphere { frame: frame(roof), radius: ROOF }, (0.0, FRAC_PI_2)),
    ];
    // The areas by the formulas of school
    let areas = [
        PI * (FOOT + NECK) * height.hypot(FOOT - NECK),
        4.0 * PI * PI * RING.0 * RING.1,
        TAU * LAMP.0 * LAMP.1,
        TAU * ROOF * ROOF,
    ];
    let mut splines = Vec::new();
    let mut off = 0.0f64;
    for ((name, round, v), area) in shapes.into_iter().zip(areas) {
        let spline = as_spline(&round, (0.0, TAU), v)?;
        let drawn = Surface::Spline(Arc::new(spline.clone()));
        let measured = drawn.area(spline.domain_u(), spline.domain_v());
        stage.proof(format!("Area of the spline {name}"), measured, "mm²", area);
        for i in 0..=24 {
            for j in 0..=8 {
                let v = v.0 + (v.1 - v.0) * f64::from(j) / 8.0;
                let p = drawn.point(TAU * f64::from(i) / 24.0, v);
                off = off.max(round.nearest(p).distance.abs());
            }
        }
        splines.push(spline);
    }
    stage.proof("Largest distance of spline points from the round shapes", off, "mm", 0.0);
    let [tower, gallery, room, dome] =
        <[SplineSurface; 4]>::try_from(splines).map_err(|_| Error::broken("four shapes"))?;
    let mut rest = tower.clone();
    let (mut red, mut white) = (Vec::new(), Vec::new());
    for stripe in 0..stripes {
        let band = if stripe + 1 < stripes {
            let (below, above) = rest.split_v(height * f64::from(stripe + 1) / f64::from(stripes));
            rest = above;
            below
        } else {
            rest.clone()
        };
        let band = sheet(stage, band)?;
        if stripe % 2 == 0 { red.push(band) } else { white.push(band) }
    }
    for (number, band) in red.into_iter().enumerate() {
        stage.show(format!("Tower spline, red stripe {}", number + 1), Look::Red, band)?;
    }
    for (number, band) in white.into_iter().enumerate() {
        stage.show(format!("Tower spline, white stripe {}", number + 1), Look::White, band)?;
    }
    for (name, look, spline) in [("Gallery spline", Look::Black, &gallery), ("Lamp room spline", Look::Yellow, &room)] {
        let body = sheet(stage, spline.clone())?;
        stage.show(name, look, body)?;
    }
    let body = sheet(stage, dome.clone())?;
    stage.show("Roof spline", Look::Red, body)?;

    stage.step("Control points", "Balls and bars show the points that steer each spline surface.");
    if nets {
        for (name, spline) in
            [("the tower", &tower), ("the gallery", &gallery), ("the lamp room", &room), ("the roof", &dome)]
        {
            net(stage, name, spline, Vec3::ZERO, 3.2)?;
        }
    }
    stage.note("Points of the ring as a spline", gallery.points.len() as f64, "");
    Ok(())
}
