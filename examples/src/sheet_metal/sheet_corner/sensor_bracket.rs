// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A bracket for a proximity sensor whose corners are rounded and bevelled.

use crate::draw::{at, polygon, raise, rectangle, rod, round_hole, rounded_rectangle};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Frame, Result, Vec2, Vec3,
    sheet_metal::{Flange, Rule, Sheet},
};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "sensor_bracket",
    name: "Sensor bracket with shaped corners",
    about: "A small bracket that holds a round proximity sensor: its upright is bent up from the base, the corners of the \
            upright are rounded so that nothing catches on them, and the corners of the base are bevelled for the screws.",
    look_at: "Switch on the sharp plate to compare. Change the radius of the upright, the two lengths of the bevel and the \
              diameter of the sensor.",
    variants: &["round and bevel corners of the sheet"],
    settings: &[
        Setting::length("radius", "Radius of the upright corners", 12.0, 3.0, 18.0),
        Setting::length("along", "Bevel along the base", 14.0, 4.0, 22.0),
        Setting::length("across", "Bevel across the base", 9.0, 4.0, 14.0),
        Setting::length("sensor", "Diameter of the sensor", 18.0, 12.0, 24.0),
    ],
    build,
};

const T: f64 = 2.5;
const DEPTH: f64 = 62.0;
const WIDTH: f64 = 52.0;
const UP: f64 = 48.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (radius, sensor) = (values.number("radius")?, values.number("sensor")?);
    let (along, across) = (values.number("along")?, values.number("across")?);
    let rule = Rule::new(T);

    stage.step("Sharp bracket", "A base plate with one wall bent up at its far end, all corners sharp.");
    let plate = Sheet::flat(&rule, &Frame::WORLD, &[rectangle(at(0.0, 0.0), at(DEPTH, WIDTH))?])?;
    let edge = plate.edge_near(Vec3::new(DEPTH, WIDTH / 2.0, T / 2.0))?;
    let sharp = plate.flange(&edge, &Flange::new(UP))?;
    let body = sharp.body(&mut stage.shapes)?;
    stage.before("Sharp bracket", body)?;

    stage.step("Round corners", "The two free corners of the upright are rounded in the flat sheet.");
    let corners = sharp.corners()?;
    let top: Vec<Vec2> = corners.iter().copied().filter(|p| p.x > DEPTH).collect();
    let base: Vec<Vec2> = corners.iter().copied().filter(|p| p.x < 1.0).collect();
    let round = sharp.round_corners(&top, radius)?;

    stage.step("Bevel corners", "The two front corners of the base get a bevel with two different lengths.");
    // Along the outline: the length before the corner and the one behind it
    let first = round.bevel_corners(&base[..1], [along, across])?;
    let shaped = first.bevel_corners(&base[1..], [across, along])?;
    let area = sharp.flat_pattern()?.area - 2.0 * (1.0 - PI / 4.0) * radius * radius - 2.0 * along * across / 2.0;
    stage.proof("Area of the flat pattern", shaped.flat_pattern()?.area, "mm²", area);

    stage.step("Holes", "Two slots in the base for screws, and a hole for the sensor in the upright.");
    let mut cuts = Vec::new();
    for y in [13.0, WIDTH - 13.0] {
        cuts.push(rounded_rectangle(at(20.0, y - 3.0), at(36.0, y + 3.0), 2.99)?);
    }
    let z = UP - 17.0;
    let (flat, _) = shaped.flat_point(Vec3::new(DEPTH, WIDTH / 2.0, z))?;
    cuts.push(round_hole(at(flat.x, flat.y), sensor / 2.0 + 0.2));
    let bracket = shaped.cut(&cuts)?;
    let body = bracket.body(&mut stage.shapes)?;
    stage.show("Bracket", Look::Steel, body)?;

    stage.step("Sensor", "A sensor with a thread of its own diameter, held by a nut on either side.");
    let axis = |x: f64| Vec3::new(x, WIDTH / 2.0, z);
    let barrel = rod(&mut stage.shapes, axis(DEPTH - 32.0), axis(DEPTH + 16.0), sensor / 2.0)?;
    stage.show("Sensor", Look::Brass, barrel)?;
    let tip = rod(&mut stage.shapes, axis(DEPTH + 16.05), axis(DEPTH + 20.0), sensor / 2.0 - 1.5)?;
    stage.show("Sensor face", Look::Red, tip)?;
    let cable = rod(&mut stage.shapes, axis(DEPTH - 46.0), axis(DEPTH - 32.05), 3.0)?;
    stage.show("Cable", Look::Black, cable)?;
    for (name, x) in [("Back nut", DEPTH - T - 5.05), ("Front nut", DEPTH + 0.05)] {
        let flats = sensor / 2.0 + 5.0;
        let corner = |i: u32| {
            let a = f64::from(i) * PI / 3.0;
            at(flats * a.cos(), flats * a.sin())
        };
        let hexagon = polygon(&(0..6).map(corner).collect::<Vec<_>>())?;
        let place = Frame { origin: axis(x), x: Vec3::Y, y: Vec3::Z, z: Vec3::X };
        let hole = round_hole(Vec3::ZERO, sensor / 2.0 + 0.05);
        let nut = raise(&mut stage.shapes, &place, &[hexagon, hole], 5.0)?;
        stage.show(name, Look::Aluminium, nut)?;
    }
    Ok(())
}
