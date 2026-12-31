// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A hand grip with finger grooves: flat ends and a bore are found again, the grooved skin gets free surfaces.

use super::pivot::sides_of;
use crate::draw::{block, wires};
use crate::meshes::mesh_repair::skin::{placed, volume};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::meshes::to_body::{Rest, ToBody, body, flat};
use echoes_kernel::surface::Surface;
use echoes_kernel::{Body, Matrix, Mesh, Result, Vec3, cut, measure, moved};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "grip",
    name: "Hand grip with finger grooves",
    about: "The handle of a tool as a file of triangles: an oval grip with hollows for the fingers and a round bore for \
            the steel rod. The flat ends and the bore are found again, and smooth free surfaces are laid over the \
            grooved skin, so that the result is an exact solid.",
    look_at: "Left the triangles of the file. In the middle the body: grey flat ends, the blue bore and the free \
              surfaces in copper, with the borders between their pieces. On the right the back half of the solid, cut \
              open along the bore.",
    variants: &["free surfaces laid over it"],
    settings: &[
        Setting::count("fingers", "Finger grooves", 4, 3, 5),
        Setting::length("groove", "Depth of the grooves", 3.0, 1.0, 3.5),
        Setting::length("bore", "Radius of the bore", 6.0, 4.0, 8.0),
        Setting::count("around", "Corners of the file around", 40, 36, 56),
    ],
    build,
};

/// The length of the grip, its half width, and how thick it is beside the width.
const SIZE: (f64, f64, f64) = (90.0, 16.0, 0.82);
/// How much the grip swells in the middle.
const SWELL: f64 = 2.0;
/// How far both ends flare out, so that the hand does not slip off.
const FLARE: f64 = 3.0;
/// Rows of the net along the grip.
const ROWS: u32 = 28;
/// How far the surfaces may lie beside the corners of the file.
const WITHIN: f64 = 0.01;

/// The distance of the skin from the axis, before it is made oval: the grooves are deepest on the left side.
fn radius(turn: f64, z: f64, fingers: u32, groove: f64) -> f64 {
    let front = (1.0 - turn.cos()) / 2.0;
    let wave = (1.0 - (TAU * f64::from(fingers) * z / SIZE.0).cos()) / 2.0;
    let ends = FLARE * (2.0 * z / SIZE.0 - 1.0).powi(6);
    SIZE.1 + SWELL * (PI * z / SIZE.0).sin() + ends - groove * front * front * wave
}

/// The net with its corners exactly on the skin, the flat ends and the bore.
fn net(around: u32, fingers: u32, groove: f64, bore: f64) -> Mesh {
    let mut mesh = Mesh::default();
    for j in 0..=ROWS {
        let z = SIZE.0 * f64::from(j) / f64::from(ROWS);
        for i in 0..around {
            let turn = TAU * f64::from(i) / f64::from(around);
            let r = radius(turn, z, fingers, groove);
            mesh.points.push(Vec3::new(r * turn.cos(), SIZE.2 * r * turn.sin(), z));
        }
    }
    let outer = |i: u32, j: u32| j * around + i % around;
    for j in 0..ROWS {
        for i in 0..around {
            let [a, b, c, d] = [outer(i, j), outer(i + 1, j), outer(i + 1, j + 1), outer(i, j + 1)];
            mesh.triangles.extend([[a, b, c], [a, c, d]]);
        }
    }
    // The bore has half as many corners: two rings of them.
    let inside = around / 2;
    let first = mesh.points.len() as u32;
    for z in [0.0, SIZE.0] {
        for i in 0..inside {
            let turn = TAU * f64::from(i) / f64::from(inside);
            mesh.points.push(Vec3::new(bore * turn.cos(), bore * turn.sin(), z));
        }
    }
    let inner = |i: u32, top: u32| first + top * inside + i % inside;
    for i in 0..inside {
        let [a, b, c, d] = [inner(i, 0), inner(i + 1, 0), inner(i + 1, 1), inner(i, 1)];
        mesh.triangles.extend([[a, c, b], [a, d, c]]);
    }
    // Each flat end is a band between the outline and the bore: two of the outer corners for one of the inner ones.
    for (row, top) in [(0, 0), (ROWS, 1)] {
        for i in 0..inside {
            let [a, b, c] = [2 * i, 2 * i + 1, 2 * i + 2].map(|k| outer(k, row));
            let [p, q] = [inner(i, top), inner(i + 1, top)];
            for [u, v, w] in [[p, a, b], [p, b, q], [q, b, c]] {
                mesh.triangles.push(if top == 1 { [u, v, w] } else { [u, w, v] });
            }
        }
    }
    mesh.surfaces = vec![0; mesh.triangles.len()];
    mesh
}

