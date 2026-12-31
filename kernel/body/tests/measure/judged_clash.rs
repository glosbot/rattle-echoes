// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Clashes, the largest and the smallest distance and angles against OpenCascade, OpenSCAD and formulas.

use crate::judged::Ours;
use body::measure::{ClashKind, ClashOptions, Quantity, Thing, Tree, apart, clashes, farthest, values_between};
use body::{Body, Mesh, Shapes, Topology, cut, topology};
use feature::{Axis, End, cone, cuboid, sphere, torus};
use geom::Frame;
use num::{Matrix, Result, Vec3};

/// The directions of the axes by the number in a case.
const AXES: [Vec3; 3] = [Vec3::Z, Vec3::X, Vec3::Y];

/// The body of a row of a case: kind, three sizes, place, turn, mirror (see `ops/measure_clash.py`).
fn shape(shapes: &mut Shapes, p: &[f64]) -> Result<Body> {
    let (kind, a, b, c) = (p[0] as u32, p[1], p[2], p[3]);
    let rod = |shapes: &mut Shapes, axis: Vec3, low: f64, high: f64, r: f64, top: f64| {
        cone(shapes, End { centre: axis * low, radius: r }, End { centre: axis * high, radius: top })
    };
    match kind {
        0 => {
            let size = Vec3::new(a, b, c);
            cuboid(shapes, &Frame { origin: size / 2.0, ..Frame::WORLD }, size)
        }
        1 => rod(shapes, AXES[c as usize], 0.0, b, a, a),
        2 => sphere(shapes, Vec3::ZERO, a),
        3 => torus(shapes, &Axis { origin: Vec3::ZERO, direction: AXES[c as usize] }, a, b),
        4 => {
            let outer = rod(shapes, Vec3::Z, 0.0, c, a, a)?;
            let inner = rod(shapes, Vec3::Z, -1.0, c + 1.0, b, b)?;
            cut(shapes, &outer, &[&inner])
        }
        _ => rod(shapes, Vec3::Z, 0.0, c, a, b),
    }
}

/// Where a row puts its body: mirrored at x = 0, turned about z and moved.
fn place(p: &[f64]) -> Matrix {
    let (turn, mirror) = (p[7].to_radians(), p[8] != 0.0);
    let (sin, cos) = turn.sin_cos();
    let turned = Matrix {
        x: Vec3::new(cos, sin, 0.0),
        y: Vec3::new(-sin, cos, 0.0),
        z: Vec3::Z,
        origin: Vec3::new(p[4], p[5], p[6]),
    };
    let first = if mirror { Matrix { x: -Vec3::X, ..Matrix::IDENTITY } } else { Matrix::IDENTITY };
    first.then(&turned)
}

/// All parts of a case on one table.
fn parts(rows: &[Vec<f64>]) -> Result<(Shapes, Vec<(Body, Matrix)>)> {
    let mut shapes = Shapes::default();
    let parts = rows.iter().map(|row| Ok((shape(&mut shapes, row)?, place(row)))).collect::<Result<Vec<_>>>()?;
    Ok((shapes, parts))
}

/// The solids that the overlapping parts share, as one body.
fn shared(shapes: &Shapes, parts: &[(Body, Matrix)]) -> Result<Ours> {
    let list: Vec<(&Body, Matrix)> = parts.iter().map(|(body, place)| (body, *place)).collect();
    let found = clashes(shapes, &list, ClashOptions::default())?;
    let mut table = Shapes::default();
    let mut mesh = Mesh::default();
    for clash in &found {
        let ClashKind::Overlap { shapes, body, .. } = &clash.kind else { continue };
        let (surfaces, points) = (table.surfaces.len() as u32, mesh.points.len() as u32);
        table.surfaces.extend(shapes.surfaces.iter().cloned());
        table.borders.extend(shapes.borders.iter().map(|border| {
            let mut border = border.clone();
            border.surfaces = border.surfaces.map(|s| s + surfaces);
            border
        }));
        mesh.points.extend(&body.mesh.points);
        mesh.triangles.extend(body.mesh.triangles.iter().map(|t| t.map(|p| p + points)));
        mesh.surfaces.extend(body.mesh.surfaces.iter().map(|s| s + surfaces));
    }
    crate::ours::body(&table, &Body { mesh, solid: true })
}

fn counted(shapes: &Shapes, parts: &[(Body, Matrix)], clearance: f64) -> Result<Ours> {
    let list: Vec<(&Body, Matrix)> = parts.iter().map(|(body, place)| (body, *place)).collect();
    let found = clashes(shapes, &list, ClashOptions { clearance, touching: true })?;
    let (mut overlaps, mut touches, mut near, mut area, mut distance) = (0.0, 0.0, 0.0, 0.0, f64::INFINITY);
    for clash in &found {
        match &clash.kind {
            ClashKind::Overlap { .. } => overlaps += 1.0,
            ClashKind::Touch { area: touched, .. } => {
                touches += 1.0;
                area += touched;
            }
            ClashKind::Near { gap } => {
                near += 1.0;
                distance = f64::min(distance, gap.distance);
            }
        }
    }
    let distance = if distance.is_finite() { distance } else { 0.0 };
    Ok(Ours::numbers(&[
        ("overlaps", overlaps),
        ("touches", touches),
        ("near", near),
        ("distance", distance),
        ("area", area),
    ]))
}

