// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A faceted planter: a file of many small triangles becomes a solid of a few flat faces, which can then be drilled.

use super::pivot::sides_of;
use crate::draw::{block, wires};
use crate::meshes::mesh_repair::skin::{add, placed, volume};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::hole::{Depth, Hole, hole};
use echoes_kernel::meshes::repair::{Repair, repair};
use echoes_kernel::meshes::to_body::flat;
use echoes_kernel::{Axis, Body, Matrix, Mesh, Result, Vec3, cut, measure, moved, topology};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "planter",
    name: "Faceted planter from a mesh",
    about: "A planter with a skin of slanted facets, saved as thousands of small triangles. Triangles that lie in one \
            plane become one flat face, and the result is a true solid: a hollow for the plant and a drain hole are \
            drilled into it, which a mesh could not take.",
    look_at: "Behind, the file with all its small triangles and beside it the solid with one face for each facet. In \
              front the finished planter and a copy cut open that shows the hollow and the drain hole.",
    variants: &["one flat face for each triangle, neighbours in one plane merged"],
    settings: &[
        Setting::count("facets", "Corners of the planter", 6, 5, 8),
        Setting::count("fine", "Small triangles along each side", 6, 2, 10),
        Setting::length("width", "Radius of the hollow", 28.0, 20.0, 29.0),
        Setting::length("depth", "Depth of the hollow", 55.0, 30.0, 62.0),
    ],
    build,
};

/// The radius of the foot, the waist and the rim, and the heights of the waist and the rim.
const RADII: [f64; 3] = [34.0, 48.0, 42.0];
const HEIGHTS: [f64; 3] = [0.0, 34.0, 72.0];
/// The radius of the drain hole.
const DRAIN: f64 = 5.0;

/// The corners of one level. Every other level is turned by half a corner, so that the sides become triangles.
fn level(number: usize, corners: u32) -> Vec<Vec3> {
    let corner = |i: u32| {
        let turn = TAU * (f64::from(i) + 0.5 * (number % 2) as f64) / f64::from(corners);
        Vec3::new(RADII[number] * turn.cos(), RADII[number] * turn.sin(), HEIGHTS[number])
    };
    (0..corners).map(corner).collect()
}

/// The facets, each a triangle seen from outside counter-clockwise. Foot and rim are cut like a cake.
fn facets(corners: u32) -> Vec<[Vec3; 3]> {
    let levels = [level(0, corners), level(1, corners), level(2, corners)];
    let n = corners as usize;
    let mut all = Vec::new();
    for i in 0..n {
        let j = (i + 1) % n;
        // Lower band: the waist is turned ahead of the foot.
        let [a, b, c, d] = [levels[0][i], levels[0][j], levels[1][i], levels[1][j]];
        all.extend([[a, b, c], [b, d, c]]);
        // Upper band: the rim is turned back again, over the corners of the foot.
        let [e, f] = [levels[2][i], levels[2][j]];
        all.extend([[c, f, e], [c, d, f]]);
        all.push([Vec3::new(0.0, 0.0, HEIGHTS[0]), b, a]);
        all.push([Vec3::new(0.0, 0.0, HEIGHTS[2]), e, f]);
    }
    all
}

/// The file: each facet in small triangles, every one with corners of its own.
fn file(corners: u32, fine: u32) -> Mesh {
    let mut mesh = Mesh::default();
    let n = f64::from(fine);
    for [a, b, c] in facets(corners) {
        let at = |i: u32, j: u32| a + (b - a) * (f64::from(i) / n) + (c - a) * (f64::from(j) / n);
        for i in 0..fine {
            for j in 0..fine - i {
                add(&mut mesh, [at(i, j), at(i + 1, j), at(i, j + 1)], 0);
                if i + j + 1 < fine {
                    add(&mut mesh, [at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)], 0);
                }
            }
        }
    }
    mesh
}

