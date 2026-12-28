// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Solids from a heap of faces of several shells, with cavities, against OpenCascade, OpenSCAD and formulas.

#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;
mod sheet_booleans;

use body::faces::Piece;
use body::partition::{from_heap, together};
use body::{Body, Shapes, measure, topology};
use feature::{Axis, End, cone, sphere, torus};
use geom::{Frame, Segment, Surface};
use judged::{Case, Ours};
use num::{Result, Vec3};
use sheet_booleans::{block, pin, vec};

/// The rows of a parameter; a case without any such shell has none.
fn rows(case: &Case, name: &str) -> Vec<Vec<f64>> {
    case.rows(name).into_iter().filter(|row| !row.is_empty()).collect()
}

/// The exact faces of a body, each with its borders and its centre. After the function of `divide/heaps.rs`.
fn pieces(shapes: &Shapes, body: &Body) -> Result<Vec<(Vec3, Piece)>> {
    let parts = topology(shapes, body)?;
    let edge = |&(edge, against): &(u32, bool)| {
        let curve = &parts.edges[edge as usize].curve;
        if against { curve.reversed() } else { curve.clone() }
    };
    Ok(parts
        .faces
        .iter()
        .map(|face| {
            let mut borders: Vec<Vec<Segment>> =
                face.loops.iter().map(|l| l.edges.iter().map(edge).collect()).collect();
            // Against the normal of the surface, not of the body
            if face.reversed {
                borders = borders.iter().map(|b| b.iter().rev().map(Segment::reversed).collect()).collect();
            }
            (face.centre, Piece { surface: shapes.surfaces[face.surface as usize].clone(), borders })
        })
        .collect())
}

/// The same flat piece with its normal the other way.
fn turned(piece: &Piece) -> Piece {
    let Surface::Plane { frame } = &piece.surface else { panic!("only a flat piece is turned here") };
    let frame = Frame { origin: frame.origin, x: frame.x, y: -frame.y, z: -frame.z };
    let borders = piece.borders.iter().map(|b| b.iter().rev().map(Segment::reversed).collect()).collect();
    Piece { surface: Surface::Plane { frame }, borders }
}

/// All faces of the shells of a case: mixed, some turned, missing or there twice.
fn heap(case: &Case, shapes: &mut Shapes) -> Result<Vec<Piece>> {
    let mut bodies = Vec::new();
    for row in rows(case, "blocks") {
        bodies.push(block(shapes, &row[3..6], &row[0..3])?);
    }
    for row in rows(case, "balls") {
        bodies.push(sphere(shapes, vec(&row[0..3]), row[3])?);
    }
    for row in rows(case, "tori") {
        let axis = Axis { origin: vec(&row[0..3]), direction: Vec3::Z };
        bodies.push(torus(shapes, &axis, row[3], row[4])?);
    }
    for row in rows(case, "cylinders") {
        bodies.push(pin(shapes, row[3], row[4], &row[0..3], Vec3::Z)?);
    }
    for row in rows(case, "cones") {
        let bottom = End { centre: vec(&row[0..3]), radius: row[3] };
        let top = End { centre: vec(&row[0..3]) + Vec3::Z * row[5], radius: row[4] };
        bodies.push(cone(shapes, bottom, top)?);
    }
    let mut faces = Vec::new();
    for body in &bodies {
        faces.extend(pieces(shapes, body)?);
    }
    let named = |name: &str, centre: Vec3| rows(case, name).iter().any(|p| (vec(p) - centre).length() < 1e-6);
    let count = faces.len();
    faces.retain(|face| !named("drop", face.0));
    assert!(rows(case, "drop").len() == count - faces.len(), "{}: a face to drop is not found", case.name);
    let again: Vec<_> = faces.iter().filter(|face| named("double", face.0)).cloned().collect();
    assert!(rows(case, "double").len() == again.len(), "{}: a face to double is not found", case.name);
    faces.extend(again);
    let mut turns = 0;
    for face in &mut faces {
        if named("turn", face.0) {
            face.1 = turned(&face.1);
            turns += 1;
        }
    }
    assert!(rows(case, "turn").len() == turns, "{}: a face to turn is not found", case.name);
    // In no order: every second one from the end, then the others
    let back = faces.iter().rev().step_by(2);
    let others = faces.iter().rev().skip(1).step_by(2);
    Ok(back.chain(others).map(|face| face.1.clone()).collect())
}

fn make(case: &Case) -> Result<Ours> {
    let mut shapes = Shapes::default();
    let faces = heap(case, &mut shapes)?;
    let mut fresh = Shapes::default();
    let solids = from_heap(&mut fresh, &faces, 1e-5)?;
    if case.word("mode") == "order" {
        let mut values = vec![("solids".to_string(), solids.len() as f64)];
        for (i, solid) in solids.iter().enumerate() {
            topology(&fresh, solid)?;
            values.push((format!("volume{}", i + 1), measure(&fresh, solid)?.volume));
        }
        let values: Vec<(&str, f64)> = values.iter().map(|(name, x)| (name.as_str(), *x)).collect();
        return Ok(Ours::numbers(&values));
    }
    let whole = together(&solids);
    let mut own = ours::body(&fresh, &whole)?;
    if rows(case, "cones").iter().any(|row| row[4] == 0.0) {
        // Around the tip of a cone the facets run to the exact moments slowly: with 0 to 4 divisions of the triangles of
        // `cone_with_ball` the first one goes from 63398.4 over 63400.55 and 63401.19 to 63401.31; OpenCascade has
        // 63401.35. So two more divisions than usual
        let finer = Body { mesh: ours::divided(&fresh, &ours::divided(&fresh, &whole.mesh)), solid: true };
        let better = ours::moments(&fresh, &finer, &topology(&fresh, &whole)?)?;
        own.values.iter_mut().filter(|value| value.0 == "inertia").for_each(|value| value.1 = better.clone());
    }
    Ok(own)
}

#[test]
fn heap_of_faces() {
    judged::compare("sheet-booleans-heap", make);
}
