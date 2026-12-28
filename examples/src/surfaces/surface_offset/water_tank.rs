// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A hot water tank whose wall, insulation and jacket all come from one skin at three distances.

use crate::draw::{arc, at, border, level, line, polygon, raise, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Frame, Result, Vec3, cut, measure,
    solid::{Revolve, revolve, torus},
    surface::{offset, thicken},
    topology,
};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "water_tank",
    name: "Hot water tank",
    about: "A tank with a heating coil, a layer of insulation and a thin metal jacket. The outside of the tank is \
            taken as one surface. Moved outwards it says where the jacket goes, and the wall and the insulation are \
            that surface made thick.",
    look_at: "Each layer is cut open wider than the one below it, so you see all of them. Change the insulation and \
              the air gap under the jacket, and see how the roof keeps its distance.",
    variants: &["flat and round faces, several that meet"],
    settings: &[
        Setting::length("insulation", "Thickness of the insulation", 16.0, 8.0, 18.0),
        Setting::length("air", "Air gap under the jacket", 4.0, 2.0, 6.0),
        Setting::length("radius", "Radius of the tank", 60.0, 55.0, 75.0),
        Setting::length("height", "Height of the straight part", 110.0, 80.0, 160.0),
    ],
    build,
};

/// The radius of the flat top, and the wall of the tank and of the jacket.
const NECK: f64 = 18.0;
const WALL: f64 = 3.0;
const SHEET: f64 = 2.0;
/// The roof rises by 55 degrees from the level.
const SLOPE: f64 = 11.0 * PI / 36.0;

/// The corners of the outline of the skin `d` outside the tank, from the bottom up: radius and height. Where two faces
/// meet, the moved faces go on until they cross.
fn outline(radius: f64, height: f64, d: f64) -> [[f64; 2]; 5] {
    let rise = (radius - NECK) * SLOPE.tan();
    let eaves = height + d * ((PI / 2.0 - SLOPE) / 2.0).tan();
    let crown = NECK + d * (SLOPE / 2.0).tan();
    let top = height + rise + d;
    [[0.0, -d], [radius + d, -d], [radius + d, eaves], [crown, top], [0.0, top]]
}

/// The area of the skin: a ring of a cone between every two corners.
fn area(radius: f64, height: f64, d: f64) -> f64 {
    let corners = outline(radius, height, d);
    let ring = |[a, b]: [[f64; 2]; 2]| PI * (a[0] + b[0]) * (b[0] - a[0]).hypot(b[1] - a[1]);
    corners.windows(2).map(|w| ring([w[0], w[1]])).sum()
}

