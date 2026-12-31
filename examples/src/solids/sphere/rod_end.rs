// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A rod end: an eye with a round socket, in which a ring turns whose outside is a zone of a ball.

use crate::draw::{circle, polygon, raise, rod, round_hole};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Frame, Matrix, Result, Shapes, Vec3, cut, intersect, join, measure, moved,
    solid::{half_space, sphere, sphere_part},
};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "rod_end",
    name: "Rod end with a swivelling ring",
    about: "A joint at the end of a push rod. The ring inside is a zone of a ball, the part between two parallel planes, \
            with a bore for a bolt. So it can lean in its socket to every side and still carries.",
    look_at: "On the right the same joint is cut open; the ring there is half a zone, made with an angle of 180 degrees. \
              Lean the ring and make it wider.",
    variants: &["a slice or a zone of it"],
    settings: &[
        Setting::angle("lean", "Lean of the ring", 11.0, 0.0, 14.0),
        Setting::length("radius", "Radius of the ball", 20.0, 18.0, 24.0),
        Setting::length("width", "Width of the ring", 22.0, 18.0, 24.0),
        Setting::length("bore", "Radius of the bore", 9.0, 6.0, 11.0),
    ],
    build,
};

/// Width of the eye, the wall around the socket, the play in it, and the length of the shank from the middle.
const EYE: f64 = 14.0;
const WALL: f64 = 8.0;
const PLAY: f64 = 0.1;
const SHANK: f64 = 82.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (lean, radius) = (values.angle("lean")?, values.number("radius")?);
    let (width, bore) = (values.number("width")?, values.number("bore")?);

    stage.step("Eye", "A thick disc with a shank, hollowed out by a ball that is a tenth of a millimetre larger.");
    let across = |y: f64| Frame { origin: Vec3::Y * y, x: Vec3::X, y: -Vec3::Z, z: Vec3::Y };
    let disc = raise(&mut stage.shapes, &across(-EYE / 2.0), &[circle(Vec3::ZERO, radius + WALL)], EYE)?;
    let neck = rod(&mut stage.shapes, Vec3::Z * -(radius + 3.0), Vec3::Z * -(radius + 20.0), 9.0)?;
    let shank = rod(&mut stage.shapes, Vec3::Z * -(radius + 19.0), Vec3::Z * -SHANK, 7.0)?;
    let raw = join(&stage.shapes, &[&disc, &neck, &shank])?;
    stage.before("Eye without its socket", raw.clone())?;
    let ball = sphere(&mut stage.shapes, Vec3::ZERO, radius + PLAY)?;
    let eye = cut(&stage.shapes, &raw, &[&ball])?;
    stage.tool("Ball for the socket", ball)?;
    stage.show("Eye", Look::Steel, eye.clone())?;

    stage.step(
        "Ring",
        format!("The zone of a ball {width} mm wide, with a bore, leaning by {:.0} degrees.", lean.to_degrees()),
    );
    // Its axis leans within the plane of y and z, in which the second joint is cut open.
    let axis = Vec3::new(0.0, lean.cos(), lean.sin());
    let x = Vec3::new(0.0, lean.sin(), -lean.cos());
    let place = Frame { origin: Vec3::ZERO, x, y: axis.cross(x), z: axis };
    let whole = ring(&mut stage.shapes, &place, [radius, width, bore], TAU)?;
    let formula = PI * width * (radius * radius - width * width / 12.0 - bore * bore);
    stage.proof("Ring", measure(&stage.shapes, &whole)?.volume, "mm³", formula);
    stage.show("Ring", Look::Brass, whole)?;

    stage.step("Lock nut", "A six-sided nut on the shank.");
    let corners =
        (0..6).map(|i| (f64::from(i) * TAU / 6.0).sin_cos()).map(|(sin, cos)| Vec3::new(cos, sin, 0.0) * 13.0);
    let outline = polygon(&corners.collect::<Vec<_>>())?;
    let under = Frame { origin: Vec3::Z * -(radius + 32.0), ..Frame::WORLD };
    let nut = raise(&mut stage.shapes, &under, &[outline, round_hole(Vec3::ZERO, 7.0)], 10.0)?;
    stage.show("Lock nut", Look::Black, nut)?;

    stage.step("Cut open", "Half of the eye, and a ring that was made as half a zone, turned to the front.");
    let aside = Matrix { x: -Vec3::Y, y: Vec3::X, z: Vec3::Z, origin: Vec3::X * (2.0 * radius + 40.0) };
    let plane = Frame { origin: Vec3::ZERO, x: Vec3::Y, y: Vec3::Z, z: Vec3::X };
    let behind = half_space(&mut stage.shapes, &plane, &[&eye])?;
    let half = intersect(&stage.shapes, &eye, &behind)?;
    let half = moved(&mut stage.shapes, &half, &aside)?;
    stage.show("Eye, cut open", Look::Steel, half)?;
    let half = ring(&mut stage.shapes, &place, [radius, width, bore], PI)?;
    stage.proof("Half ring", measure(&stage.shapes, &half)?.volume, "mm³", formula / 2.0);
    let half = moved(&mut stage.shapes, &half, &aside)?;
    stage.show("Half ring", Look::Brass, half)
}

/// The zone of a ball with a bore along its axis: radius, width and bore, over an angle.
fn ring(shapes: &mut Shapes, place: &Frame, [radius, width, bore]: [f64; 3], angle: f64) -> Result<Body> {
    let zone = sphere_part(shapes, place, radius, [-width / 2.0, width / 2.0], angle)?;
    let drill = rod(shapes, place.origin - place.z * width, place.origin + place.z * width, bore)?;
    cut(shapes, &zone, &[&drill])
}
