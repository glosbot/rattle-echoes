// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The walls and offsets of this crate against OpenCascade and OpenSCAD. The meshes and what is asked for are read from
//! the case file; the result becomes a body with flat faces, which is measured.
//! `judged.rs` finds the case files by CARGO_MANIFEST_DIR; our build sets it for tests whose own folder names it, as here.
//!
//! A round result has thousands of small flat facets and none of the faces and edges of the judges; volume, area, centre,
//! box and inertia are those of the facets. A facet of a step of the angle a is turned against the round by a / 2, more
//! than the normals may differ (0.1 degrees), however small the distance that the wall asks for is. So the normals are
//! those of the exact planes, cylinders and balls that `to_body::body` finds through the corners, and each place of the
//! judges has to lie as near to the facets as to those surfaces.

use body::measure::Tree;
use body::{Mesh, Shapes};
use judged::{Beside, Case};
use mesh::to_body::{ToBody, body, flat};
use mesh::wall::{Corners, Wall, offset, wall};
use num::{Error, Result, Vec3};

#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;

fn mesh_of(case: &Case) -> Mesh {
    let points = case.rows("points").iter().map(|p| Vec3::new(p[0], p[1], p[2])).collect();
    let triangles: Vec<[u32; 3]> = case.rows("tris").iter().map(|t| [t[0], t[1], t[2]].map(|i| i as u32)).collect();
    let surfaces = vec![0; triangles.len()];
    Mesh { points, triangles, surfaces }
}

fn corners_of(case: &Case) -> Result<Corners> {
    match case.word("corners") {
        "sharp" => Ok(Corners::Sharp),
        "round" => Ok(Corners::Round),
        word => Err(Error::argument(format!("an unknown kind of corners: {word}"))),
    }
}

fn made_of(case: &Case) -> Result<Mesh> {
    let (mesh, corners, within) = (mesh_of(case), corners_of(case)?, case.number("within"));
    match case.word("op") {
        "wall" => {
            let how = Wall { inside: case.number("inside"), outside: case.number("outside"), corners, within };
            Ok(wall(&mesh, &how)?.mesh)
        }
        "offset" => offset(&mesh, case.number("distance"), corners, within),
        word => Err(Error::argument(format!("an unknown operation: {word}"))),
    }
}

/// The distance from the facets and from the exact surfaces through their corners, the larger of both, and the angle
/// between the normals on those surfaces.
fn surfaces(mesh: Mesh) -> Result<Beside> {
    let mut shapes = Shapes::default();
    let found = body(&mut shapes, &mesh, &ToBody::default())?;
    let exact = ours::body(&shapes, &found.body)?.beside.ok_or_else(|| Error::broken("no surfaces"))?;
    let facets = Tree::new(&mesh)?;
    Ok(Box::new(move |p: [f64; 3], n: [f64; 3]| {
        let (distance, angle) = exact(p, n);
        (distance.max(facets.nearest(Vec3::new(p[0], p[1], p[2])).distance), angle)
    }))
}

#[test]
fn mesh_shapes_wall() {
    judged::compare("mesh-shapes-wall", |case| {
        let made = made_of(case)?;
        made.check().map_err(|why| Error::broken(format!("the mesh is not sound: {why}")))?;
        let mut shapes = Shapes::default();
        let faceted = flat(&mut shapes, &made, case.number("near"))?;
        let mut ours = ours::body(&shapes, &faceted)?;
        match case.word("shade") {
            "flat" => {}
            "round" => {
                ours.without = &["faces", "edges"];
                ours.faces = Vec::new();
                ours.beside = Some(surfaces(made)?);
            }
            word => return Err(Error::argument(format!("an unknown kind of result: {word}"))),
        }
        Ok(ours)
    });
}