#[test]
fn measure_clash() {
    crate::judged::compare("measure_clash", |case| {
        if case.name == "empty_part" {
            let mut shapes = Shapes::default();
            let cube = shape(&mut shapes, &case.rows("parts")[0])?;
            let empty = Body { mesh: Mesh::default(), solid: true };
            let parts = [(&cube, Matrix::IDENTITY), (&empty, Matrix::IDENTITY)];
            clashes(&shapes, &parts, ClashOptions::default())?;
            return Ok::<_, num::Error>(Ours::default());
        }
        let (shapes, parts) = parts(&case.rows("parts"))?;
        if case.kind == "numbers" {
            counted(&shapes, &parts, case.number("clearance"))
        } else {
            shared(&shapes, &parts)
        }
    });
}

/// A part with what is worked out of it, to measure from.
struct Whole {
    shapes: Shapes,
    body: Body,
    topology: Topology,
    tree: Tree,
}

impl Whole {
    fn new(row: &[f64]) -> Result<Whole> {
        let mut shapes = Shapes::default();
        let made = shape(&mut shapes, row)?;
        let matrix = place(row);
        // Baked into place, so that both things are measured in one set of coordinates.
        let body = feature::moved(&mut shapes, &made, &matrix)?;
        let (topology, tree) = (topology(&shapes, &body)?, Tree::new(&body.mesh)?);
        Ok(Whole { shapes, body, topology, tree })
    }

    fn face(&self, number: usize) -> Thing<'_> {
        Thing::Face { shapes: &self.shapes, mesh: &self.body.mesh, topology: &self.topology, face: number }
    }

    fn edge(&self, number: usize) -> Thing<'_> {
        Thing::Edge(self.topology.edges[number].curve.clone())
    }

    /// The number of the face or edge nearest to a place.
    fn nearest<'a>(&'a self, p: Vec3, count: usize, thing: impl Fn(usize) -> Result<Thing<'a>>) -> Result<usize> {
        let mut best = (f64::INFINITY, 0);
        for number in 0..count {
            let gap = apart(&Thing::Point(p), &thing(number)?, &Matrix::IDENTITY)?;
            if gap.distance < best.0 {
                best = (gap.distance, number);
            }
        }
        Ok(best.1)
    }

    /// The whole body (0), the face (1) or edge (2) nearest to a place, a point (3) or an axis (4) with origin and way.
    fn thing(&self, how: &[f64]) -> Result<Thing<'_>> {
        let Whole { shapes, body, topology, tree } = self;
        let p = Vec3::new(how[1], how[2], how[3]);
        Ok(match how[0] as u32 {
            0 => Thing::Body { shapes, mesh: &body.mesh, topology, tree },
            1 => self.face(self.nearest(p, topology.faces.len(), |n| Ok(self.face(n)))?),
            2 => self.edge(self.nearest(p, topology.edges.len(), |n| Ok(self.edge(n)))?),
            3 => Thing::Point(p),
            _ => Thing::Axis { origin: p, direction: Vec3::new(how[4], how[5], how[6]).unit().unwrap_or(Vec3::Z) },
        })
    }
}

#[test]
fn measure_far() {
    crate::judged::compare("measure_far", |case| {
        if case.name == "empty_part" {
            let empty = Body { mesh: Mesh::default(), solid: true };
            let (shapes, topology) = (Shapes::default(), Topology::default());
            let tree = Tree::new(&empty.mesh)?;
            let nothing = Thing::Body { shapes: &shapes, mesh: &empty.mesh, topology: &topology, tree: &tree };
            farthest(&nothing, &nothing, &Matrix::IDENTITY)?;
            return Ok::<_, num::Error>(Ours::default());
        }
        let [one, two] = [Whole::new(&case.list("one_part"))?, Whole::new(&case.list("two_part"))?];
        let gap = farthest(&one.thing(&case.list("one"))?, &two.thing(&case.list("two"))?, &Matrix::IDENTITY)?;
        Ok(Ours::numbers(&[("distance", gap.distance)]))
    });
}

/// The cases of `measure_apart` that ask for an angle.
const ANGLES: [&str; 6] = [
    "faces_at_right_angle",
    "parallel_faces_angle",
    "turned_block_side",
    "edges_of_a_block",
    "plane_and_edge",
    "plane_and_axis",
];

#[test]
fn measure_apart() {
    crate::judged::compare("measure_apart", |case| {
        if case.name == "empty_part" {
            let empty = Body { mesh: Mesh::default(), solid: true };
            let tree = Tree::new(&empty.mesh)?;
            let (shapes, topology) = (Shapes::default(), Topology::default());
            let nothing = Thing::Body { shapes: &shapes, mesh: &empty.mesh, topology: &topology, tree: &tree };
            apart(&nothing, &nothing, &Matrix::IDENTITY)?;
            return Ok::<_, num::Error>(Ours::default());
        }
        let [one, two] = [Whole::new(&case.list("one_part"))?, Whole::new(&case.list("two_part"))?];
        let [first, second] = [one.thing(&case.list("one"))?, two.thing(&case.list("two"))?];
        let here = Matrix::IDENTITY;
        if ANGLES.contains(&case.name.as_str()) {
            let values = values_between([(&first, &here), (&second, &here)])?;
            let angle = values.iter().find(|value| value.quantity == Quantity::Angle);
            let angle = angle.ok_or_else(|| num::Error::broken("no angle between these two"))?;
            return Ok(Ours::numbers(&[("angle", angle.amount.to_degrees())]));
        }
        Ok(Ours::numbers(&[("distance", apart(&first, &second, &here)?.distance)]))
    });
}
