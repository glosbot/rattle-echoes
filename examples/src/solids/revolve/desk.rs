// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A phone stand bent from a strip of sheet, and a lamp whose shade is a straight line turned around an axis.

use super::{axis, round, upright};
use crate::draw::{arc, at, block, border, line, raise, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Frame, Result, Shapes, Vec3, curve, join, measure, sketch,
    solid::{Revolve, revolve_aslant, revolve_face},
    topology,
};
use std::f64::consts::{FRAC_PI_2, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "desk",
    name: "Bent phone stand and desk lamp",
    about: "The stand is one strip of sheet. Each bend is a flat end face turned around one of its own edges, and the \
            strip goes on straight from where the bend ends. The lamp shade is one straight line drawn on a plane \
            beside the axis, so it turns into a waisted surface without thickness.",
    look_at: "Change the lean of the back and watch both bends follow; the hind leg still reaches the table. Move the \
              plane of the shade's line: at 0 it is a plain cone.",
    variants: &[
        "a flat face by less than a full turn, around one of its edges",
        "outline whose plane does not hold the axis",
        "open outline, gives a surface",
        "outline that touches the axis",
        "full turn",
    ],
    settings: &[
        Setting::angle("lean", "Angle of the back from the table", 70.0, 58.0, 80.0),
        Setting::length("back", "Length of the back", 90.0, 70.0, 110.0),
        Setting::length("lip", "Height of the front lip", 9.0, 5.0, 16.0),
        Setting::length("waist", "Distance of the shade's plane from the axis", 13.0, 0.0, 18.0),
    ],
    build,
};

/// Width and thickness of the strip, and where its flat foot begins and ends.
const WIDE: f64 = 70.0;
const THICK: f64 = 3.0;
const FRONT: f64 = 0.0;
const REAR: f64 = 22.0;
const LAMP: Vec3 = Vec3::new(-100.0, 10.0, 0.0);
/// The shade's line: its distance beside the axis at the lower and the upper end, and the two heights.
const SHADE: [(f64, f64); 2] = [(28.0, 78.0), (10.0, 110.0)];

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let lean = values.angle("lean")?;
    stage.step("Foot of the stand", "A flat piece of the strip, 70 mm wide and 3 mm thick.");
    let foot = block(&mut stage.shapes, Vec3::new(-WIDE / 2.0, FRONT, 0.0), Vec3::new(WIDE / 2.0, REAR, THICK))?;
    stage.before("Flat piece", foot.clone())?;

    stage.step(
        "Back bend",
        format!(
            "The rear end face turns {:.0} degrees around its upper edge. The strip goes on from there.",
            lean.to_degrees()
        ),
    );
    let up = Vec3::new(0.0, lean.cos(), lean.sin());
    let back = values.number("back")?;
    let first = bend(stage, &foot, "Back bend", Vec3::new(0.0, REAR, THICK / 2.0), Vec3::new(0.0, REAR, THICK), lean)?;
    let outer = Vec3::new(0.0, lean.sin(), -lean.cos());
    let support = straight(&mut stage.shapes, Vec3::new(0.0, REAR, THICK), up, outer, back)?;

    // The end of the support lies this far along; its outer edge is on the side away from the phone.
    let corner = Vec3::new(0.0, REAR, THICK) + up * back;
    let middle = corner + outer * (THICK / 2.0);
    stage.step(
        "Top bend",
        "The end face of the back turns around its outer edge, and the strip comes down to the table behind.",
    );
    let turn = lean + 72f64.to_radians();
    let second = bend(stage, &support, "Top bend", middle, corner + outer * THICK, turn)?;
    let down = lean - turn;
    let heading = Vec3::new(0.0, down.cos(), down.sin());
    // The inner side of the leg begins where the edge that stayed put is.
    let hinge = corner + outer * THICK;
    let leg = hinge.z / down.sin().abs();
    let inner = Vec3::new(0.0, -down.sin(), down.cos());
    let leg_body = straight(&mut stage.shapes, hinge, heading, inner, leg)?;

    stage.step("Front lip", "The front end face turns a quarter turn upwards and holds the phone.");
    let lip = values.number("lip")?;
    let third =
        bend(stage, &foot, "Front bend", Vec3::new(0.0, FRONT, THICK / 2.0), Vec3::new(0.0, FRONT, THICK), FRAC_PI_2)?;
    let wall = straight(&mut stage.shapes, Vec3::new(0.0, FRONT, THICK), Vec3::Z, -Vec3::Y, lip)?;
    let strip = join(&stage.shapes, &[&foot, &first, &support, &second, &leg_body, &third, &wall])?;
    // Flat pieces and three bends, each the angle times half the thickness squared per width.
    let flat = THICK * (REAR - FRONT + back + leg + lip);
    let bent = (lean + turn + FRAC_PI_2) * THICK * THICK / 2.0;
    stage.proof("Volume of the stand", measure(&stage.shapes, &strip)?.volume, "mm³", WIDE * (flat + bent));
    stage.show("Stand", Look::Aluminium, strip)?;

    stage.step("Phone", "A phone to show what the stand is for. It leans against the back.");
    let forward = Vec3::new(0.0, -lean.sin(), lean.cos());
    let start = Vec3::new(0.0, REAR - 2.0, THICK + 0.2) + forward * 0.2;
    let slab = crate::draw::rounded_rectangle(at(-32.0, 0.0), at(32.0, 9.0), 3.0)?;
    let across = Frame::new(start, up, Vec3::X).ok_or_else(|| Error::broken("the phone's plane"))?;
    let phone = raise(&mut stage.shapes, &across, &[slab], 125.0)?;
    stage.show("Phone", Look::Black, phone)?;

    lamp(stage, values.number("waist")?)
}