/// The volume between skin and bore as a sum over thin slices and narrow sectors (Simpson along the grip).
fn integral(fingers: u32, groove: f64, bore: f64) -> f64 {
    let (slices, sectors) = (400, 64);
    let area = |z: f64| {
        let squares = (0..sectors).map(|i| radius(TAU * f64::from(i) / f64::from(sectors), z, fingers, groove).powi(2));
        SIZE.2 * PI / f64::from(sectors) * squares.sum::<f64>() - PI * bore * bore
    };
    let step = SIZE.0 / f64::from(slices);
    let weighed = (0..=slices).map(|i| {
        let weight = if i == 0 || i == slices { 1.0 } else { 2.0 + 2.0 * f64::from(i % 2) };
        weight * area(step * f64::from(i))
    });
    step / 3.0 * weighed.sum::<f64>()
}

/// Whether a surface is of one kind.
type Is = fn(&Surface) -> bool;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (fingers, groove) = (values.count("fingers")?, values.number("groove")?);
    let (bore, around) = (values.number("bore")?, values.count("around")? / 4 * 4);

    stage.step("Triangle file", "The grip as a file has it: flat triangles whose corners lie on the smooth skin.");
    let mesh = net(around, fingers, groove, bore);
    stage.note("Triangles in the file", mesh.triangles.len() as f64, "");
    let shown = placed(&mesh, Vec3::X * -58.0);
    let facets = Body { solid: false, ..flat(&mut stage.shapes, &shown, 1e-6)? };
    stage.show("Mesh from the file", Look::White, facets)?;
    let edges = wires(&mut stage.shapes, &sides_of(&shown)?, 0.2)?;
    stage.mark("Sides of the triangles", edges)?;

    stage.step("Body", "Flat ends and bore are recognised; over the rest of the skin free surfaces are laid.");
    let how = ToBody { rest: Rest::Laid(WITHIN), ..ToBody::default() };
    let made = body(&mut stage.shapes, &mesh, &how)?;
    let [planes, cylinders, cones, balls, rings, free] = made.kinds.map(|n| n as f64);
    stage.proof("Planes found", planes, "", 2.0);
    stage.proof("Cylinders found", cylinders, "", 1.0);
    stage.proof("Cones, balls and rings found", cones + balls + rings, "", 0.0);
    stage.note("Pieces of free surface", free, "");
    stage.note("Largest angle between two pieces", made.kink.to_degrees(), "deg");
    stage.proof("Pieces go over into each other within 6 degrees", f64::from(made.kink < 0.105), "", 1.0);
    stage.note("Farthest corner of the file from the body", made.farthest, "mm");
    let (ours, exact) = (measure(&stage.shapes, &made.body)?.volume, integral(fingers, groove, bore));
    stage.note("Volume of the body", ours, "mm³");
    stage.note("Volume of the true grip, as an integral", exact, "mm³");
    stage.note("Volume inside the triangles of the file", volume(&mesh), "mm³");
    stage.proof("Body within 0.05 % of the true volume", f64::from((ours / exact - 1.0).abs() < 5e-4), "", 1.0);
    let kinds: [(&str, Look, Is); 3] = [
        ("Flat ends", Look::Grey, |s| matches!(s, Surface::Plane { .. })),
        ("Bore", Look::Blue, |s| matches!(s, Surface::Cylinder { .. })),
        ("Free surfaces", Look::Copper, |s| matches!(s, Surface::Spline(_))),
    ];
    for (name, look, is) in kinds {
        let mut part = Mesh { points: made.body.mesh.points.clone(), ..Mesh::default() };
        for (t, &s) in made.body.mesh.triangles.iter().zip(&made.body.mesh.surfaces) {
            if is(&stage.shapes.surfaces[s as usize]) {
                part.triangles.push(*t);
                part.surfaces.push(s);
            }
        }
        stage.show(name, look, Body { mesh: part, solid: false })?;
    }

    stage.step("Cut open", "The back half of the solid, cut along the bore: walls, grooves and bore are real.");
    // A little beside the axis, where borders between pieces can lie: a cut along one could leave a sliver.
    let away = block(&mut stage.shapes, Vec3::new(-40.0, -40.0, -10.0), Vec3::new(40.0, 1.0, SIZE.0 + 10.0))?;
    let half = cut(&stage.shapes, &made.body, &[&away])?;
    let aside = Matrix { origin: Vec3::X * 58.0, ..Matrix::IDENTITY };
    let half = moved(&mut stage.shapes, &half, &aside)?;
    stage.show("Grip, cut open", Look::Copper, half)
}
