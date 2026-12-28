// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Boundary fill: the closed rooms between planes, surface bodies and solids, against OpenCascade, OpenSCAD and
//! formulas.

#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;
mod sheet_booleans;

use body::{Body, Mesh, Shapes, measure, topology};
use feature::{End, Wall, cone, spaces, sphere};
use geom::{Curve, Frame, Segment, Surface};
use judged::{Case, Ours};
use num::{Error, Result, Vec3};
use sheet_booleans::{block, pin, vec, wall};
use std::f64::consts::TAU;

/// The rows of a parameter; a case without any such wall has none.
fn rows(case: &Case, name: &str) -> Vec<Vec<f64>> {
    case.rows(name).into_iter().filter(|row| !row.is_empty()).collect()
}

/// A flat surface with four corners, given as twelve numbers.
fn quad(shapes: &mut Shapes, row: &[f64]) -> Body {
    let points: Vec<Vec3> = row.chunks(3).map(vec).collect();
    let normal = (points[1] - points[0]).cross(points[3] - points[0]);
    let frame = Frame::around(points[0], normal).expect("a plane");
    let surface = shapes.number(Surface::Plane { frame });
    let mesh = Mesh { points, triangles: vec![[0, 1, 2], [0, 2, 3]], surfaces: vec![surface; 2] };
    Body { mesh, solid: false }
}

/// The round side of a cylinder alone: a point, a direction, the radius and the length.
fn tube(shapes: &mut Shapes, row: &[f64]) -> Result<Body> {
    let place = Frame::around(vec(&row[0..3]), vec(&row[3..6])).expect("a direction");
    let circle = Segment { curve: Curve::Circle { frame: Frame::WORLD, radius: row[6] }, start: 0.0, end: TAU };
    wall(shapes, place, vec![(0, circle)], 0.0, row[7])
}

fn make(case: &Case) -> Result<Ours> {
    let mut shapes = Shapes::default();
    let planes: Vec<Frame> = rows(case, "planes")
        .iter()
        .map(|row| Frame::around(vec(&row[0..3]), vec(&row[3..6])).expect("a plane"))
        .collect();
    let mut bodies: Vec<Body> = rows(case, "quads").iter().map(|row| quad(&mut shapes, row)).collect();
    for row in rows(case, "blocks") {
        bodies.push(block(&mut shapes, &row[3..6], &row[0..3])?);
    }
    for row in rows(case, "balls") {
        bodies.push(sphere(&mut shapes, vec(&row[0..3]), row[3])?);
    }
    for row in rows(case, "tubes") {
        bodies.push(tube(&mut shapes, &row)?);
    }
    for row in rows(case, "cylinders") {
        bodies.push(pin(&mut shapes, row[6], row[7], &row[0..3], vec(&row[3..6]))?);
    }
    for row in rows(case, "cones") {
        let bottom = End { centre: vec(&row[0..3]), radius: row[3] };
        let top = End { centre: vec(&row[0..3]) + Vec3::Z * row[5], radius: row[4] };
        bodies.push(cone(&mut shapes, bottom, top)?);
    }
    let walls: Vec<Wall> = planes.iter().map(Wall::Plane).chain(bodies.iter().map(Wall::Body)).collect();
    let made = spaces(&mut shapes, &walls)?;
    if case.word("mode") == "each" {
        return each(&shapes, &made);
    }
    let points = rows(case, "pick");
    let chosen: Vec<u32> = if points.is_empty() {
        (0..made.count() as u32).collect()
    } else {
        let mut chosen = Vec::new();
        for point in &points {
            let found = made.around(&shapes, vec(point))?;
            chosen.push(found.ok_or_else(|| Error::refused("there is no room around a chosen point"))?);
        }
        chosen
    };
    let body = made.filled(&shapes, &chosen)?;
    ours::body(&shapes, &body)
}

/// How many rooms there are, and the size of each.
fn each(shapes: &Shapes, made: &feature::Spaces) -> Result<Ours> {
    let (mut volumes, mut areas) = (Vec::new(), Vec::new());
    for space in made.all(shapes)? {
        topology(shapes, &space.body)?;
        let size = measure(shapes, &space.body)?;
        volumes.push(size.volume);
        areas.push(size.area);
    }
    volumes.sort_by(f64::total_cmp);
    areas.sort_by(f64::total_cmp);
    assert_eq!(made.count(), volumes.len());
    let mut values = vec![
        ("rooms".to_string(), made.count() as f64),
        ("volume_sum".to_string(), volumes.iter().sum()),
        ("area_sum".to_string(), areas.iter().sum()),
    ];
    values.extend(volumes.iter().enumerate().map(|(i, v)| (format!("volume{}", i + 1), *v)));
    values.extend(areas.iter().enumerate().map(|(i, a)| (format!("area{}", i + 1), *a)));
    let values: Vec<(&str, f64)> = values.iter().map(|(name, x)| (name.as_str(), *x)).collect();
    Ok(Ours::numbers(&values))
}

#[test]
fn fill() {
    judged::compare("sheet-booleans-fill", make);
}
