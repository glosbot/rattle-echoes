// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A combination wrench as a CAD program writes it out, long needle triangles and all, made even for a simulation.

use super::netted::{evenness, netted};
use crate::draw::at;
use crate::meshes::mesh_boolean::facet::{ngon, prism};
use crate::meshes::mesh_repair::skin::volume;
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::meshes::even::{Even, even};
use echoes_kernel::{Body, Error, Mesh, Result, Shapes, Vec3, cut, join};
use std::f64::consts::TAU;

pub(super) const EXAMPLE: Example = Example {
    key: "wrench",
    name: "Wrench meshed for a simulation",
    about: "A wrench with a ring end and an open end. The triangles of the exported part run from one end of a flat \
            side to the other and no simulation likes them. Even triangles of one size replace them on the same skin.",
    look_at: "Behind, the needles as exported; in front, the even net. Shorter sides give a finer net. Where the skin \
              is round, sides become shorter by themselves so that the distance is kept.",
    variants: &["even triangles"],
    settings: &[
        Setting::length("length", "Wanted length of a side", 4.2, 3.6, 6.0),
        Setting::length("within", "Largest distance from the exported skin", 0.15, 0.1, 0.3),
        Setting::length("thickness", "Thickness of the wrench", 7.0, 5.0, 9.0),
        Setting::length("size", "Width of the two openings", 17.0, 15.0, 19.0),
    ],
    build,
};

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    stage.step("Exported wrench", "Handle, ring and open head, meshed by a program that only cares about the shape.");
    let thickness = values.number("thickness")?;
    let exact = wrench(&mut stage.shapes, thickness, values.number("size")?)?;
    let raw: Mesh = exact.mesh.clone();
    let shown = netted(&mut stage.shapes, &tilted(&raw, Vec3::new(0.0, 18.0, 30.0)))?;
    stage.show("Wrench as exported", Look::Grey, shown)?;

    stage.step("Even triangles", "Long sides are halved, short ones vanish and points spread, all on the old skin.");
    let (length, within) = (values.number("length")?, values.number("within")?);
    let made = even(&raw, &Even { finest: length / 3.0, ..Even::new(length, within) })?;
    if made.apart.most() > 1.01 * within {
        return Err(Error::broken("the even mesh lies farther away than allowed"));
    }
    let shown = netted(&mut stage.shapes, &tilted(&made.mesh, Vec3::new(0.0, -18.0, -10.0)))?;
    stage.show("Wrench with even triangles", Look::Blue, shown)?;

    evenness(stage, "Exported", &raw)?;
    evenness(stage, "Even", &made.mesh)?;
    stage.note("Largest distance between the two skins", made.apart.most(), "mm");
    stage.note("Volume before", volume(&raw), "mm³");
    stage.note("Volume after", volume(&made.mesh), "mm³");
    Ok(())
}

/// The mesh leant towards the viewer, so that one looks into the jaw and the hexagon, and shifted.
fn tilted(mesh: &Mesh, by: Vec3) -> Mesh {
    let (sin, cos) = 45.0f64.to_radians().sin_cos();
    let lean = |p: &Vec3| Vec3::new(p.x, p.y * cos - p.z * sin, p.y * sin + p.z * cos) + by;
    Mesh { points: mesh.points.iter().map(lean).collect(), ..mesh.clone() }
}

/// The ring end lies at the origin, the open head 130 mm along x, its jaw turned by 15 degrees.
fn wrench(shapes: &mut Shapes, thickness: f64, size: f64) -> Result<Body> {
    // Round things as sixty flat strips, as an export with a coarse setting writes them.
    let up = Vec3::Z * thickness;
    let handle = prism(shapes, &[at(8.0, -5.0), at(122.0, -7.0), at(122.0, 7.0), at(8.0, 5.0)], up)?;
    let ring = prism(shapes, &ngon(at(0.0, 0.0), 0.95 * size, 60, 0.05), up)?;
    let head = prism(shapes, &ngon(at(130.0, 0.0), 1.2 * size, 60, 0.05), up)?;
    let whole = join(shapes, &[&handle, &ring, &head])?;

    let corner = |i: u32| {
        let turn = TAU * f64::from(i) / 6.0;
        at(turn.cos(), turn.sin()) * (size / 3.0f64.sqrt()) - Vec3::Z
    };
    let nut: Vec<Vec3> = (0..6).map(corner).collect();
    // Two parallel flats as far apart as the hexagon is wide, open outwards, and a hollow for its corner at the bottom.
    let (sin, cos) = 15.0f64.to_radians().sin_cos();
    let w = size / 2.0;
    let turned = |x: f64, y: f64| at(130.0 + x * cos - y * sin, x * sin + y * cos);
    let opening = [(-0.2, -1.0), (3.0, -1.0), (3.0, 1.0), (-0.2, 1.0), (-0.65, 0.0)];
    let jaw = opening.map(|(x, y): (f64, f64)| turned(x * size, y * w) - Vec3::Z);
    let through = Vec3::Z * (thickness + 2.0);
    let nut = prism(shapes, &nut, through)?;
    let jaw = prism(shapes, &jaw, through)?;
    cut(shapes, &whole, &[&nut, &jaw])
}
