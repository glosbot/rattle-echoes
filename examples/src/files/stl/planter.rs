// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A faceted planter: flat triangles from the start, so the file holds the body exactly.

use super::{Triangle, body_of, file_of, read, volume};
use crate::draw::{line, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Result, Shapes, Vec3, measure,
    solid::{End, cone},
    surface::sew,
};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "planter",
    name: "Faceted planter",
    about: "A plant pot in the low-poly style, made of rings of corners with flat triangles between them. Because \
            every face is flat, the STL file holds it without any loss: the volume read from its bytes is that of the \
            body. The thin lines are the sides of the triangles in the file.",
    look_at: "The lines on the pot are what the file says, triangle by triangle. Change the number of corners, the \
              twist and the height, and watch the triangles move.",
    variants: &["write, binary"],
    settings: &[
        Setting::count("corners", "Corners of each ring", 8, 5, 12),
        Setting::angle("twist", "Twist from ring to ring", 22.0, 0.0, 36.0),
        Setting::length("height", "Height of the pot", 70.0, 50.0, 100.0),
        Setting::switch("plant", "Plant in the pot", true),
    ],
    build,
};

/// The wall and the floor.
const WALL: f64 = 4.0;

/// The faces of the pot: outside rings from the floor up, the rim, the inside rings down to the floor.
fn faces(corners: u32, twist: f64, height: f64) -> Vec<Vec<Vec3>> {
    let ring = |radius: f64, z: f64, turns: f64| -> Vec<Vec3> {
        (0..corners)
            .map(|k| {
                let angle = TAU * (f64::from(k) / f64::from(corners)) + twist * turns;
                Vec3::new(radius * angle.cos(), radius * angle.sin(), z)
            })
            .collect()
    };
    let outside = [ring(30.0, 0.0, 0.0), ring(46.0, height * 0.45, 1.0), ring(40.0, height, 2.0)];
    let inside = [ring(30.0 - WALL, WALL, 0.0), ring(46.0 - WALL, height * 0.45, 1.0), ring(40.0 - WALL, height, 2.0)];
    let n = corners as usize;
    let mut all = Vec::new();
    // Bands of triangles, their corners counter-clockwise as seen from outside the material.
    let mut band = |low: &[Vec3], high: &[Vec3], inward: bool| {
        for k in 0..n {
            let next = (k + 1) % n;
            let pair = [[low[k], low[next], high[k]], [low[next], high[next], high[k]]];
            for mut t in pair {
                if inward {
                    t.swap(1, 2);
                }
                all.push(t.to_vec());
            }
        }
    };
    for pair in outside.windows(2) {
        band(&pair[0], &pair[1], false);
    }
    for pair in inside.windows(2) {
        band(&pair[0], &pair[1], true);
    }
    let top = (&outside[2], &inside[2]);
    for k in 0..n {
        let next = (k + 1) % n;
        all.push(vec![top.0[k], top.0[next], top.1[next], top.1[k]]);
    }
    all.push(outside[0].iter().rev().copied().collect());
    all.push(inside[0].clone());
    all
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (corners, twist, height) = (values.count("corners")?, values.angle("twist")?, values.number("height")?);
    stage.step("Sew the pot", format!("Three rings of {corners} corners outside and inside, joined by triangles."));
    let faces = faces(corners, twist, height);
    let loops: Vec<Vec<Vec<Vec3>>> = faces.iter().map(|face| vec![face.clone()]).collect();
    let pot = sew(&mut stage.shapes, &loops)?;
    // The volume from my own list of corners: each face as a fan of pyramids.
    let fan: Vec<Triangle> =
        faces.iter().flat_map(|f| (1..f.len() - 1).map(|i| [f[0], f[i], f[i + 1]]).collect::<Vec<_>>()).collect();

    stage.step("Write the STL file", "Every face is flat, so the triangles of the file are the faces of the pot.");
    let file = file_of(&stage.shapes, &pot, "mm", 1.0)?;
    let triangles = read(&file)?;
    stage.note("Size of the file", file.len() as f64, "bytes");
    stage.proof("Triangles in the file", triangles.len() as f64, "", pot.mesh.triangles.len() as f64);
    stage.proof("Volume read from the file", volume(&triangles), "mm³", volume(&fan));
    stage.proof("Volume of the body", measure(&stage.shapes, &pot)?.volume, "mm³", volume(&fan));

    stage.step("Show the triangles", "The pot from the file, with the sides of its triangles as thin wires.");
    let from = body_of(&mut stage.shapes, &pot, &triangles, 1.0, 1.0, Vec3::ZERO)?;
    stage.show("Pot from the triangles", Look::Copper, from)?;
    let drawn = edges(&mut stage.shapes, &triangles)?;
    stage.mark("Sides of the triangles", drawn)?;

    if values.is_on("plant")? {
        stage.step("Plant", "Soil in the pot and the thick leaves of a small succulent.");
        plant(stage, height)?;
    }
    Ok(())
}

/// Each side of the triangles once, as a wire. Sides of the fan that lie in one flat face stay away.
fn edges(shapes: &mut Shapes, triangles: &[Triangle]) -> Result<Body> {
    let mut sides: Vec<(Vec3, Vec3)> = Vec::new();
    for t in triangles {
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            if !sides.iter().any(|&(c, d)| {
                ((a - c).length() < 1e-3 && (b - d).length() < 1e-3)
                    || ((a - d).length() < 1e-3 && (b - c).length() < 1e-3)
            }) {
                sides.push((a, b));
            }
        }
    }
    let lines = sides.iter().map(|&(a, b)| line(a, b)).collect::<Result<Vec<_>>>()?;
    wires(shapes, &lines, 0.9)
}

fn plant(stage: &mut Stage, height: f64) -> Result<()> {
    let soil_top = height * 0.82;
    let end = |centre: Vec3, radius: f64| End { centre, radius };
    let soil = cone(&mut stage.shapes, end(Vec3::Z * (soil_top - 6.0), 33.0), end(Vec3::Z * soil_top, 34.0))?;
    stage.show("Soil", Look::Black, soil)?;
    let mut leaves = Vec::new();
    for (count, lean, long, start) in [(7, 1.15, 30.0, 0.0), (5, 0.65, 34.0, 0.45), (3, 0.25, 30.0, 0.9)] {
        for k in 0..count {
            let angle = TAU * (f64::from(k) / f64::from(count)) + start;
            let way = Vec3::new(angle.cos() * f64::sin(lean), angle.sin() * f64::sin(lean), f64::cos(lean));
            let root = Vec3::new(angle.cos() * 6.0, angle.sin() * 6.0, soil_top + 1.0 + (PI / 2.0 - lean) * 3.0);
            let middle = root + way * (long * 0.45);
            leaves.push(cone(&mut stage.shapes, end(root, 2.5), end(middle, 5.5))?);
            leaves.push(cone(&mut stage.shapes, end(middle + way * 0.1, 5.5), end(root + way * long, 0.0))?);
        }
    }
    let bodies: Vec<&Body> = leaves.iter().collect();
    let all = echoes_kernel::join(&stage.shapes, &bodies)?;
    stage.show("Leaves", Look::Green, all)
}
