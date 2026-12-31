// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What the judged tests of the STEP reader share: a file of `tests/step`, and its bodies where the parts stand.

use crate::judged::{Case, Ours};
use crate::ours;
use body::measure::Patch;
use body::{Mesh, Shapes, faces, topology};
use io::exact::{Body, Edge, Face, Model};
use io::step::{Reading, Step, read_with};
use num::{Error, Matrix, Result};

/// The file `tests/step/NAME.step`.
pub fn read(name: &str, curves_on_surfaces: bool) -> Result<Step> {
    let path = format!("{}/tests/step/{name}.step", env!("CARGO_MANIFEST_DIR"));
    let data = std::fs::read(&path).map_err(|error| Error::broken(format!("{path}: {error}")))?;
    Ok(read_with(&data, &Reading { curves_on_surfaces, ..Reading::default() })?)
}

/// Every product of the model once for each place it has, with that place.
pub fn places(model: &Model) -> Vec<(usize, Matrix)> {
    let mut result = Vec::new();
    let mut waiting: Vec<(usize, Matrix)> = model.roots.iter().rev().map(|&root| (root, Matrix::IDENTITY)).collect();
    while let Some((product, place)) = waiting.pop() {
        assert!(result.len() < 10_000, "too many parts");
        result.push((product, place));
        let parts = model.products[product].parts.iter().rev();
        waiting.extend(parts.map(|part| (part.product, part.place.then(&place))));
    }
    result
}

/// All bodies of the model in their places. A place only turns and moves.
pub fn bodies(step: &Step) -> Result<Vec<Body>> {
    let mut result = Vec::new();
    for (product, place) in places(&step.model) {
        for body in &step.model.products[product].bodies {
            result.push(moved(body, &place)?);
        }
    }
    Ok(result)
}

fn moved(body: &Body, place: &Matrix) -> Result<Body> {
    if *place == Matrix::IDENTITY {
        return Ok(body.clone());
    }
    let gone = || Error::broken("a place that does not only turn and move");
    let faces =
        body.faces.iter().map(|face| Ok(Face { surface: face.surface.moved(place).ok_or_else(gone)?, ..face.clone() }));
    let edges =
        body.edges.iter().map(|edge| Ok(Edge { curve: edge.curve.moved(place).ok_or_else(gone)?, ..edge.clone() }));
    Ok(Body {
        faces: faces.collect::<Result<_>>()?,
        edges: edges.collect::<Result<_>>()?,
        corners: body.corners.iter().map(|p| place.point(*p)).collect(),
        ..body.clone()
    })
}

/// The exact faces of a file as one body of ours, each part at its place.
pub fn made(case: &Case) -> Result<Ours> {
    let step = read(case.word("file"), false)?;
    if !step.left_out.is_empty() {
        return Err(Error::broken(format!("left out: {:?}", step.left_out)));
    }
    let mut shapes = Shapes::default();
    let mut mesh = Mesh::default();
    let mut solid = true;
    for one in bodies(&step)? {
        let body = faces::body(&mut shapes, &one)?;
        solid &= body.solid;
        let first = mesh.points.len() as u32;
        mesh.points.extend(body.mesh.points);
        mesh.triangles.extend(body.mesh.triangles.iter().map(|t| t.map(|i| i + first)));
        mesh.surfaces.extend(body.mesh.surfaces);
    }
    let body = body::Body { mesh, solid };
    let mut ours = ours::body(&shapes, &body)?;
    exact_box(&shapes, &body, &mut ours)?;
    Ok(ours)
}

/// The box from the exact faces: that of `ours::body` comes from the corners of the triangles, which may miss a top.
fn exact_box(shapes: &Shapes, body: &body::Body, ours: &mut Ours) -> Result<()> {
    let parts = topology(shapes, body)?;
    let mut ends = [[f64::INFINITY; 3], [f64::NEG_INFINITY; 3]];
    for face in 0..parts.faces.len() {
        let one = Patch::new(shapes, &body.mesh, &parts, face)?.bounds(&Matrix::IDENTITY)?;
        for (i, (from, to)) in
            [(one.min.x, one.max.x), (one.min.y, one.max.y), (one.min.z, one.max.z)].into_iter().enumerate()
        {
            (ends[0][i], ends[1][i]) = (ends[0][i].min(from), ends[1][i].max(to));
        }
    }
    for (_, value) in ours.values.iter_mut().filter(|(name, _)| name == "box") {
        *value = ends.concat();
    }
    Ok(())
}
