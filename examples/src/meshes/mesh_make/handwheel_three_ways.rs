// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A valve handwheel in triangles, made by a distance, by an angle and by a longest side.

use super::facets::{faces, measured, pieces};
use crate::draw::{arc, at, border, line, rod};
use crate::meshes::mesh_boolean::facet::shifted;
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Frame, Result, Shapes, Vec3, cut, join,
    solid::{Revolve, revolve},
    topology,
    triangles::{Fineness, triangles},
};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "handwheel_three_ways",
    name: "Handwheel in triangles, three ways",
    about: "The handwheel of a valve: a rounded rim, spokes and a bored hub. The same exact body is turned into triangles \
            three times: within a chosen distance, with a chosen angle between neighbouring pieces, and with no side \
            longer than chosen.",
    look_at: "Front left the exact wheel, front right by distance (blue), back left by angle (yellow), back right by \
              longest side (green). A distance gives small round parts few pieces and large ones many; an angle gives \
              every circle the same number; a longest side cuts all sides to one size.",
    variants: &["with a chosen distance, angle or longest side, coarser and finer"],
    settings: &[
        Setting::factor("distance", "Distance from the exact surface in mm (blue)", 0.6, 0.15, 1.5),
        Setting::factor("angle", "Angle between neighbouring pieces in degrees (yellow)", 36.0, 22.0, 60.0),
        Setting::length("longest", "Longest side (green)", 9.0, 7.0, 12.0),
        Setting::count("spokes", "Spokes", 3, 3, 6),
    ],
    build,
};

/// Inner and outer radius of the rim, half of its height, and its rounding.
const INNER: f64 = 44.0;
const OUTER: f64 = 57.0;
const HALF: f64 = 7.0;
const ROUND: f64 = 3.0;

fn wheel(shapes: &mut Shapes, spokes: u32) -> Result<Body> {
    let (i, o, h, r) = (INNER, OUTER, HALF, ROUND);
    let section = border([
        line(at(i + r, -h), at(o - r, -h))?,
        arc(at(o - r, r - h), r, -FRAC_PI_2, 0.0),
        line(at(o, r - h), at(o, h - r))?,
        arc(at(o - r, h - r), r, 0.0, FRAC_PI_2),
        line(at(o - r, h), at(i + r, h))?,
        arc(at(i + r, h - r), r, FRAC_PI_2, PI),
        line(at(i, h - r), at(i, r - h))?,
        arc(at(i + r, r - h), r, PI, 3.0 * FRAC_PI_2),
    ]);
    let upright = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    let step = Revolve { place: upright, borders: &[section], axis, start: 0.0, end: TAU, solid: true };
    let rim = revolve(shapes, &step)?;
    let hub = rod(shapes, Vec3::Z * -10.0, Vec3::Z * 10.0, 14.0)?;
    let mut parts = vec![rim, hub];
    for spoke in 0..spokes {
        let turn = TAU * f64::from(spoke) / f64::from(spokes) + 0.5 * PI;
        let way = Vec3::new(turn.cos(), turn.sin(), 0.0);
        parts.push(rod(shapes, way * 8.0, way * (INNER + 3.0), 3.5)?);
    }
    let all: Vec<&Body> = parts.iter().collect();
    let body = join(shapes, &all)?;
    let bore = rod(shapes, Vec3::Z * -15.0, Vec3::Z * 15.0, 6.0)?;
    cut(shapes, &body, &[&bore])
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let spokes = values.count("spokes")?;
    let (distance, angle) = (values.number("distance")?, values.number("angle")?.to_radians());
    let longest = values.number("longest")?;

    stage.step("Handwheel", "A rim, spokes and a hub joined, then the hub bored: the exact body.");
    let body = wheel(&mut stage.shapes, spokes)?;
    let front = shifted(&mut stage.shapes, &body, Vec3::new(-68.0, -68.0, 0.0))?;
    stage.show("Exact handwheel", Look::Steel, front)?;

    let faces_of = topology(&stage.shapes, &body)?;
    // A distance of 100 mm and an angle of half a turn ask for nothing, so that one limit alone decides.
    let free = Fineness { distance: 100.0, angle: PI, ..Fineness::default() };
    let ways = [
        ("By distance", Look::Blue, Fineness::within(distance), Vec3::new(68.0, -68.0, 0.0)),
        ("By angle", Look::Yellow, Fineness { angle, ..free.clone() }, Vec3::new(-68.0, 68.0, 0.0)),
        ("By longest side", Look::Green, Fineness { longest, ..free }, Vec3::new(68.0, 68.0, 0.0)),
    ];
    for (name, look, fineness, shift) in ways {
        stage.step(name, format!("Triangles {}, with only this limit set.", name.to_lowercase()));
        let made = triangles(&stage.shapes, &body, &faces_of, &fineness)
            .map_err(|e| echoes_kernel::Error { text: format!("{name}: {}", e.text), ..e })?;
        // One hole through each field between two spokes, and the bore.
        measured(stage, name, &body, &made, spokes + 1)?;
        faces(stage, name, look, &made, &pieces(&made), shift)?;
    }
    Ok(())
}
