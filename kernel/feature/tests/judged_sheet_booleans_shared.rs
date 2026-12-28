// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Common faces of neighbouring solids against OpenCascade, OpenSCAD and formulas.

#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;
mod sheet_booleans;

use body::partition::{Shared, common_face, with_common_faces};
use body::{Body, Shapes, measure, topology};
use feature::sphere;
use judged::{Case, Ours, compare};
use num::{Result, Vec3};
use sheet_booleans::{block, pin, vec};

fn primitive(shapes: &mut Shapes, kind: &str, v: &[f64]) -> Result<Body> {
    match kind {
        "block" => block(shapes, &v[3..], &v[..3]),
        "pin" => pin(shapes, v[3], v[4], &v[..3], Vec3::Z),
        "xpin" => pin(shapes, v[3], v[4], &v[..3], Vec3::X),
        "orb" => sphere(shapes, vec(&v[..3]), v[3]),
        "frustum" => {
            let end = |z: f64, radius: f64| feature::End { centre: Vec3::new(v[0], v[1], z), radius };
            feature::cone(shapes, end(v[2], v[3]), end(v[2] + v[5], v[4]))
        }
        other => panic!("an unknown kind of body: {other}"),
    }
}

/// The bodies of a case; a parameter `a_less` is taken out of the body `a`.
fn build(shapes: &mut Shapes, case: &Case) -> Result<Vec<Body>> {
    let mut all = Vec::new();
    for letter in &["a", "b", "c", "d"][..case.number("n") as usize] {
        let mut body = primitive(shapes, case.word(&format!("{letter}_kind")), &case.list(letter))?;
        if case.list("less")[all.len()] == 1.0 {
            let less = format!("{letter}_less");
            let tool = primitive(shapes, case.word(&format!("{less}_kind")), &case.list(&less))?;
            body = body::cut(shapes, &body, &[&tool])?;
        }
        all.push(body);
    }
    Ok(all)
}

/// The corners of the triangles of one surface, each triangle turned so that its smallest corner comes first.
fn triangles(body: &Body, surface: u32) -> Vec<[[u64; 3]; 3]> {
    let own = body.mesh.triangles.iter().zip(&body.mesh.surfaces).filter(|(_, s)| **s == surface);
    own.map(|(t, _)| {
        let mut corners = t.map(|i| {
            let p = body.mesh.points[i as usize];
            [p.x, p.y, p.z].map(f64::to_bits)
        });
        let first = (0..3).min_by_key(|&i| corners[i]).unwrap_or(0);
        corners.rotate_left(first);
        corners
    })
    .collect()
}

/// How many triangles of a shared face are not in the other body with the same corners, looking the other way.
fn unmatched(made: &[Body], shared: &Shared) -> usize {
    let [a, b] = shared.bodies.map(|i| triangles(&made[i as usize], shared.surface));
    let missing = a.iter().filter(|[x, y, z]| !b.contains(&[*x, *z, *y])).count();
    missing + a.len().abs_diff(b.len()) + usize::from(a.is_empty())
}

fn make(case: &Case) -> Result<Ours> {
    let mut shapes = Shapes::default();
    let all = build(&mut shapes, case)?;
    let (made, shared) = with_common_faces(&mut shapes, &all.iter().collect::<Vec<_>>())?;
    let mut values: Vec<(String, Vec<f64>)> = Vec::new();
    let mut add = |name: String, x: f64| values.push((name, vec![x]));
    let mut middles: Vec<(String, Vec<f64>)> = Vec::new();
    add("shared".into(), shared.len() as f64);
    add("unmatched".into(), shared.iter().map(|s| unmatched(&made, s)).sum::<usize>() as f64);
    let mut total = 0.0;
    for (number, body) in made.iter().enumerate() {
        let faces = topology(&shapes, body)?.faces.len();
        let size = measure(&shapes, body)?;
        total += size.volume;
        add(format!("volume{}", number + 1), size.volume);
        add(format!("area{}", number + 1), size.area);
        add(format!("faces{}", number + 1), faces as f64);
    }
    add("total".into(), total);
    let mut faces = Vec::new();
    for s in &shared {
        let face = common_face(&mut shapes, &made[s.bodies[0] as usize], s)?;
        topology(&shapes, &face)?;
        let size = measure(&shapes, &face)?;
        faces.push((size.area, size.centre));
    }
    let round = |x: f64| (x * 1e4).round() as i64;
    faces.sort_by_key(|&(area, c)| [area, c.x, c.y, c.z].map(round));
    let mut pairs: Vec<u32> = shared.iter().map(|s| 10 * (s.bodies[0] + 1) + s.bodies[1] + 1).collect();
    pairs.sort_unstable();
    for (number, pair) in pairs.iter().enumerate() {
        add(format!("pair{}", number + 1), f64::from(*pair));
    }
    for (number, (area, c)) in faces.iter().enumerate() {
        add(format!("common{}", number + 1), *area);
        middles.push((format!("middle{}", number + 1), vec![c.x, c.y, c.z]));
    }
    values.extend(middles);
    Ok(Ours { values, ..Ours::default() })
}

#[test]
fn common_faces_of_neighbours() {
    compare("sheet-booleans-shared", make);
}
