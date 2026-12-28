// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Sheets and tools by the words that `cases/judges/ops/sheets_help` uses too.

use crate::help::*;
use crate::judged::Case;
use body::faces::Piece;
use body::measure::{Thing, apart};
use body::{Body, Mesh, Shapes, Topology, topology};
use feature::surface::{Cutter, delete_faces, unstitch};
use feature::{End, cone as cone_of, sphere};
use geom::{Curve, Frame, Segment, Surface};
use num::{Matrix, Vec3};
use sketch::Border;
use std::f64::consts::PI;

pub enum Tool {
    Plane(Frame),
    Body(Body),
    Sketch(Frame, Vec<Border>),
}

impl Tool {
    pub fn cutter(&self) -> Cutter<'_> {
        match self {
            Tool::Plane(place) => Cutter::Plane(place),
            Tool::Body(body) => Cutter::Body(body),
            Tool::Sketch(place, chains) => Cutter::Sketch { place, chains },
        }
    }
}

fn pairs(numbers: &[f64]) -> Vec<[f64; 2]> {
    numbers.chunks_exact(2).map(|p| [p[0], p[1]]).collect()
}

/// The faces of a solid that are not flat.
fn round_side(shapes: &mut Shapes, solid: &Body) -> Body {
    let parts = topology(shapes, solid).expect("faces");
    let is_flat = |face: &body::Face| matches!(shapes.surfaces[face.surface as usize], Surface::Plane { .. });
    let flat: Vec<u32> = (0..).zip(&parts.faces).filter(|(_, face)| is_flat(face)).map(|(i, _)| i).collect();
    if flat.is_empty() {
        return unstitch(shapes, solid, &parts, &[]).expect("the only face").remove(0);
    }
    delete_faces(shapes, solid, &parts, &flat).expect("the round side")
}

pub fn sheet(shapes: &mut Shapes, kind: &str, s: &[f64]) -> Body {
    match kind {
        "plate" => flat(shapes, Frame::WORLD, &rectangle([s[0], s[1]], [s[2], s[3]]), &[]),
        "far_plate" => {
            let place = Frame { origin: at(s[1], s[2], s[3]), ..Frame::WORLD };
            flat(shapes, place, &rectangle([-s[0], -s[0]], [s[0], s[0]]), &[])
        }
        "outline" => flat(shapes, Frame::WORLD, &lines(&pairs(s), true), &[]),
        "slot" => {
            let (long, r) = (s[0], s[1]);
            let mut slot = lines(&[[0.0, -r], [long, -r]], false);
            slot.extend(arc([long, 0.0], r, -PI / 2.0, PI / 2.0));
            slot.extend(lines(&[[long, r], [0.0, r]], false));
            slot.extend(arc([0.0, 0.0], r, PI / 2.0, 1.5 * PI));
            flat(shapes, Frame::WORLD, &slot, &[])
        }
        "disc" => flat(shapes, Frame::WORLD, &circle([0.0, 0.0], s[0]), &[]),
        "tube" => raised(shapes, Frame::WORLD, circle([0.0, 0.0], s[0]), s[1], false),
        "ball" => {
            let ball = sphere(shapes, Vec3::ZERO, s[0]).expect("a ball");
            round_side(shapes, &ball)
        }
        "ring" => {
            let axis = feature::Axis { origin: Vec3::ZERO, direction: Vec3::Z };
            let ring = feature::torus(shapes, &axis, s[0], s[1]).expect("a ring");
            round_side(shapes, &ring)
        }
        "cone" => {
            let end = |radius: f64, z: f64| End { centre: at(0.0, 0.0, z), radius };
            let cone = cone_of(shapes, end(s[0], 0.0), end(s[1], s[2])).expect("a cone");
            round_side(shapes, &cone)
        }
        "walls" => raised(shapes, Frame::WORLD, lines(&pairs(&s[1..]), false), s[0], false),
        other => panic!("there is no sheet {other}"),
    }
}

