// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Bodies split by surfaces, alone or several together, against OpenCascade, OpenSCAD and formulas.

#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;
mod sheet_booleans;

use body::partition::{common_sheet, cut_sheet, split_solid, together};
use body::{Body, Mesh, Shapes};
use feature::{Axis, End, Knife, cone, sphere, split, torus};
use geom::{Curve, Frame, Segment, Spline, Surface};
use judged::{Case, Ours};
use num::{Error, Result, Vec3};
use sheet_booleans::{arc, block, line, pin, sheet, vec, wall};
use std::sync::Arc;

/// The rows of one tool each, by their first number.
fn chains(rows: &[Vec<f64>]) -> Vec<Vec<Vec<f64>>> {
    let mut ids: Vec<i64> = rows.iter().map(|row| row[0] as i64).collect();
    ids.sort_unstable();
    ids.dedup();
    ids.iter().map(|id| rows.iter().filter(|row| row[0] as i64 == *id).map(|row| row[1..].to_vec()).collect()).collect()
}

/// The faces of a body that are not flat, as a surface body.
fn round(shapes: &Shapes, body: &Body) -> Body {
    let flat = |i: &usize| matches!(shapes.surfaces[body.mesh.surfaces[*i] as usize], Surface::Plane { .. });
    let own: Vec<usize> = (0..body.mesh.triangles.len()).filter(|i| !flat(i)).collect();
    let mesh = Mesh {
        points: body.mesh.points.clone(),
        triangles: own.iter().map(|&i| body.mesh.triangles[i]).collect(),
        surfaces: own.iter().map(|&i| body.mesh.surfaces[i]).collect(),
    };
    Body { mesh, solid: false }
}

/// The piece of a surface body in a window block.
fn window(shapes: &mut Shapes, side: &Body, n: &[f64]) -> Result<Body> {
    let frame = block(shapes, &n[3..6], &n[0..3])?;
    let mut pieces = common_sheet(shapes, side, &frame)?;
    Ok(together(&std::mem::take(&mut pieces)))
}

/// One tool from its rows; the kinds are told in the file of the cases.
fn tool(shapes: &mut Shapes, rows: &[Vec<f64>]) -> Result<Body> {
    let (kind, n) = (rows[0][0] as u32, &rows[0][1..]);
    match kind {
        0 | 1 => {
            let mut border = Vec::new();
            for (i, row) in rows.iter().enumerate() {
                let n = &row[1..];
                let segment = match row[0] as u32 {
                    0 => line(Vec3::new(n[0], n[1], 0.0), Vec3::new(n[2], n[3], 0.0)),
                    _ => arc(n[0], n[1], n[2], n[3], n[4]).remove(0).1,
                };
                border.push((i as u32, segment));
            }
            let height = &rows[0][rows[0].len() - 2..];
            wall(shapes, Frame::WORLD, border, height[0], height[1])
        }
        2 => {
            let (corner, u, v) = (vec(&n[0..3]), vec(&n[3..6]), vec(&n[6..9]));
            let x = u.unit().expect("a side");
            let y = v.unit().expect("a side");
            let place = Frame { origin: corner, x, y, z: x.cross(y) };
            Ok(sheet(shapes, place, [0.0, 0.0], [u.length(), v.length()]))
        }
        3 => block(shapes, &n[3..6], &n[0..3]),
        4 => pin(shapes, n[3], n[4], &n[0..3], Vec3::Z),
        5 => sphere(shapes, vec(&n[0..3]), n[3]),
        6 => {
            let end = |z: f64, radius: f64| End { centre: Vec3::new(0.0, 0.0, z), radius };
            let whole = cone(shapes, end(0.0, n[0]), end(n[2], n[1]))?;
            let side = round(shapes, &whole);
            window(shapes, &side, &n[3..9])
        }
        7 => {
            let whole = sphere(shapes, vec(&n[0..3]), n[3])?;
            let side = round(shapes, &whole);
            window(shapes, &side, &n[4..10])
        }
        8 => {
            let whole = torus(shapes, &Axis { origin: vec(&n[0..3]), direction: Vec3::Z }, n[3], n[4])?;
            let side = round(shapes, &whole);
            window(shapes, &side, &n[5..11])
        }
        9 => {
            let (z, half, hole) = (n[0], n[1], n[2]);
            let place = Frame { origin: Vec3::new(0.0, 0.0, z), ..Frame::WORLD };
            let flat = sheet(shapes, place, [-half, -half], [half, half]);
            let punch = block(shapes, &[2.0 * hole, 2.0 * hole, 2.0], &[-hole, -hole, z - 1.0])?;
            let mut left = cut_sheet(shapes, &flat, &[&punch])?;
            Ok(together(&std::mem::take(&mut left)))
        }
        10 => {
            let points = (0..4).map(|i| Vec3::new(n[2 * i], n[2 * i + 1], 0.0)).collect();
            let knots = vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0];
            let spline = Spline { degree: 3, knots, points, weights: Vec::new() };
            let curve = Segment { curve: Curve::Spline(Arc::new(spline)), start: 0.0, end: 1.0 };
            wall(shapes, Frame::WORLD, vec![(0, curve)], n[8], n[9])
        }
        _ => Err(Error::broken("no tool of this kind")),
    }
}

