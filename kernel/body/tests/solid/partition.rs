// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The small cases with exact answers once more, made from the rooms of a partition.

use crate::cases::{Case, compare, read};
use body::partition::Partition;
use body::{Body, Mesh, Shapes};
use geom::{Frame, Surface};
use num::Vec3;

/// The bodies of a case, each flat face with the number of its plane.
fn bodies(shapes: &mut Shapes, case: &Case) -> Vec<Body> {
    let mut made = Vec::new();
    for (kind, _, mesh) in &case.inputs {
        let mut mesh = mesh.clone();
        for (i, t) in mesh.triangles.iter().enumerate() {
            let [a, b, c] = t.map(|i| mesh.points[i as usize]);
            let frame = Frame::around(a, (b - a).cross(c - a)).unwrap_or(Frame { origin: a, ..Frame::WORLD });
            mesh.surfaces[i] = shapes.number(Surface::Plane { frame });
        }
        made.push(Body { mesh, solid: kind == "solid" });
    }
    made
}

/// What an operation leaves, from the rooms. `None` when a part does not touch the sheet that splits it.
fn made(shapes: &Shapes, bodies: &[&Body], operation: &str) -> Result<Option<Mesh>, String> {
    let parts = Partition::new(shapes, bodies).map_err(|error| error.text)?;
    let rooms = parts.rooms();
    let all = 0..rooms.len() as u32;
    let inside = |room: u32| &rooms[room as usize].inside;
    let chosen: Vec<u32> = match operation {
        "cut" => all.filter(|&room| *inside(room) == [0]).collect(),
        "join" => all.filter(|&room| !inside(room).is_empty()).collect(),
        "common" => all.filter(|&room| inside(room).len() == bodies.len()).collect(),
        side => {
            let mut sides = vec![[0.0; 2]; rooms.len()];
            for piece in parts.pieces().iter().filter(|piece| piece.body == 1) {
                for (i, room) in piece.rooms.iter().enumerate() {
                    if let Some(room) = room {
                        sides[*room as usize][i] += parts.area(piece);
                    }
                }
            }
            if sides.contains(&[0.0; 2]) {
                return Ok(None);
            }
            all.filter(|&room| !inside(room).is_empty())
                .filter(|&room| (sides[room as usize][0] > sides[room as usize][1]) == (side == "front"))
                .collect()
        }
    };
    Ok(Some(parts.solids(shapes, &[chosen]).map_err(|error| error.text)?.remove(0).mesh))
}

#[test]
fn the_small_cases_from_rooms() {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../cases");
    let mut files: Vec<_> = std::fs::read_dir(folder)
        .expect(folder)
        .map(|file| file.expect("a file").path())
        .filter(|file| file.extension().is_some_and(|end| end == "txt"))
        .collect();
    files.sort();
    let (mut right, mut left, mut wrong) = (0, 0, Vec::new());
    for file in files {
        let case = read(&std::fs::read_to_string(file).expect("a case"));
        let mut shapes = Shapes::default();
        let own = bodies(&mut shapes, &case);
        for answer in &case.answers {
            let find = |name: &String| case.inputs.iter().position(|input| input.1 == *name).expect("an input");
            let places: Vec<usize> = answer.question[1..].iter().map(find).collect();
            let chosen: Vec<&Body> = places.iter().map(|&i| &own[i]).collect();
            let given: Vec<&Mesh> = places.iter().map(|&i| &case.inputs[i].2).collect();
            let faults = match made(&shapes, &chosen, &answer.question[0]) {
                Ok(Some(mesh)) => compare(&mesh, answer, &given, case.thin),
                Ok(None) => {
                    left += 1;
                    continue;
                }
                Err(text) => vec![text],
            };
            if faults.is_empty() {
                right += 1;
            } else {
                wrong.push(format!("{}, {}: {}", case.name, answer.question.join(" "), faults.join("; ")));
            }
        }
    }
    println!("{right} right, {left} without a sheet at every part, {} wrong", wrong.len());
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn nothing_and_no_number() {
    let shapes = Shapes::default();
    let empty = Body { mesh: Mesh::default(), solid: true };
    assert!(Partition::new(&shapes, &[&empty]).expect("nothing").rooms().is_empty());
    assert!(Partition::new(&shapes, &[]).expect("nothing").rooms().is_empty());
    let points = vec![Vec3::ZERO, Vec3::X, Vec3::new(0.0, f64::NAN, 0.0)];
    let sheet = Body { mesh: Mesh { points, triangles: vec![[0, 1, 2]], surfaces: vec![0] }, solid: false };
    assert!(Partition::new(&shapes, &[&sheet]).is_err());
}