pub fn tool(shapes: &mut Shapes, kind: &str, t: &[f64]) -> Tool {
    let three = |i: usize| at(t[i], t[i + 1], t[i + 2]);
    match kind {
        "plane" => Tool::Plane(plane(three(0), three(3))),
        "drill" | "drill_skin" => {
            let place = plane(three(0), three(3));
            Tool::Body(raised(shapes, place, circle([0.0, 0.0], t[6]), t[7], kind == "drill"))
        }
        "block" => {
            let place = Frame { origin: three(0), ..Frame::WORLD };
            let size = three(3);
            Tool::Body(raised(shapes, place, rectangle([0.0, 0.0], [size.x, size.y]), size.z, true))
        }
        "ball" => Tool::Body(sphere(shapes, three(0), t[3]).expect("a ball")),
        "circle" => Tool::Sketch(plane(three(0), three(3)), vec![circle([0.0, 0.0], t[6])]),
        "outline" => Tool::Sketch(Frame::WORLD, vec![lines(&pairs(t), true)]),
        other => panic!("there is no tool {other}"),
    }
}

/// The bodies that are taken apart.
pub fn solid(shapes: &mut Shapes, kind: &str, s: &[f64]) -> Body {
    let round = |shapes: &mut Shapes, radius: f64, low: f64, height: f64| {
        raised(shapes, level(low), circle([0.0, 0.0], radius), height, true)
    };
    let less = |shapes: &Shapes, body: &Body, tool: &Body| body::cut(shapes, body, &[tool]).expect("a cut");
    match kind {
        "block" => raised(shapes, Frame::WORLD, rectangle([0.0, 0.0], [s[0], s[1]]), s[2], true),
        "can" => round(shapes, s[0], 0.0, s[1]),
        "cone" => {
            let end = |radius: f64, z: f64| End { centre: at(0.0, 0.0, z), radius };
            cone_of(shapes, end(s[0], 0.0), end(s[1], s[2])).expect("a cone")
        }
        "ball" => sphere(shapes, Vec3::ZERO, s[0]).expect("a ball"),
        "ring" => {
            let axis = feature::Axis { origin: Vec3::ZERO, direction: Vec3::Z };
            feature::torus(shapes, &axis, s[0], s[1]).expect("a ring")
        }
        "pipe" => {
            let (outer, inner) = (round(shapes, s[0], 0.0, s[2]), round(shapes, s[1], -1.0, s[2] + 2.0));
            less(shapes, &outer, &inner)
        }
        "prism" => raised(shapes, Frame::WORLD, lines(&pairs(&s[1..]), true), s[0], true),
        "drilled" => {
            let plate = raised(shapes, Frame::WORLD, rectangle([0.0, 0.0], [s[0], s[1]]), s[2], true);
            let hole = raised(shapes, level(-1.0), circle([s[3], s[4]], s[5]), s[2] + 2.0, true);
            less(shapes, &plate, &hole)
        }
        "crossed" => {
            let can = round(shapes, s[0], 0.0, s[1]);
            let side = plane(at(-2.0 * s[0], 0.0, s[1] / 2.0), Vec3::X);
            let hole = raised(shapes, side, circle([0.0, 0.0], s[2]), 4.0 * s[0], true);
            less(shapes, &can, &hole)
        }
        other => panic!("there is no body {other}"),
    }
}

/// The faces of a body nearest to some points.
pub fn chosen(shapes: &Shapes, body: &Body, topology: &Topology, points: &[Vec<f64>]) -> Vec<u32> {
    let near = |p: &Vec<f64>| {
        let point = Thing::Point(at(p[0], p[1], p[2]));
        let far = |face: usize| {
            let own = Thing::Face { shapes, mesh: &body.mesh, topology, face };
            apart(&point, &own, &Matrix::IDENTITY).expect("a distance").distance
        };
        let far: Vec<f64> = (0..topology.faces.len()).map(far).collect();
        (0..far.len()).min_by(|a, b| far[*a].total_cmp(&far[*b])).expect("a face") as u32
    };
    points.iter().map(near).collect()
}