fn tools(shapes: &mut Shapes, case: &Case, name: &str) -> Result<Vec<Body>> {
    chains(&case.rows(name)).iter().map(|rows| tool(shapes, rows)).collect()
}

/// The parts of the case, by the function that it is about.
fn parts(shapes: &mut Shapes, case: &Case) -> Result<Vec<Body>> {
    let surface = case.name.starts_with("sheet_");
    let body = if case.name.ends_with("_empty_body") {
        Body { mesh: Mesh::default(), solid: !surface }
    } else if surface {
        let mut own = tools(shapes, case, "sheet")?;
        own.remove(0)
    } else {
        block(shapes, &case.list("size"), &case.list("at"))?
    };
    if case.name.starts_with("together_") {
        let knives = tools(shapes, case, "tools")?;
        return split_solid(shapes, &body, &knives.iter().collect::<Vec<_>>());
    }
    let rows = case.rows("tools");
    let extend = case.name != "together_empty_body" && case.name != "sheet_empty_body" && case.number("extend") > 0.0;
    if rows[0][1] as u32 == 11 {
        let n = &rows[0][2..];
        let plane = Frame::around(vec(&n[0..3]), vec(&n[3..6])).ok_or(Error::broken("no frame"))?;
        return split(shapes, &body, Knife::Plane(&plane));
    }
    let knife = tools(shapes, case, "tools")?.remove(0);
    split(shapes, &body, Knife::Body { body: &knife, extend })
}

struct Measured {
    size: f64,
    centre: [f64; 3],
    values: Vec<(String, f64)>,
    body: Body,
}

/// Sizes, centres and counts of every part, in the order of the judges: the largest first, then by the centre.
fn measured(shapes: &Shapes, found: Vec<Body>) -> Result<Vec<Measured>> {
    let mut all = Vec::with_capacity(found.len());
    for part in found {
        let own = ours::body(shapes, &part)?;
        let value = |name: &str| own.values.iter().find(|v| v.0 == name).map(|v| v.1.clone());
        let count = |name: &str| own.counts.iter().find(|c| c.0 == name).map(|c| c.1 as f64);
        let centre = value("centre").ok_or(Error::broken("no centre"))?;
        let area = value("area").ok_or(Error::broken("no area"))?[0];
        let mut values = vec![("area".to_string(), area)];
        for (name, word) in [("faces", "f"), ("edges", "e")] {
            values.push((word.to_string(), count(name).ok_or(Error::broken("no count"))?));
        }
        let mut size = area;
        if part.solid {
            size = value("volume").ok_or(Error::broken("no volume"))?[0];
            values.push(("volume".to_string(), size));
            values.push(("c".to_string(), count("cavities").unwrap_or(0.0)));
        }
        all.push(Measured { size, centre: [centre[0], centre[1], centre[2]], values, body: part });
    }
    let key = |m: &Measured| {
        let round = |x: f64| (x * 1000.0).round();
        [-round(m.size), round(m.centre[0]), round(m.centre[1]), round(m.centre[2])]
    };
    all.sort_by(|a, b| key(a).partial_cmp(&key(b)).unwrap_or(std::cmp::Ordering::Equal));
    Ok(all)
}

#[test]
fn split_body() {
    judged::compare("sheet-booleans-split-body", |case| -> Result<Ours> {
        let mut shapes = Shapes::default();
        let found = parts(&mut shapes, case)?;
        let each = measured(&shapes, found)?;
        if case.name.contains("_shape_of_") {
            let chosen = case.number("part") as usize - 1;
            let part = each.get(chosen).ok_or(Error::broken("fewer parts"))?;
            return ours::body(&shapes, &part.body);
        }
        let mut own = Ours { values: vec![("parts".to_string(), vec![each.len() as f64])], ..Ours::default() };
        for (i, part) in each.iter().enumerate() {
            let number = i + 1;
            for (axis, x) in ["x", "y", "z"].iter().zip(part.centre) {
                own.values.push((format!("{axis}{number}"), vec![x]));
            }
            own.values.extend(part.values.iter().map(|(name, x)| (format!("{name}{number}"), vec![*x])));
        }
        Ok(own)
    });
}
