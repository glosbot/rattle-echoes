// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Corners of bevels against OpenCascade, OpenSCAD and formulas: the cases of `kernel/cases/judged/bevels_corners.txt`,
//! made by `kernel/cases/judges/ops/bevels_corners.py`.

#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;

use body::{Body, Shapes, Topology, cut, topology};
use feature::{Bevel, BevelCorner, BevelSize, Extrude, chamfer_with, extrude, pyramid};
use geom::{Curve, Frame, Segment, Surface};
use judged::{Case, compare};
use num::{Result, Vec3};
use sketch::Border;
use std::f64::consts::PI;

fn v(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

fn line(a: Vec3, b: Vec3) -> Segment {
    let direction = (b - a).unit().expect("two points");
    Segment { curve: Curve::Line { origin: a, direction }, start: 0.0, end: (b - a).length() }
}

fn border(pieces: Vec<Segment>) -> Border {
    pieces.into_iter().enumerate().map(|(i, piece)| (i as u32, piece)).collect()
}

fn polygon(corners: &[[f64; 2]]) -> Border {
    let at = |i: usize| v(corners[i % corners.len()][0], corners[i % corners.len()][1], 0.0);
    border((0..corners.len()).map(|i| line(at(i), at(i + 1))).collect())
}

fn raised(shapes: &mut Shapes, border: Border, at: Vec3, height: f64) -> Result<Body> {
    let place = Frame { origin: at, ..Frame::WORLD };
    extrude(shapes, &Extrude { place, borders: &[border], start: 0.0, end: height, taper: [0.0; 2], solid: true })
}

fn block(shapes: &mut Shapes, [x, y, z]: [f64; 3], at: Vec3) -> Result<Body> {
    raised(shapes, polygon(&[[0.0, 0.0], [x, 0.0], [x, y], [0.0, y]]), at, z)
}

/// The body of a case before its bevels.
fn plain(shapes: &mut Shapes, case: &Case) -> Result<Body> {
    match case.word("shape") {
        "block" => block(shapes, case.three("size"), Vec3::ZERO),
        "rhombus" => {
            let [length, width, height] = case.three("size");
            let (sin, cos) = case.number("turn").to_radians().sin_cos();
            let slant = [width * cos, width * sin];
            let far = [length + slant[0], slant[1]];
            raised(shapes, polygon(&[[0.0, 0.0], [length, 0.0], far, slant]), Vec3::ZERO, height)
        }
        "pyramid" => {
            let sides = case.number("sides") as u32;
            pyramid(shapes, &Frame::WORLD, sides, [case.number("radius"), 0.0], case.number("height"))
        }
        "room" => {
            let (size, room) = (case.three("size"), case.three("room"));
            let whole = block(shapes, size, Vec3::ZERO)?;
            let low = v(size[0] - room[0], size[1] - room[1], size[2] - room[2]);
            let out = block(shapes, [room[0] + 1.0, room[1] + 1.0, room[2] + 1.0], low)?;
            cut(shapes, &whole, &[&out])
        }
        other => panic!("no shape {other}"),
    }
}

/// The edge whose middle is there.
fn edge_at(parts: &Topology, place: Vec3) -> u32 {
    let middle = |curve: &Segment| curve.curve.point((curve.start + curve.end) / 2.0);
    let found = parts.edges.iter().position(|edge| (middle(&edge.curve) - place).length() < 1e-6);
    found.unwrap_or_else(|| panic!("no edge at {place:?}")) as u32
}

/// The direction out of the body of a flat face.
fn out(shapes: &Shapes, parts: &Topology, face: u32) -> Vec3 {
    let face = &parts.faces[face as usize];
    match &shapes.surfaces[face.surface as usize] {
        Surface::Plane { frame } => frame.z * if face.reversed { -1.0 } else { 1.0 },
        _ => Vec3::ZERO,
    }
}

fn corner(case: &Case) -> BevelCorner {
    match case.word("corner") {
        "tip" => BevelCorner::Tip,
        "mitre" => BevelCorner::Mitre,
        "soft" => BevelCorner::Soft,
        other => panic!("no corner {other}"),
    }
}

/// Every row is an edge: its middle, the two distances, and the face on which the first one lies.
fn rows(shapes: &Shapes, parts: &Topology, case: &Case) -> Vec<Bevel> {
    let bevel = |row: &Vec<f64>| {
        let edge = edge_at(parts, v(row[0], row[1], row[2]));
        let size = if row[3] == row[4] {
            BevelSize::Equal(row[3])
        } else {
            let first = out(shapes, parts, parts.edges[edge as usize].faces[0]);
            let flipped = (first - v(row[5], row[6], row[7])).length() > 1e-6;
            BevelSize::Two { first: row[3], second: row[4], flipped }
        };
        Bevel { edges: vec![edge], size }
    };
    case.rows("edges").iter().map(bevel).collect()
}

/// Half a cylinder above y = 0, with a bevel on the edges whose middles the rows name.
fn half(shapes: &mut Shapes, case: &Case) -> Result<(Body, Topology, Vec<Bevel>)> {
    let (radius, height) = (case.number("radius"), case.number("height"));
    let arc = Segment { curve: Curve::Circle { frame: Frame::WORLD, radius }, start: 0.0, end: PI };
    let side = line(v(-radius, 0.0, 0.0), v(radius, 0.0, 0.0));
    let body = raised(shapes, border(vec![arc, side]), Vec3::ZERO, height)?;
    let parts = topology(shapes, &body)?;
    let edges = case.rows("edges").iter().map(|row| edge_at(&parts, v(row[0], row[1], row[2]))).collect();
    Ok((body, parts, vec![Bevel { edges, size: BevelSize::Equal(case.number("size")) }]))
}

#[test]
fn bevels_corners() {
    compare("bevels_corners", |case| {
        let mut shapes = Shapes::default();
        let (body, parts, bevels) = if case.name.starts_with("half") {
            half(&mut shapes, case)?
        } else {
            let body = plain(&mut shapes, case)?;
            let parts = topology(&shapes, &body)?;
            let bevels = rows(&shapes, &parts, case);
            (body, parts, bevels)
        };
        let made = chamfer_with(&mut shapes, &body, &parts, &bevels, corner(case))?;
        ours::body(&shapes, &made)
    });
}
