// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Shrinkage, angles, undercuts and the two halves of a mould against OpenCascade, OpenSCAD and formulas.

#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;

use body::measure::Tree;
use body::{Body, Mesh, Shapes, Topology, cut, join, measure, topology};
use feature::{
    Axis, End, Extrude, allow_shrinkage, cone, cuboid, extrude, moved, parting, slopes, sphere, split_mould, torus,
    undercuts,
};
use geom::{Curve, Frame, Segment, Surface};
use judged::{Case, Ours, compare};
use num::{Error, Matrix, Result, Vec3};

fn vector(p: &[f64]) -> Vec3 {
    Vec3::new(p[0], p[1], p[2])
}

/// Whether the file with the cases gives this case such a parameter.
fn has(case: &Case, name: &str) -> bool {
    let path = format!("{}/../cases/judged/{}.txt", env!("CARGO_MANIFEST_DIR"), case.operation);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{path}: {error}"));
    let own = text.lines().skip_while(|line| line.strip_prefix("case ") != Some(&case.name));
    let word = format!("param {name} ");
    own.take_while(|line| *line != "end").any(|line| line.starts_with(&word))
}

/// The rows of a list; none if the case does not have it.
fn rows(case: &Case, name: &str) -> Vec<Vec<f64>> {
    if has(case, name) { case.rows(name) } else { Vec::new() }
}

/// The body that the lists of a case describe, see `ops/draft_shrink.py`.
fn solid(shapes: &mut Shapes, case: &Case, before: &str) -> Result<Body> {
    let parts = pieces(shapes, case, before)?;
    let whole = join(shapes, &parts.iter().collect::<Vec<_>>())?;
    let less = pieces(shapes, case, &format!("no_{before}"))?;
    if less.is_empty() { Ok(whole) } else { cut(shapes, &whole, &less.iter().collect::<Vec<_>>()) }
}

fn pieces(shapes: &mut Shapes, case: &Case, before: &str) -> Result<Vec<Body>> {
    let list = |name: &str| rows(case, &format!("{before}{name}"));
    let mut parts = Vec::new();
    for b in list("boxes") {
        let (at, size) = (vector(&b), vector(&b[3..]));
        parts.push(cuboid(shapes, &Frame { origin: at + size / 2.0, ..Frame::WORLD }, size)?);
    }
    for c in list("cones") {
        let (at, along) = (vector(&c), vector(&c[3..]).unit().expect("an axis"));
        parts.push(cone(shapes, End { centre: at, radius: c[6] }, End { centre: at + along * c[8], radius: c[7] })?);
    }
    for b in list("balls") {
        parts.push(sphere(shapes, vector(&b), b[3])?);
    }
    for r in list("rings") {
        let axis = Axis { origin: vector(&r), direction: vector(&r[3..]).unit().expect("an axis") };
        parts.push(torus(shapes, &axis, r[6], r[7])?);
    }
    let outline = list("outline");
    if !outline.is_empty() {
        let corners: Vec<Vec3> = outline.iter().map(|p| Vec3::new(p[0], p[1], 0.0)).collect();
        let sides = (0..corners.len()).map(|i| {
            let way = corners[(i + 1) % corners.len()] - corners[i];
            let curve = Curve::Line { origin: corners[i], direction: way.unit().expect("two corners") };
            (i as u32, Segment { curve, start: 0.0, end: way.length() })
        });
        let borders = [sides.collect()];
        let (place, end) = (Frame::WORLD, case.number(&format!("{before}height")));
        parts.push(extrude(
            shapes,
            &Extrude { place, borders: &borders, start: 0.0, end, taper: [0.0; 2], solid: true },
        )?);
    }
    Ok(parts)
}

/// The part of a case with the shrinkage that it asks for.
fn part(shapes: &mut Shapes, case: &Case) -> Result<(Body, Topology)> {
    let mut body = solid(shapes, case, "")?;
    let mut faces = topology(shapes, &body)?;
    if has(case, "shares") {
        let turn = if has(case, "turn") { case.number("turn").to_radians() } else { 0.0 };
        let still = if has(case, "still") { vector(&case.three("still")) } else { Vec3::ZERO };
        let x = Vec3::new(turn.cos(), turn.sin(), 0.0);
        let frame = Frame { origin: still, x, y: Vec3::Z.cross(x), z: Vec3::Z };
        body = allow_shrinkage(shapes, &body, &faces, &frame, case.three("shares"))?;
        faces = topology(shapes, &body)?;
    }
    Ok((body, faces))
}

#[test]
fn shrinkage() {
    compare("draft_shrink", |case| -> Result<Ours> {
        let mut shapes = Shapes::default();
        let (body, _) = part(&mut shapes, case)?;
        ours::body(&shapes, &body)
    });
}

