// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The cases of the two judges for the files that we write. Our side judges the file: the body is made with our kernel,
//! written as STEP, read back with `io::step::read` and `body::faces::body`, and what came back is measured.

#[path = "../write/bodies.rs"]
#[allow(dead_code)]
mod bodies;
#[path = "../../../cases/judged.rs"]
mod judged;
#[path = "../step_faults/make.rs"]
mod make;
mod more;
#[path = "../../../cases/ours.rs"]
mod ours;
mod seam;
#[path = "../step_faults/seen.rs"]
#[allow(dead_code)]
mod seen;
mod tubes;
mod turned;

use body::{Body, Mesh, Shapes};
use judged::{Case, Ours};
use num::{Error, Result};

/// How far an edge of a file may lie from its faces and corners, in millimetres.
const EDGE: f64 = 1e-3;

/// Writes the body, reads the file and measures what came back.
fn through_a_file(case: &Case, shapes: &Shapes, body: &Body) -> Result<Ours> {
    let file = seen::written(shapes, body).map_err(|why| Error::broken(format!("not written: {why}")))?;
    let (gap, at) = file.gap();
    println!("GAP {} {}: {gap:.1e} mm, notes {:?}", case.operation, case.name, file.notes);
    // With STEP_KEEP the files stay in that folder, for `step_faults/judge.py`, which lets OpenCascade read them
    if let Ok(folder) = std::env::var("STEP_KEEP") {
        file.keep(std::path::Path::new(&folder), &case.name);
    }
    if let Some(note) = file.notes.iter().find(|note| note.contains("other programs read")) {
        return Err(Error::broken(format!("the judges read the file right, but the writer says: {note}")));
    }
    if gap > EDGE {
        return Err(Error::broken(format!("an edge of the file is {gap} mm beside its face at {at:?}")));
    }
    let (mut read, mut mesh) = (Shapes::default(), Mesh::default());
    for exact in file.bodies() {
        let part = body::faces::body(&mut read, exact)?;
        let before = mesh.points.len() as u32;
        mesh.points.extend(part.mesh.points);
        mesh.triangles.extend(part.mesh.triangles.iter().map(|t| t.map(|corner| corner + before)));
        mesh.surfaces.extend(part.mesh.surfaces);
    }
    ours::body(&read, &Body { mesh, solid: body.solid })
}

type Make = fn(&mut Shapes, &Case) -> Result<Body>;

fn compare(name: &str, make: Make) {
    judged::compare(name, |case| {
        let mut shapes = Shapes::default();
        let body = make(&mut shapes, case)?;
        through_a_file(case, &shapes, &body)
    });
}

#[test]
fn seams() {
    compare("step-faults", seam::make);
}

#[test]
fn tubes_and_grooves() {
    compare("step-faults_tubes", tubes::make);
}

#[test]
fn turned_arcs() {
    compare("step-faults_turned", turned::make);
}

#[test]
fn roundings_strips_and_places() {
    compare("step-faults_more", more::make);
}
