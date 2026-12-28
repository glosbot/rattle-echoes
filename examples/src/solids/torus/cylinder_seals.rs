// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A hydraulic cylinder cut open. Every seal is a ring in a groove, and both lifting eyes are rings too.

use crate::draw::block;
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Result, Shapes, Vec3, cut, join, measure,
    solid::{End, cone, torus},
};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "cylinder_seals",
    name: "Hydraulic cylinder with seal rings",
    about: "A hydraulic cylinder in section. Round seal rings lie in grooves: two in the piston, one in the head and a \
            thin wiper at its mouth. At both ends a thick ring is the eye by which the cylinder is mounted.",
    look_at: "Look at the small round sections of the seals at the cut face. Move the piston, and change the thickness \
              of the seal cord: grooves and rings follow.",
    variants: &["whole"],
    settings: &[
        Setting::length("travel", "How far the rod is out", 50.0, 0.0, 90.0),
        Setting::length("bore", "Diameter of the piston", 60.0, 50.0, 70.0),
        Setting::length("cord", "Thickness of the seal cord", 6.0, 4.0, 7.0),
        Setting::switch("cut", "Cut the front half away", true),
    ],
    build,
};

/// The radius of the rod, and the length of the barrel inside.
const ROD: f64 = 14.0;
const INSIDE: f64 = 140.0;
/// The lengths of the piston and of the head.
const PISTON: f64 = 36.0;
const HEAD: f64 = 34.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (travel, radius) = (values.number("travel")?, values.number("bore")? / 2.0);
    let (cord, open) = (values.number("cord")? / 2.0, values.is_on("cut")?);
    // The barrel reaches from x = 0 to where the head ends.
    let end = INSIDE + HEAD;
    let piston_at = 6.0 + travel;
    // Grooves are a little wider than the cord, so that the ring has room to roll.
    let wide = 2.8 * cord;

    stage.step("Rings", "Each seal is one ring: the circle it follows, and the thickness of its cord.");
    let groove = radius - 2.0 * cord;
    let mut seals = Vec::new();
    for offset in [8.0, PISTON - 8.0] {
        seals.push(ring(&mut stage.shapes, piston_at + offset, radius - cord, cord)?);
    }
    seals.push(ring(&mut stage.shapes, INSIDE + 12.0, ROD + cord, cord)?);
    seals.push(ring(&mut stage.shapes, end - 4.0, ROD + 1.5, 1.5)?);
    let volume = measure(&stage.shapes, &seals[0])?.volume;
    stage.proof("Rubber in one piston seal", volume, "mm³", 2.0 * PI * PI * (radius - cord) * cord * cord);

    stage.step("Piston and rod", "A round piston with two grooves, on a rod with an eye at its end.");
    let shapes = &mut stage.shapes;
    let body = along(shapes, piston_at, piston_at + PISTON, radius)?;
    let mut grooves = Vec::new();
    for offset in [8.0, PISTON - 8.0] {
        let middle = piston_at + offset;
        let outer = along(shapes, middle - wide / 2.0, middle + wide / 2.0, radius + 1.0)?;
        let inner = along(shapes, middle - wide / 2.0 - 1.0, middle + wide / 2.0 + 1.0, groove)?;
        grooves.push(cut(shapes, &outer, &[&inner])?);
    }
    let body = cut(shapes, &body, &grooves.iter().collect::<Vec<_>>())?;
    let tip = piston_at + PISTON + INSIDE + HEAD - 20.0;
    let rod = along(shapes, piston_at + PISTON, tip, ROD)?;
    let eye = eye(shapes, tip + 17.0)?;
    let piston = join(shapes, &[&body, &rod, &eye])?;

    stage.step("Barrel and head", "A tube with a closed back, and a head that guides the rod and holds its two seals.");
    let shapes = &mut stage.shapes;
    let tube = along(shapes, -18.0, end, radius + 9.0)?;
    let back = self::eye(shapes, -18.0 - 17.0)?;
    let whole = join(shapes, &[&tube, &back])?;
    let hollow = along(shapes, 0.0, end + 1.0, radius)?;
    let mut tools = vec![hollow];
    // Two openings for the oil, one at each end.
    for x in [16.0, INSIDE - 14.0] {
        let ends = [0.0, radius + 20.0].map(|z| End { centre: Vec3::new(x, 0.0, z), radius: 5.0 });
        tools.push(cone(shapes, ends[0], ends[1])?);
    }
    let barrel = cut(shapes, &whole, &tools.iter().collect::<Vec<_>>())?;
    let cap = along(shapes, INSIDE, end, radius)?;
    let way = along(shapes, INSIDE - 1.0, end + 1.0, ROD)?;
    let middle = INSIDE + 12.0;
    let seal_room = along(shapes, middle - wide / 2.0, middle + wide / 2.0, ROD + 2.0 * cord)?;
    let lip = ring(shapes, end - 4.0, ROD + 1.5, 1.5)?;
    let head = cut(shapes, &cap, &[&way, &seal_room, &lip])?;

    let front = block(shapes, Vec3::new(-100.0, -200.0, -200.0), Vec3::new(500.0, 0.0, 200.0))?;
    let mut parts =
        vec![("Barrel", Look::Blue, barrel), ("Head", Look::Aluminium, head), ("Piston and rod", Look::Steel, piston)];
    let names = ["Piston seal 1", "Piston seal 2", "Rod seal", "Wiper"];
    for (name, seal) in names.into_iter().zip(seals) {
        parts.push((name, if name == "Wiper" { Look::Yellow } else { Look::Red }, seal));
    }
    // Of the piston and its rod only the piston is opened: the whole rod shows that the seals go around it.
    let half = block(
        &mut stage.shapes,
        Vec3::new(piston_at - 1.0, -200.0, -200.0),
        Vec3::new(piston_at + PISTON, 0.0, 200.0),
    )?;
    for (name, look, body) in parts {
        let knife = if name == "Piston and rod" { &half } else { &front };
        let body = if open { cut(&stage.shapes, &body, &[knife])? } else { body };
        stage.show(name, look, body)?;
    }
    Ok(())
}

/// A seal or a wiper around the axis of the cylinder, which is the x axis.
fn ring(shapes: &mut Shapes, x: f64, major: f64, minor: f64) -> Result<Body> {
    torus(shapes, &Axis { origin: Vec3::X * x, direction: Vec3::X }, major, minor)
}

/// The mounting eye: a thick ring that one looks through from the front.
fn eye(shapes: &mut Shapes, x: f64) -> Result<Body> {
    torus(shapes, &Axis { origin: Vec3::X * x, direction: Vec3::Y }, 16.0, 7.0)
}

/// A cylinder on the axis.
fn along(shapes: &mut Shapes, from: f64, to: f64, radius: f64) -> Result<Body> {
    let ends = [from, to].map(|x| End { centre: Vec3::X * x, radius });
    cone(shapes, ends[0], ends[1])
}
