// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Copies of faces against the two judges. Only the body and the numbers of its faces go into the pattern, not the tools
//! that made them.

#[path = "patterns/build.rs"]
mod build;
#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;

use body::{Body, Shapes, cut, join, topology};
use feature::{End, Row, circle, cone, mirror, repeated_faces, rows, sphere};
use judged::Case;
use num::{Matrix, Result, Vec3};

/// Told apart by how many numbers there are, as in the file of the cases.
fn solid(shapes: &mut Shapes, s: &[f64]) -> Result<Body> {
    let point = |i: usize| Vec3::new(s[i], s[i + 1], s[i + 2]);
    match s.len() {
        4 => sphere(shapes, point(0), s[3]),
        6 => build::block(shapes, [s[3] - s[0], s[4] - s[1], s[5] - s[2]], [s[0], s[1], s[2]]),
        7 => build::rod(shapes, point(0), point(3), s[6]),
        _ => cone(shapes, End { centre: point(0), radius: s[6] }, End { centre: point(3), radius: s[7] }),
    }
}

fn places(case: &Case) -> Result<Vec<Matrix>> {
    let n = case.list("numbers");
    match case.word("place") {
        "row" => {
            let step = Vec3::new(n[0], n[1], n[2]);
            rows(&Row { direction: step, count: n[3] as u32, spacing: step.length(), symmetric: false }, None)
        }
        "circle" => circle(&build::axis([0.0; 3], [0.0, 0.0, 1.0])?, n[0] as u32, n[1].to_radians(), n[2] != 0.0),
        _ => Ok(vec![Matrix::IDENTITY, mirror(&build::plane([n[3], n[4], n[5]], [n[0], n[1], n[2]])?)?]),
    }
}

#[test]
fn patterns_faces() {
    judged::compare("patterns_faces", |case| {
        let mut shapes = Shapes::default();
        let mut all = |name: &str| -> Result<Vec<Body>> {
            let mut all = Vec::new();
            // An empty list has one row without numbers.
            for s in case.rows(name).iter().filter(|s| !s.is_empty()) {
                all.push(solid(&mut shapes, s)?);
            }
            if case.word("prism") == &name[..name.len() - 1] {
                let [low, high] = case.two("heights");
                let outline = build::polygon(&build::points(&case.rows("outline")));
                all.push(build::prism(&mut shapes, &[outline], low, high)?);
            }
            Ok(all)
        };
        let [base, joins, cuts] = [all("base")?, all("joins")?, all("cuts")?];
        let base = join(&shapes, &base.iter().collect::<Vec<_>>())?;
        let mut one = base.clone();
        if !joins.is_empty() {
            one = join(&shapes, &[&one].into_iter().chain(&joins).collect::<Vec<_>>())?;
        }
        if !cuts.is_empty() {
            one = cut(&shapes, &one, &cuts.iter().collect::<Vec<_>>())?;
        }
        let parts = topology(&shapes, &one)?;
        let leave = case.number("leave");
        let new = |number: &u32| {
            let face = &parts.faces[*number as usize];
            !base.mesh.surfaces.contains(&face.surface) && (face.centre.z - leave).abs() > 1e-6
        };
        let chosen: Vec<u32> = (0..parts.faces.len() as u32).filter(new).collect();
        let all = repeated_faces(&mut shapes, &one, &parts, &chosen, &places(case)?)?;
        ours::body(&shapes, &all)
    });
}
