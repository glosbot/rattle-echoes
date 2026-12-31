// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The unclean booleans and the repair of this crate against OpenCascade and OpenSCAD. The meshes are read from the case
//! files; the result becomes a body with flat faces, which is measured.
//! `judged.rs` finds the case files by CARGO_MANIFEST_DIR; our build sets it for tests whose own folder names it, as here.

use body::{Mesh, Shapes};
use judged::{Case, Ours};
use mesh::repair::{Holes, Repair, repair};
use mesh::to_body::flat;
use mesh::unclean::{Inside, common, cut, join};
use num::{Error, Result, Vec3};

#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;

/// A mesh out of two parameters of a case: its points and its triangles.
fn mesh_of(case: &Case, points: &str, triangles: &str) -> Mesh {
    let points = case.rows(points).iter().map(|p| Vec3::new(p[0], p[1], p[2])).collect();
    let triangles: Vec<[u32; 3]> = case.rows(triangles).iter().map(|t| [t[0], t[1], t[2]].map(|i| i as u32)).collect();
    let surfaces = vec![0; triangles.len()];
    Mesh { points, triangles, surfaces }
}

fn inside_of(case: &Case) -> Result<Inside> {
    match case.word("inside") {
        "positive" => Ok(Inside::Positive),
        "odd" => Ok(Inside::Odd),
        "notzero" => Ok(Inside::NotZero),
        word => Err(Error::argument(format!("an unknown kind of inside: {word}"))),
    }
}

/// The mesh as a body with flat faces, measured. `near` is the distance for points in one plane.
fn measured(mesh: &Mesh, near: f64) -> Result<Ours> {
    if mesh.triangles.is_empty() {
        return Ok(Ours::default());
    }
    mesh.check().map_err(|why| Error::broken(format!("the mesh is not sound: {why}")))?;
    let mut shapes = Shapes::default();
    let body = flat(&mut shapes, mesh, near)?;
    ours::body(&shapes, &body)
}

#[test]
fn mesh_bodies_boolean() {
    judged::compare("mesh-bodies-boolean", |case| {
        let count = case.number("count") as usize;
        let meshes: Vec<Mesh> = (1..=count).map(|i| mesh_of(case, &format!("p{i}"), &format!("t{i}"))).collect();
        let all: Vec<&Mesh> = meshes.iter().collect();
        let inside = inside_of(case)?;
        let made = match case.word("op") {
            "join" => join(&all, inside)?,
            "cut" => cut(all[0], &all[1..], inside)?,
            "common" => common(&all, inside)?,
            word => return Err(Error::argument(format!("an unknown operation: {word}"))),
        };
        measured(&made, case.number("near"))
    });
}

#[test]
fn mesh_bodies_repair() {
    judged::compare("mesh-bodies-repair", |case| {
        let holes = match case.word("holes") {
            "flat" => Holes::Flat,
            "smooth" => Holes::Smooth,
            "leave" => Holes::Leave,
            word => return Err(Error::argument(format!("an unknown kind of holes: {word}"))),
        };
        let how = Repair {
            near: case.number("near"),
            gap: case.number("gap"),
            holes,
            inside: Some(inside_of(case)?),
            thin: case.number("thin"),
            crumbs: case.number("crumbs"),
            ..Repair::default()
        };
        let (made, _) = repair(&mesh_of(case, "points", "tris"), &how)?;
        // Points that were joined may lie this far beside a plane
        measured(&made, case.number("flat"))
    });
}