/// Several bodies as one, for what is measured of all together.
pub fn together(bodies: &[Body]) -> Body {
    let mut mesh = Mesh::default();
    for body in bodies {
        let first = mesh.points.len() as u32;
        mesh.points.extend(&body.mesh.points);
        mesh.triangles.extend(body.mesh.triangles.iter().map(|t| t.map(|corner| corner + first)));
        mesh.surfaces.extend(&body.mesh.surfaces);
    }
    Body { mesh, solid: bodies.iter().all(|body| body.solid) }
}

/// The pieces of surfaces that a case of `sheets_stitch` lists. A row of one number stands for none.
pub fn pieces(case: &Case) -> Vec<Piece> {
    let rows = |name: &str| case.rows(name).into_iter().filter(|row| row.len() > 1);
    let mut result = Vec::new();
    for row in rows("flats") {
        let points: Vec<Vec3> = row.chunks_exact(3).map(|p| at(p[0], p[1], p[2])).collect();
        let sides = points.iter().zip(points.iter().cycle().skip(1)).map(|(a, b)| line(*a, *b)).collect();
        let normal = (points[1] - points[0]).cross(points[2] - points[0]);
        // A corner that goes inwards would turn it, and none of the cases begins with one
        let frame = plane(points[0], normal);
        result.push(Piece { surface: Surface::Plane { frame }, borders: vec![sides] });
    }
    for row in rows("walls") {
        let [r, z, h] = [row[0], row[1], row[2]];
        let (from, to) = (row[3].to_radians(), row[4].to_radians());
        let ring =
            |z: f64, start: f64, end: f64| Segment { curve: Curve::Circle { frame: level(z), radius: r }, start, end };
        let p = |t: f64, z: f64| at(r * t.cos(), r * t.sin(), z);
        let border = vec![
            ring(z, from, to),
            line(p(to, z), p(to, z + h)),
            ring(z + h, to, from),
            line(p(from, z + h), p(from, z)),
        ];
        result.push(Piece { surface: Surface::Cylinder { frame: level(z), radius: r }, borders: vec![border] });
    }
    for row in rows("discs") {
        result.push(flat_piece(level(row[1]), &circle([0.0, 0.0], row[0]), &[]));
    }
    for row in rows("rings") {
        result.push(flat_piece(level(row[2]), &circle([0.0, 0.0], row[0]), &[circle([0.0, 0.0], row[1])]));
    }
    for row in rows("holed") {
        let outline = rectangle([row[0], row[1]], [row[2], row[3]]);
        result.push(flat_piece(level(row[7]), &outline, &[circle([row[4], row[5]], row[6])]));
    }
    result
}

/// Six numbers are a line, nine an arc: its centre, its axis, its radius and two angles from the x axis on; twelve also
/// say, behind the axis, from where the angles count.
pub fn curve(c: &[f64]) -> Segment {
    let three = |i: usize| at(c[i], c[i + 1], c[i + 2]);
    if c.len() == 6 {
        return line(three(0), three(3));
    }
    let x = if c.len() == 12 { three(6) } else { Vec3::X };
    let frame = Frame::new(three(0), three(3), x).expect("an axis that is not x");
    let [radius, start, end] = [c.len() - 3, c.len() - 2, c.len() - 1].map(|i| c[i]);
    Segment { curve: Curve::Circle { frame, radius }, start, end }
}

/// The edges of a sheet with one face that come nearest to some points; all of them without a point.
pub fn edges(parts: &Topology, points: &[Vec<f64>]) -> Vec<u32> {
    let points: Vec<_> = points.iter().filter(|p| !p.is_empty()).collect();
    let all: Vec<u32> = (0..parts.edges.len() as u32).collect();
    if points.is_empty() {
        return all;
    }
    let near = |p: &&Vec<f64>| {
        let p = at(p[0], p[1], p[2]);
        let far = |edge: &u32| {
            let curve = &parts.edges[*edge as usize].curve;
            (curve.curve.point(curve.nearest(p)) - p).length()
        };
        all.iter().copied().min_by(|a, b| far(a).total_cmp(&far(b))).expect("an edge")
    };
    points.iter().map(near).collect()
}
