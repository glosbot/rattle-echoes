// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A clock pinion beside its triangles.

use super::facets::{check, show};
use crate::draw::{circle, level, polygon, raise, round_hole};
use crate::meshes::mesh_boolean::facet::shifted;
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Body, Result, Shapes, Vec3, join};
use std::f64::consts::TAU;

pub(super) const EXAMPLE: Example = Example {
    key: "pinion",
    name: "Watch pinion and its triangles",
    about: "A small toothed wheel of a watch with a bore and a hub. Flat tooth flanks need only two triangles each, \
            while round hub and bore are cut into many, so that no triangle lies farther than 0.002 mm off.",
    look_at: "Behind the pinion as one sees it, in front every triangle of its mesh. Compare the flat flanks with the round \
              bore. Add teeth, or make the module larger, and watch the number of triangles.",
    variants: &["within 0.002 mm, closed"],
    settings: &[
        Setting::count("teeth", "Teeth", 12, 11, 18),
        Setting::factor("module", "Size of a tooth (module) in mm", 0.15, 0.12, 0.3),
        Setting::count("holes", "Holes through the wheel", 4, 0, 5),
    ],
    build,
};

const FACTOR: f64 = 10.0;

/// The pinion, `k` times its real size.
fn pinion(shapes: &mut Shapes, teeth: u32, m: f64, holes: u32, k: f64) -> Result<Body> {
    let m = m * k;
    let pitch = m * f64::from(teeth) / 2.0;
    let (root, tip) = (pitch - 1.25 * m, pitch + m);
    let step = TAU / f64::from(teeth);
    let at = |angle: f64, r: f64| Vec3::new(r * angle.cos(), r * angle.sin(), 0.0);
    let corners: Vec<Vec3> = (0..teeth)
        .flat_map(|i| {
            let a = step * f64::from(i);
            [at(a, root), at(a + 0.2 * step, tip), at(a + 0.4 * step, tip), at(a + 0.6 * step, root)]
        })
        .collect();
    let mut borders = vec![polygon(&corners)?, round_hole(Vec3::ZERO, 0.22 * pitch)];
    for i in 0..holes {
        let a = TAU * f64::from(i) / f64::from(holes) + 0.3;
        borders.push(round_hole(at(a, 0.62 * pitch), 0.12 * pitch));
    }
    let wheel = raise(shapes, &level(0.0), &borders, 0.3 * k)?;
    let hub = [circle(Vec3::ZERO, 0.42 * pitch), round_hole(Vec3::ZERO, 0.22 * pitch)];
    let hub = raise(shapes, &level(0.2 * k), &hub, 0.4 * k)?;
    join(shapes, &[&wheel, &hub])
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (teeth, m, holes) = (values.count("teeth")?, values.number("module")?, values.count("holes")?);
    stage.step("Pinion", "A toothed outline with a bore and holes is raised 0.3 mm and joined with a hub.");
    let small = pinion(&mut stage.shapes, teeth, m, holes, 1.0)?;
    // Built again at ten times the size, so that its own mesh is as fine as it should be there.
    let large = pinion(&mut stage.shapes, teeth, m, holes, FACTOR)?;
    let width = FACTOR * (m * f64::from(teeth) / 2.0 + m);
    let smooth = shifted(&mut stage.shapes, &large, Vec3::new(-width * 1.2, width * 0.5, 0.0))?;
    stage.show("Pinion, ten times as large", Look::Brass, smooth)?;

    stage.step("Its triangles", "The mesh is closed, with one hole through the body for the bore and for each hole.");
    check(stage, &small, holes + 1)?;

    stage.step("Magnified", "Every triangle of the mesh as a flat face, ten times as large.");
    show(stage, &small, FACTOR, Vec3::new(width * 1.2, -width * 0.5, 0.0))
}