/// The room inside the skin: a slice of a cone between every two corners.
fn room(radius: f64, height: f64, d: f64) -> f64 {
    let corners = outline(radius, height, d);
    let slice = |[a, b]: [[f64; 2]; 2]| PI / 3.0 * (b[1] - a[1]) * (a[0] * a[0] + a[0] * b[0] + b[0] * b[0]);
    corners.windows(2).map(|w| slice([w[0], w[1]])).sum()
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (insulation, air) = (values.number("insulation")?, values.number("air")?);
    let (radius, height) = (values.number("radius")?, values.number("height")?);

    stage.step(
        "Shape of the tank",
        "A can with a flat bottom, a cone for a roof and a flat top, turned around its axis.",
    );
    let corners: Vec<Vec3> = outline(radius, height, 0.0).iter().map(|c| at(c[0], c[1])).collect();
    // The outline is drawn upright, its second direction is up
    let upright = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    let turn = Revolve { place: upright, borders: &[polygon(&corners)?], axis, start: 0.0, end: TAU, solid: true };
    let form = revolve(&mut stage.shapes, &turn)?;
    stage.before("Shape of the tank", form.clone())?;

    stage.step("Skin", "All faces of that shape as one surface, at distance 0: flat, round and cone faces.");
    let faces = topology(&stage.shapes, &form)?;
    let all: Vec<u32> = (0..faces.faces.len() as u32).collect();
    let skin = offset(&mut stage.shapes, &form, &faces, &all, 0.0)?;
    stage.proof("Area of the skin", measure(&stage.shapes, &skin)?.area, "mm²", area(radius, height, 0.0));
    stage.tool("Skin of the tank", skin.clone())?;

    let out = insulation + air;
    stage.step("Skin at a distance", format!("The same faces {out} mm outwards: this is where the jacket begins."));
    let far = offset(&mut stage.shapes, &form, &faces, &all, out)?;
    stage.proof("Area of the moved skin", measure(&stage.shapes, &far)?.area, "mm²", area(radius, height, out));
    stage.tool("Skin at the jacket", far.clone())?;

    stage.step("Three layers", "The wall is the skin made thick inwards, the insulation outwards, the jacket beyond.");
    let wall = thicken(&mut stage.shapes, &skin, -WALL, false)?;
    let wool = thicken(&mut stage.shapes, &skin, insulation, false)?;
    let jacket = thicken(&mut stage.shapes, &far, SHEET, false)?;
    let holds = room(radius, height, insulation) - room(radius, height, 0.0);
    stage.proof("Insulation", measure(&stage.shapes, &wool)?.volume, "mm³", holds);
    let sheet = room(radius, height, out + SHEET) - room(radius, height, out);
    stage.proof("Metal of the jacket", measure(&stage.shapes, &jacket)?.volume, "mm³", sheet);

    stage.step("Cut open", "A wedge is taken out of each layer at the front, wider from the inside out.");
    let layers = [("Tank wall", Look::Copper, wall, 40.0), ("Insulation", Look::Yellow, wool, 65.0)];
    for (name, look, body, half) in layers.into_iter().chain([("Jacket", Look::Blue, jacket, 90.0)]) {
        let open = opened(stage, &body, half, height)?;
        stage.show(name, look, open)?;
    }

    stage.step(
        "Coil, outlet and feet",
        "Heating rings inside, a pipe for the hot water on top, a base plate and three feet.",
    );
    let mut rings = Vec::new();
    let mut z = 18.0;
    while z < height - 8.0 {
        rings.push(torus(&mut stage.shapes, &Axis { origin: Vec3::Z * z, ..axis }, radius - 16.0, 4.5)?);
        z += 18.0;
    }
    stage.show("Heating coil", Look::Red, crate::draw::together(&rings)?)?;
    let top = height + (radius - NECK) * SLOPE.tan() + out + SHEET;
    let ring = [crate::draw::circle(Vec3::ZERO, 12.0), crate::draw::round_hole(Vec3::ZERO, 9.0)];
    let outlet = raise(&mut stage.shapes, &level(top), &ring, 26.0)?;
    let collar = [crate::draw::circle(Vec3::ZERO, 17.0), crate::draw::round_hole(Vec3::ZERO, 12.0)];
    let collar = raise(&mut stage.shapes, &level(top), &collar, 6.0)?;
    stage.show("Outlet pipe", Look::Brass, outlet)?;
    stage.show("Collar", Look::Brass, collar)?;
    let under = -(out + SHEET);
    let mut feet = Vec::new();
    for turn in [30.0f64, 150.0, 270.0] {
        let (sin, cos) = turn.to_radians().sin_cos();
        let place = Vec3::new(cos, sin, 0.0) * ((radius + out) * 0.85);
        let (low, high) = (under - 34.0, under - 8.0);
        feet.push(rod(&mut stage.shapes, place + Vec3::Z * low, place + Vec3::Z * high, 8.0)?);
    }
    let plate = [crate::draw::circle(Vec3::ZERO, radius + out + SHEET)];
    let plate = raise(&mut stage.shapes, &level(under - 8.0), &plate, 8.0)?;
    stage.show("Base plate", Look::Grey, plate)?;
    stage.show("Feet", Look::Black, crate::draw::together(&feet)?)?;
    stage.note("Outer diameter", 2.0 * (radius + out + SHEET), "mm");
    Ok(())
}

/// Takes out the wedge of this many degrees to both sides of the direction towards the viewer.
fn opened(stage: &mut Stage, body: &Body, half: f64, height: f64) -> Result<Body> {
    let (middle, half) = (-72.0f64.to_radians(), half.to_radians());
    let (from, to) = (middle - half, middle + half);
    let far = 400.0;
    let end = |angle: f64| Vec3::new(angle.cos(), angle.sin(), 0.0) * far;
    let wedge = border([line(Vec3::ZERO, end(from))?, arc(Vec3::ZERO, far, from, to), line(end(to), Vec3::ZERO)?]);
    let wedge = raise(&mut stage.shapes, &level(-100.0), &[wedge], height + 300.0)?;
    cut(&stage.shapes, body, &[&wedge])
}
