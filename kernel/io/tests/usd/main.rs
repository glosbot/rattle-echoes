// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! USD files, read back by `reader`, which somebody wrote after the published format who had not seen the writer.
// The reader of the cases finds them by CARGO_MANIFEST_DIR. `kernel/build.py` gives that only to tests that name it.

mod bodies;
#[path = "../../../cases/judged.rs"]
mod judged;
#[path = "../../../cases/ours.rs"]
mod ours;
mod reader;
mod rules;

use bodies::{one, place, stand};
use body::{Mesh, Shapes};
use io::{Item, Part, Scene, usd};
use judged::compare;
use num::Vec3;

/// Each body goes into a file. What comes back, the corners at their places and the triangles, is measured: only which
/// surface a triangle belongs to is not in the file and is taken from the body before.
#[test]
fn judged_files() {
    compare("files-2_usd", |case| {
        let at = case.three("at");
        let mut shapes = Shapes::default();
        let body = one(&mut shapes, case.word("shape"), &case.list("s"), Vec3::new(at[0], at[1], at[2]))?;
        let places: Vec<_> = case.rows("places").iter().map(|row| place(row)).collect();
        let items = places.iter().map(|&place| Item { name: "body", part: 0, place: Some(place) }).collect();
        let part = Part { name: "body", body: &body, look: None, faces: Vec::new() };
        let scene = Scene {
            name: case.name.as_str(),
            program: "test",
            shapes: &shapes,
            looks: Vec::new(),
            parts: vec![part],
            items,
        };
        let data = usd::write(&scene)?;
        let found = reader::parse(std::str::from_utf8(&data).unwrap()).meshes();
        assert_eq!(found.len(), places.len());
        let mut all = Mesh::default();
        for (one, matrix) in found.iter().zip(&places) {
            assert_eq!(one.is_closed(), body.solid, "every side of a triangle is walked once in each direction");
            // Only for the surfaces at this place
            let there = stand(&mut shapes, &body, matrix)?;
            let mirrored = one.place.determinant() < 0.0;
            let before = all.points.len() as u32;
            all.points.extend(one.world());
            all.triangles.extend(one.triangles.iter().map(|t| {
                let [a, b, c] = t.map(|corner| corner + before);
                if mirrored { [a, c, b] } else { [a, b, c] }
            }));
            all.surfaces.extend(&there.mesh.surfaces);
        }
        ours::body(&shapes, &body::Body { mesh: all, solid: body.solid })
    });
}