#[test]
fn angles() {
    compare("draft_angle", |case| -> Result<Ours> {
        let mut shapes = Shapes::default();
        let (body, faces) = part(&mut shapes, case)?;
        let near = Tree::new(&body.mesh)?.nearest(vector(&case.three("on"))).triangle;
        let face = faces.faces.iter().position(|face| face.triangles.contains(&near)).expect("a face");
        let slope = slopes(&shapes, &body, &faces, vector(&case.three("pull")))?[face];
        Ok(Ours::numbers(&[("least", slope.least.to_degrees()), ("most", slope.most.to_degrees())]))
    });
}

#[test]
fn gaps() {
    compare("draft_undercut", |case| -> Result<Ours> {
        let mut shapes = Shapes::default();
        let (body, faces) = part(&mut shapes, case)?;
        let found = undercuts(&shapes, &body, &faces, vector(&case.three("pull")))?;
        let gap = found.first().map_or(0.0, |worst| worst.gap);
        Ok(Ours::numbers(&[("gap", gap), ("pairs", found.len() as f64)]))
    });
}

/// The surface that a case brings itself: an outline from left to right that runs on along z.
fn sheet(shapes: &mut Shapes, outline: &[Vec<f64>]) -> Body {
    let mut mesh = Mesh::default();
    for z in [-100.0, 100.0] {
        mesh.points.extend(outline.iter().map(|p| Vec3::new(p[0], p[1], z)));
    }
    let count = outline.len() as u32;
    for i in 0..count - 1 {
        let [a, b, c, d] = [i, i + 1, i + count, i + 1 + count];
        let [p, q] = [a, b].map(|i| mesh.points[i as usize]);
        // It looks to where y grows
        let frame = Frame::around(p, Vec3::Z.cross(q - p).unit().expect("two corners")).expect("a plane");
        let surface = shapes.number(Surface::Plane { frame });
        mesh.triangles.extend([[a, c, b], [b, c, d]]);
        mesh.surfaces.extend([surface; 2]);
    }
    Body { mesh, solid: false }
}

fn block(shapes: &mut Shapes, case: &Case) -> Result<Body> {
    let block = case.list("block");
    let (at, size) = (vector(&block), vector(&block[3..]));
    cuboid(shapes, &Frame { origin: at + size / 2.0, ..Frame::WORLD }, size)
}

#[test]
fn halves() {
    compare("draft_mould", |case| -> Result<Ours> {
        let mut shapes = Shapes::default();
        let (body, faces) = part(&mut shapes, case)?;
        let pull = vector(&case.three("pull"));
        let steel = block(&mut shapes, case)?;
        let found = parting(&mut shapes, &body, &faces, pull, has(case, "behind"))?;
        let own = rows(case, "own");
        let own = if own.is_empty() { None } else { Some(sheet(&mut shapes, &own)) };
        let halves = split_mould(&mut shapes, &found, &steel, own.as_ref())?;
        // Together with the part they fill the block
        let volume = |body: &Body| Ok::<f64, Error>(measure(&shapes, body)?.volume);
        let (all, sum) = (volume(&steel)?, volume(&halves.front)? + volume(&halves.back)? + volume(&found.body)?);
        assert!((all - sum).abs() < 1e-7 * all, "{}: {all} {sum}", case.name);
        let open = pull.unit().expect("a pull") * case.number("open");
        let front = moved(&mut shapes, &halves.front, &Matrix { origin: open, ..Matrix::IDENTITY })?;
        let both = join(&mut shapes, &[&front, &halves.back])?;
        ours::body(&shapes, &both)
    });
}

#[test]
fn parting_lines() {
    compare("draft_parting", |case| -> Result<Ours> {
        let mut shapes = Shapes::default();
        let (body, faces) = part(&mut shapes, case)?;
        let found = parting(&mut shapes, &body, &faces, vector(&case.three("pull")), has(case, "behind"))?;
        let edges = found.lines.iter().flat_map(|line| &line.edges);
        let line = edges.map(|(edge, _)| found.topology.edges[*edge as usize].length).sum();
        let mut areas = [0.0; 2];
        for (face, front) in found.topology.faces.iter().zip(&found.front) {
            areas[usize::from(!front)] += face.area;
        }
        // A line around a hole is an inner one
        let inner = found.lines.iter().filter(|line| line.inner).count();
        assert_eq!(inner, usize::from(["plate_with_a_hole", "ring"].contains(&case.name.as_str())), "{}", case.name);
        Ok(Ours::numbers(&[("line", line), ("front", areas[0]), ("back", areas[1])]))
    });
}
