// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Pieces of a mesh and groups of its triangles against the two judges.

#[path = "groups/build.rs"]
mod build;
#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;

use body::groups::{by_angle, combined, grow, only, pieces, without};
use body::measure::Tree;
use body::{Body, Mesh, Shapes, topology};
use feature::{End, Extrude, Radius, Rounding, cone, cuboid, extrude, fillet};
use geom::{Curve, Frame, Segment};
use judged::Case;
use num::{Error, Result, Vec3};
use std::collections::HashMap;
use std::f64::consts::TAU;

/// All bodies in one mesh, with one number for points in one place when `welded` is set.
fn beside(meshes: &[Mesh], welded: bool) -> Mesh {
    let mut all = Mesh::default();
    let mut known: HashMap<[u64; 3], u32> = HashMap::new();
    for mesh in meshes {
        let mut numbers = Vec::new();
        for p in &mesh.points {
            let new = all.points.len() as u32;
            let key = [p.x, p.y, p.z].map(|x| (x + 0.0).to_bits());
            let number = if welded { *known.entry(key).or_insert(new) } else { new };
            if number == new {
                all.points.push(*p);
            }
            numbers.push(number);
        }
        all.triangles.extend(mesh.triangles.iter().map(|t| t.map(|i| numbers[i as usize])));
        all.surfaces.extend(&mesh.surfaces);
    }
    all
}

#[test]
fn pieces_of_one_mesh() {
    judged::compare("mesh-parts-pieces", |case| {
        let mut shapes = Shapes::default();
        let mut meshes = Vec::new();
        for row in case.rows("parts") {
            let mut mesh = build::one(&mut shapes, &row)?.mesh;
            if row[0] < 0.0 {
                mesh.triangles.iter_mut().for_each(|t| t.swap(1, 2));
            }
            meshes.push(mesh);
        }
        let mesh = beside(&meshes, case.number("welded") != 0.0);
        let found = pieces(&mesh)?;
        assert_eq!(found.len(), meshes.len(), "{}", case.name);
        let mut chosen = Vec::new();
        for number in case.list("chosen") {
            let piece = found.get(number as usize);
            chosen.push(piece.ok_or_else(|| Error::argument("there is no such piece"))?.clone());
        }
        let chosen = combined(&chosen);
        let mesh = if case.number("away") != 0.0 { without(&mesh, &chosen)? } else { only(&mesh, &chosen)? };
        ours::body(&shapes, &Body { mesh, solid: true })
    });
}

fn solid(shapes: &mut Shapes, case: &Case) -> Result<Body> {
    let (h, r) = (case.number("h"), case.number("r"));
    let plate = |shapes: &mut Shapes| {
        let size = Vec3::new(case.number("a"), case.number("b"), h);
        cuboid(shapes, &Frame { origin: size / 2.0, ..Frame::WORLD }, size)
    };
    let end = |z: f64, radius: f64| End { centre: Vec3::Z * z, radius };
    match case.word("kind") {
        "prism" => {
            let n = case.number("n") as u32;
            let corner = |i: u32| {
                let (sin, cos) = (TAU * f64::from(i % n) / f64::from(n)).sin_cos();
                Vec3::new(r * cos, r * sin, 0.0)
            };
            let side = |i: u32| {
                let (a, b) = (corner(i), corner(i + 1));
                let curve = Curve::Line { origin: a, direction: (b - a).unit().expect("two corners") };
                (i, Segment { curve, start: 0.0, end: (b - a).length() })
            };
            let borders = [(0..n).map(side).collect()];
            let place = Frame::WORLD;
            extrude(shapes, &Extrude { place, borders: &borders, start: 0.0, end: h, taper: [0.0; 2], solid: true })
        }
        "rod" => cone(shapes, end(0.0, r), end(h, r)),
        "cone" => cone(shapes, end(0.0, r), end(h, case.number("r2"))),
        kind => {
            let block = plate(shapes)?;
            let parts = topology(shapes, &block)?;
            let is_chosen = |edge: &body::Edge| {
                let (a, b) = (edge.curve.start_point(), edge.curve.end_point());
                if kind == "plate" { (a.z - b.z).abs() > 1.0 } else { a.z > h - 1e-9 && b.z > h - 1e-9 }
            };
            let edges = (0..).zip(&parts.edges).filter(|(_, edge)| is_chosen(edge)).map(|(i, _)| i).collect();
            fillet(shapes, &block, &parts, &[Rounding { edges, radius: Radius::Constant(r), smooth: false }], true)
        }
    }
}

#[test]
fn groups_from_one_point() {
    judged::compare("mesh-parts-groups", |case| {
        let mut shapes = Shapes::default();
        let whole = solid(&mut shapes, case)?;
        let [x, y, z] = case.three("seed");
        let seed = Tree::new(&whole.mesh)?.nearest(Vec3::new(x, y, z)).triangle;
        let angle = case.number("angle").to_radians();
        let group = grow(&whole.mesh, seed, angle)?;
        assert!(by_angle(&whole.mesh, angle)?.contains(&group), "{}", case.name);
        ours::body(&shapes, &Body { mesh: only(&whole.mesh, &group)?, solid: false })
    });
}