/// The volume between levels after the formula for a prismatoid: h/6 (bottom + 4 middle + top).
fn prismatoid(corners: u32) -> f64 {
    let area = |ring: &[Vec3]| {
        let next = ring.iter().cycle().skip(1);
        ring.iter().zip(next).map(|(p, q)| (p.x * q.y - q.x * p.y) / 2.0).sum::<f64>()
    };
    let flat = f64::from(corners) / 2.0 * (TAU / f64::from(corners)).sin();
    let mut total = 0.0;
    for band in 0..2 {
        let (low, high) = (level(band, corners), level(band + 1, corners));
        // Half way up, the ring has the middles of all slanted edges.
        let (first, second) = if band == 0 { (&low, &high) } else { (&high, &low) };
        let middle: Vec<Vec3> = (0..corners as usize)
            .flat_map(|i| [(first[i] + second[i]) * 0.5, (first[(i + 1) % corners as usize] + second[i]) * 0.5])
            .collect();
        let ends = flat * (RADII[band] * RADII[band] + RADII[band + 1] * RADII[band + 1]);
        total += (HEIGHTS[band + 1] - HEIGHTS[band]) / 6.0 * (ends + 4.0 * area(&middle));
    }
    total
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (corners, fine) = (values.count("facets")?, values.count("fine")?);
    let (width, depth) = (values.number("width")?, values.number("depth")?);
    let top = HEIGHTS[2];
    // Two rows of two, so that nothing covers anything: the file and the solid behind, the planter in front.
    let [left, right] = [-62.0, 62.0].map(|x| Vec3::X * x);
    let [back, ahead] = [115.0, -115.0].map(|y| Vec3::Y * y);

    stage.step("Mesh", "The file: each facet is cut into many small triangles, and none shares a corner with another.");
    let loose = file(corners, fine);
    stage.note("Triangles in the file", loose.triangles.len() as f64, "");
    let (mesh, _) = repair(&loose, &Repair::default())?;
    let shown = placed(&mesh, left + back);
    let skin = Body { solid: false, ..flat(&mut stage.shapes, &shown, 1e-6)? };
    stage.show("Mesh from the file", Look::White, skin)?;
    let edges = wires(&mut stage.shapes, &sides_of(&placed(&loose, left + back))?, 0.4)?;
    stage.mark("Sides of the triangles", edges)?;

    stage.step("Solid", "Points are joined; triangles in one plane become one face.");
    let solid = flat(&mut stage.shapes, &mesh, 1e-6)?;
    let faces = topology(&stage.shapes, &solid)?.faces.len();
    // Six slanted and flat pieces for each corner; foot and rim are one face each.
    stage.proof("Faces of the solid", faces as f64, "", f64::from(4 * corners + 2));
    let full = measure(&stage.shapes, &solid)?.volume;
    stage.proof("Volume of the solid", full, "mm³", prismatoid(corners));
    stage.proof("Volume that the triangles enclose", volume(&mesh), "mm³", full);
    let aside = Matrix { origin: right + back, ..Matrix::IDENTITY };
    let plain = moved(&mut stage.shapes, &solid, &aside)?;
    stage.show("Solid with flat faces", Look::Steel, plain)?;

    stage.step("Drill", "A wide flat hole for the plant from above, and a drain hole through the rest of the bottom.");
    let down = Axis { origin: Vec3::Z * top, direction: -Vec3::Z };
    let found = topology(&stage.shapes, &solid)?;
    let pot = Hole { tip: None, ..Hole::new(2.0 * width, Depth::Shoulder(depth)) };
    let hollow = hole(&mut stage.shapes, &solid, &found, &[down], &pot)?;
    let found = topology(&stage.shapes, &hollow)?;
    let under = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    let drain = Hole { tip: None, ..Hole::new(2.0 * DRAIN, Depth::Shoulder(top - depth + 1.0)) };
    let planter = hole(&mut stage.shapes, &hollow, &found, &[under], &drain)?;
    let expected = full - PI * width * width * depth - PI * DRAIN * DRAIN * (top - depth);
    stage.proof("Volume of the planter", measure(&stage.shapes, &planter)?.volume, "mm³", expected);
    let aside = Matrix { origin: left + ahead, ..Matrix::IDENTITY };
    let whole = moved(&mut stage.shapes, &planter, &aside)?;
    stage.show("Planter", Look::Copper, whole)?;

    stage.step("Cut open", "A copy without its front half: the walls, the hollow and the drain hole.");
    let front = block(&mut stage.shapes, Vec3::new(-60.0, -60.0, -5.0), Vec3::new(60.0, 0.0, 90.0))?;
    let half = cut(&stage.shapes, &planter, &[&front])?;
    let aside = Matrix { origin: right + ahead, ..Matrix::IDENTITY };
    let half = moved(&mut stage.shapes, &half, &aside)?;
    stage.show("Planter, cut open", Look::Copper, half)
}
