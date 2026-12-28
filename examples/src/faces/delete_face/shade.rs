// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A lamp shade made from a turned solid: its two end faces are taken away and only the outer skin stays.

use crate::draw::{arc, at, border, line, rod};
use crate::faces::history::pick::{area, chosen, only};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Error, Frame, Matrix, Result, Vec3,
    curve::Segment,
    join, measure, moved,
    solid::{End, Revolve, cone, revolve, sphere},
    surface::delete_faces,
    topology,
};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "shade",
    name: "Lamp shade from a turned blank",
    about: "A lamp shade is a thin skin of one curved shape. It is turned first as a solid blank. Then the flat end \
            faces are taken away without closing the gap, so that only the skin remains, as a surface body, open for the \
            light and the bulb.",
    look_at: "Left the blank taken apart: red the faces that go, green the skin that stays. Right the lamp with this \
              skin as its shade. Choose which ends are open, and change the two radii.",
    variants: &["without closing: gives a surface body"],
    settings: &[
        Setting::choice("open", "Open ends", &["both", "top", "bottom"]),
        Setting::length("wide", "Radius at the lower rim", 72.0, 55.0, 85.0),
        Setting::length("neck", "Radius at the upper rim", 30.0, 22.0, 40.0),
        Setting::length("tall", "Height of the shade", 90.0, 70.0, 115.0),
    ],
    build,
};

/// The height of the straight bands at the two rims, and the height of the lower rim above the table.
const BAND: f64 = 8.0;
const RIM: f64 = 165.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (wide, neck, tall) = (values.number("wide")?, values.number("neck")?, values.number("tall")?);
    let open = values.choice("open")?;
    stage.step("Blank", "A solid is turned: a straight band, a long hollow curve and a second band at the top.");
    let blank = blank(stage, wide, neck, tall)?;
    let own = topology(&stage.shapes, &blank)?;

    stage.step("Delete without closing", "The end faces are taken away. Nothing closes the gap: a surface body stays.");
    let ends = chosen(&stage.shapes, &own, |face| {
        let top = face.centre.z > tall - 0.1 && open != "bottom";
        let bottom = face.centre.z < 0.1 && open != "top";
        face.looks(Vec3::Z) && top || face.looks(-Vec3::Z) && bottom
    })?;
    let shade = delete_faces(&mut stage.shapes, &blank, &own, &ends)?;
    let left = measure(&stage.shapes, &shade)?.area;
    let gone: f64 = ends
        .iter()
        .map(|face| if own.faces[*face as usize].centre.z > 0.1 { neck } else { wide })
        .map(|r| PI * r * r)
        .sum();
    stage.proof("Area of the shade", left, "mm²", measure(&stage.shapes, &blank)?.area - gone);
    stage.proof("Area of the faces taken away", area(&own, &ends), "mm²", gone);

    stage.step("Taken apart", "The blank again: the end faces pulled away from the skin.");
    let rest: Vec<u32> = (0..own.faces.len() as u32).filter(|face| !ends.contains(face)).collect();
    for face in &ends {
        let top = own.faces[*face as usize].centre.z > 0.1;
        let pulled = Vec3::new(-105.0, 0.0, RIM + if top { 35.0 } else { -35.0 });
        let sheet = shifted(stage, &only(&blank, &own, &[*face])?, pulled)?;
        stage.show(if top { "Top face, to delete" } else { "Bottom face, to delete" }, Look::Red, sheet)?;
    }
    let skin = shifted(stage, &only(&blank, &own, &rest)?, Vec3::new(-105.0, 0.0, RIM))?;
    stage.show("Skin of the blank", Look::Green, skin)?;
    let parked = shifted(stage, &blank, Vec3::new(-105.0, 0.0, RIM))?;
    stage.before("Blank as turned", parked)?;

    stage.step("Lamp", "A foot, a stem and a bulb carry the shade.");
    let shade = shifted(stage, &shade, Vec3::new(105.0, 0.0, RIM))?;
    stage.show("Shade", Look::Green, shade)?;
    let lamp = lamp(stage)?;
    let lamp = shifted(stage, &lamp, Vec3::X * 105.0)?;
    stage.show("Foot and stem", Look::Brass, lamp)?;
    let bulb = sphere(&mut stage.shapes, Vec3::new(105.0, 0.0, RIM + 22.0), 17.0)?;
    stage.show("Bulb", Look::White, bulb)
}

fn blank(stage: &mut Stage, wide: f64, neck: f64, tall: f64) -> Result<Body> {
    // In the plane of the outline: x is the distance from the axis, y the height.
    let flare = arc_through(at(wide, BAND), at(neck + (wide - neck) * 0.25, tall * 0.5), at(neck, tall - BAND))?;
    let outline = border([
        line(at(0.0, 0.0), at(wide, 0.0))?,
        line(at(wide, 0.0), at(wide, BAND))?,
        flare,
        line(at(neck, tall - BAND), at(neck, tall))?,
        line(at(neck, tall), at(0.0, tall))?,
        line(at(0.0, tall), at(0.0, 0.0))?,
    ]);
    let place = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let step = Revolve {
        place,
        borders: &[outline],
        axis: Axis { origin: Vec3::ZERO, direction: Vec3::Z },
        start: 0.0,
        end: TAU,
        solid: true,
    };
    revolve(&mut stage.shapes, &step)
}

/// The arc from one point through a second to a third, with its centre to the right of them.
fn arc_through(from: Vec3, over: Vec3, to: Vec3) -> Result<Segment> {
    let (a, b) = (over - from, to - from);
    let twice = 2.0 * (a.x * b.y - a.y * b.x);
    if twice.abs() < 1e-9 {
        return Err(Error::argument("three points on a line"));
    }
    let (sa, sb) = (a.dot(a), b.dot(b));
    let centre = from + Vec3::new((b.y * sa - a.y * sb) / twice, (a.x * sb - b.x * sa) / twice, 0.0);
    let angle = |p: Vec3| (p.y - centre.y).atan2(p.x - centre.x).rem_euclid(TAU);
    Ok(arc(centre, (from - centre).length(), angle(from), angle(to)))
}

/// The foot and the stem of the lamp, up to the bulb.
fn lamp(stage: &mut Stage) -> Result<Body> {
    let shapes = &mut stage.shapes;
    let end = |z: f64, radius: f64| End { centre: Vec3::Z * z, radius };
    let foot = cone(shapes, end(0.0, 55.0), end(14.0, 44.0))?;
    let collar = cone(shapes, end(12.0, 14.0), end(30.0, 8.0))?;
    let stem = rod(shapes, Vec3::Z * 28.0, Vec3::Z * (RIM - 14.0), 5.0)?;
    let socket = cone(shapes, end(RIM - 16.0, 9.0), end(RIM + 9.0, 9.0))?;
    join(shapes, &[&foot, &collar, &stem, &socket])
}

fn shifted(stage: &mut Stage, body: &Body, way: Vec3) -> Result<Body> {
    moved(&mut stage.shapes, body, &Matrix { origin: way, ..Matrix::IDENTITY })
}