/// Turns the flat face of a body that lies at `face` around the face's edge at `hinge`.
fn bend(stage: &mut Stage, body: &Body, name: &str, face: Vec3, hinge: Vec3, angle: f64) -> Result<Body> {
    let faces = topology(&stage.shapes, body)?;
    let nearest = (0..faces.faces.len())
        .min_by(|a, b| (faces.faces[*a].centre - face).length().total_cmp(&(faces.faces[*b].centre - face).length()));
    let number = nearest.ok_or_else(|| Error::broken("a body without faces"))? as u32;
    let (place, area) = sketch::area_of_face(&stage.shapes, &faces, number)?;
    let far = |piece: &curve::Segment| (place.point((piece.start_point() + piece.end_point()) / 2.0) - hinge).length();
    let edges = area.borders.iter().flatten().min_by(|a, b| far(&a.1).total_cmp(&far(&b.1)));
    let edge = edges.ok_or_else(|| Error::broken("a face without edges"))?.0;
    let turned = revolve_face(&mut stage.shapes, &faces, number, edge, [0.0, angle])?;
    let size = measure(&stage.shapes, &turned)?.volume;
    stage.proof(format!("Volume of the {}", name.to_lowercase()), size, "mm³", angle * THICK * THICK / 2.0 * WIDE);
    Ok(turned)
}

/// The strip from the far end of a bend, straight on: `hinge` is the middle of the edge that the bend turned around, and
/// `across` points from it through the thickness.
fn straight(shapes: &mut Shapes, hinge: Vec3, heading: Vec3, across: Vec3, length: f64) -> Result<Body> {
    let plane = Frame::new(hinge, heading, Vec3::X).ok_or_else(|| Error::broken("the end of a bend"))?;
    let side = plane.y.dot(across) * THICK;
    let end = crate::draw::rectangle(at(-WIDE / 2.0, side.min(0.0)), at(WIDE / 2.0, side.max(0.0)))?;
    raise(shapes, &plane, &[end], length)
}

fn lamp(stage: &mut Stage, waist: f64) -> Result<()> {
    stage.step("Lamp", "A round foot and a bulb are outlines that reach the axis, and a thin rod carries the shade.");
    let foot = border([
        line(at(0.0, 0.0), at(24.0, 0.0))?,
        arc(at(18.0, 0.0), 6.0, 0.0, FRAC_PI_2),
        line(at(18.0, 6.0), at(0.0, 6.0))?,
        line(at(0.0, 6.0), at(0.0, 0.0))?,
    ]);
    let body = round(&mut stage.shapes, LAMP, &foot)?;
    stage.show("Lamp foot", Look::Brass, body)?;
    let post = rod(&mut stage.shapes, LAMP + Vec3::Z * 6.0, LAMP + Vec3::Z * 85.0, 2.2)?;
    stage.show("Post", Look::Brass, post)?;
    let bulb = border([arc(at(0.0, 93.0), 8.0, -FRAC_PI_2, FRAC_PI_2), line(at(0.0, 101.0), at(0.0, 85.0))?]);
    let body = round(&mut stage.shapes, LAMP, &bulb)?;
    stage.show("Bulb", Look::Yellow, body)?;

    stage.step(
        "Shade",
        format!("One slanting line on a plane {waist} mm from the axis, turned all the way: a waisted surface."),
    );
    let [(out0, z0), (out1, z1)] = SHADE;
    let open = border([line(at(out0, z0), at(out1, z1))?]);
    let step = Revolve {
        place: Frame { origin: LAMP + Vec3::Y * -waist, ..upright(LAMP) },
        borders: std::slice::from_ref(&open),
        axis: axis(LAMP),
        start: 0.0,
        end: TAU,
        solid: false,
    };
    let shade = revolve_aslant(&mut stage.shapes, &step)?;
    // The area of a turned curve, added up in thin rings (Simpson's rule).
    let slope = (out1 - out0) / (z1 - z0);
    let ring = |z: f64| {
        let x = out0 + slope * (z - z0);
        let radius = x.hypot(waist);
        TAU * radius * (1.0 + (x * slope / radius).powi(2)).sqrt()
    };
    let h = (z1 - z0) / 200.0;
    let sum: f64 = (0..200)
        .map(|i| z0 + h * f64::from(i))
        .map(|z| h / 6.0 * (ring(z) + 4.0 * ring(z + h / 2.0) + ring(z + h)))
        .sum();
    stage.proof("Area of the shade", measure(&stage.shapes, &shade)?.area, "mm²", sum);
    stage.show("Shade", Look::Red, shade)?;
    Ok(())
}
