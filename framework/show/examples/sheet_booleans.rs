// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Bodies, surface bodies and faces divided by each other: `cargo run --release -p show --example sheet_booleans
//! FOLDER`. Parts are drawn a little apart, so that one sees where they were divided.

use body::faces::Piece;
use body::partition::{
    Choice, common_face, cut_sheet, divide, divide_curves, faces_alone, from_heap, join_sheets, select, split_solid,
    with_common_faces,
};
use body::{Body, Mesh, Shapes, topology};
use feature::{
    End, Extrude, FaceKnife, Knife, Sweep, Wall, cone, cuboid, extrude, spaces, sphere, split, split_face, sweep,
};
use geom::{Curve, Frame, Segment, Surface};
use num::{Error, Matrix, Vec3};
use show::Show;
use sketch::Border;
use std::f64::consts::TAU;

fn at(x: f64, y: f64, z: f64) -> Frame {
    Frame { origin: Vec3::new(x, y, z), ..Frame::WORLD }
}

fn line(a: Vec3, b: Vec3) -> Segment {
    let way = b - a;
    Segment { curve: Curve::Line { origin: a, direction: way / way.length() }, start: 0.0, end: way.length() }
}

fn path(points: &[(f64, f64)]) -> Border {
    let points: Vec<Vec3> = points.iter().map(|&(x, y)| Vec3::new(x, y, 0.0)).collect();
    points.windows(2).enumerate().map(|(i, pair)| (i as u32, line(pair[0], pair[1]))).collect()
}

fn arc(x: f64, y: f64, z: f64, radius: f64, start: f64, end: f64) -> Segment {
    Segment { curve: Curve::Circle { frame: at(x, y, z), radius }, start, end }
}

fn wall(shapes: &mut Shapes, place: Frame, border: Border, from: f64, to: f64) -> Result<Body, Error> {
    let borders = [border];
    extrude(shapes, &Extrude { place, borders: &borders, start: from, end: to, taper: [0.0; 2], solid: false })
}

fn plate(shapes: &mut Shapes, z: f64, half: f64) -> Body {
    let corners = [(-half, -half), (half, -half), (half, half), (-half, half)];
    let surface = shapes.number(Surface::Plane { frame: at(0.0, 0.0, z) });
    let points = corners.map(|(x, y)| Vec3::new(x, y, z)).to_vec();
    Body { mesh: Mesh { points, triangles: vec![[0, 1, 2], [0, 2, 3]], surfaces: vec![surface; 2] }, solid: false }
}

/// The bodies moved away from a point, each by a part of the way to its middle.
fn apart(shapes: &mut Shapes, bodies: &[Body], from: Vec3, by: f64) -> Result<Vec<Body>, Error> {
    let mut all = Vec::with_capacity(bodies.len());
    for body in bodies {
        let middle = body::measure(shapes, body)?.centre;
        all.push(pushed(shapes, body, (middle - from) * by)?);
    }
    Ok(all)
}

fn pushed(shapes: &mut Shapes, body: &Body, by: Vec3) -> Result<Body, Error> {
    feature::moved(shapes, body, &Matrix { origin: by, ..Matrix::IDENTITY })
}

/// Each face of a body as a surface body of its own, a little in front of its place.
fn faces(shapes: &mut Shapes, body: &Body, by: f64) -> Result<Vec<Body>, Error> {
    let parts = topology(shapes, body)?;
    let middle = body::measure(shapes, body)?.centre;
    let mut all = Vec::new();
    for (number, face) in parts.faces.iter().enumerate() {
        let alone = faces_alone(shapes, body, &parts, &[number as u32])?;
        all.push(pushed(shapes, &alone, (face.centre - middle) * by)?);
    }
    Ok(all)
}

/// The faces of a body with their borders, as a file would hold them.
fn pieces(shapes: &Shapes, body: &Body) -> Result<Vec<Piece>, Error> {
    let parts = topology(shapes, body)?;
    let edge = |&(edge, against): &(u32, bool)| {
        let curve = &parts.edges[edge as usize].curve;
        if against { curve.reversed() } else { curve.clone() }
    };
    let mut all = Vec::new();
    for face in &parts.faces {
        let mut borders: Vec<Vec<Segment>> = face.loops.iter().map(|l| l.edges.iter().map(edge).collect()).collect();
        if face.reversed {
            borders = borders.iter().map(|b| b.iter().rev().map(Segment::reversed).collect()).collect();
        }
        all.push(Piece { surface: shapes.surfaces[face.surface as usize].clone(), borders });
    }
    Ok(all)
}

/// A curve as a thin rod, shorter by `gap` at both ends.
fn rod(shapes: &mut Shapes, curve: &Segment, radius: f64, gap: f64) -> Result<Body, Error> {
    let off = gap / curve.length() * (curve.end - curve.start);
    let path = [Segment { curve: curve.curve.clone(), start: curve.start + off, end: curve.end - off }];
    let [foot, way, _] = path[0].curve.derivatives(path[0].start);
    let place = Frame::around(foot, way).ok_or(Error::broken("a curve without a direction"))?;
    let borders = [vec![(0, arc(0.0, 0.0, 0.0, radius, 0.0, TAU))]];
    sweep(
        shapes,
        &Sweep { place, borders: &borders, path: &path, keeps_direction: false, twist: 0.0, scale: 1.0, solid: true },
    )
}

fn refs(bodies: &[Body]) -> Vec<&Body> {
    bodies.iter().collect()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut show = Show::new()?;
    let side = Vec3::new(-1.0, -1.4, 1.1);
    let mut shapes = Shapes::default();
    let s = &mut shapes;

    // Surface bodies with each other and with solids
    let ground = plate(s, 0.0, 30.0);
    let bow = wall(s, Frame::WORLD, vec![(0, arc(0.0, -40.0, 0.0, 45.0, 0.9, 2.2))], -12.0, 12.0)?;
    let ball = sphere(s, Vec3::new(8.0, -10.0, 0.0), 9.0)?;
    let before = pushed(s, &body::partition::together(&[ground.clone(), bow.clone()]), Vec3::new(-75.0, 0.0, 0.0))?;
    let ball_before = pushed(s, &ball, Vec3::new(-75.0, 0.0, 0.0))?;
    let parts = divide(s, &[&ground, &bow])?;
    let sheets: Vec<Body> = parts.sheets.into_iter().map(|part| part.body).collect();
    let mut left = Vec::new();
    for sheet in &sheets {
        left.extend(cut_sheet(s, sheet, &[&ball])?);
    }
    let left = apart(s, &left, Vec3::ZERO, 0.25)?;
    let all: Vec<&Body> = [&before, &ball_before].into_iter().chain(&left).collect();
    show.from(side).add("boolean", "surface bodies with each other and with solids", s, &all)?;

    let one = wall(s, Frame::WORLD, path(&[(-20.0, 0.0), (0.0, 0.0), (0.0, 20.0)]), 0.0, 15.0)?;
    let two = wall(s, Frame::WORLD, path(&[(0.0, 20.0), (20.0, 20.0)]), 0.0, 15.0)?;
    let joined = join_sheets(s, &[&one, &two])?;
    show.from(side).add("boolean", "surface bodies joined at their edges", s, &refs(&joined))?;

    // A knife that ends inside
    let block = cuboid(s, &at(0.0, 0.0, 10.0), Vec3::new(40.0, 40.0, 20.0))?;
    let knife = wall(s, Frame::WORLD, path(&[(-6.0, 6.0), (6.0, 6.0), (6.0, -6.0)]), 7.0, 26.0)?;
    let halves = split(s, &block, Knife::Body { body: &knife, extend: true })?;
    let halves = apart(s, &halves, Vec3::new(0.0, 0.0, 10.0), 0.8)?;
    let knife = pushed(s, &knife, Vec3::new(-60.0, 0.0, 0.0))?;
    let block_before = pushed(s, &block, Vec3::new(-60.0, 0.0, 0.0))?;
    let all: Vec<&Body> = [&knife, &block_before].into_iter().chain(&halves).collect();
    show.from(side).add("split_body", "by a surface that ends inside and is made longer", s, &all)?;
    let a = wall(s, Frame::WORLD, path(&[(5.0, -25.0), (5.0, 5.0)]), -5.0, 25.0)?;
    let b = wall(s, Frame::WORLD, path(&[(-25.0, 5.0), (5.0, 5.0)]), -5.0, 25.0)?;
    let halves = split_solid(s, &block, &[&a, &b])?;
    let halves = apart(s, &halves, Vec3::new(0.0, 0.0, 10.0), 0.6)?;
    show.from(side).add("split_body", "by several surfaces that divide it only together", s, &refs(&halves))?;

    // Faces
    let pin =
        cone(s, End { centre: Vec3::ZERO, radius: 15.0 }, End { centre: Vec3::new(0.0, 0.0, 40.0), radius: 15.0 })?;
    let parts = topology(s, &pin)?;
    let up = |angle: f64| {
        let foot = Vec3::new(15.0 * angle.cos(), 15.0 * angle.sin(), 0.0);
        line(foot, foot + Vec3::Z * 40.0)
    };
    let curves = [arc(0.0, 0.0, 25.0, 15.0, 0.0, TAU), up(-2.6), up(-1.4)];
    let made = split_face(s, &pin, &parts, &[], FaceKnife::Curves(&curves))?;
    let made = faces(s, &made, 0.3)?;
    show.from(side).add("split_face", "along a curve on the face", s, &refs(&made))?;
    let parts = topology(s, &block)?;
    let slot = vec![
        (0, line(Vec3::new(-8.0, -5.0, 0.0), Vec3::new(8.0, -5.0, 0.0))),
        (1, arc(8.0, 0.0, 0.0, 5.0, -TAU / 4.0, TAU / 4.0)),
        (2, line(Vec3::new(8.0, 5.0, 0.0), Vec3::new(-8.0, 5.0, 0.0))),
        (3, arc(-8.0, 0.0, 0.0, 5.0, TAU / 4.0, 0.75 * TAU)),
    ];
    let made = split_face(s, &block, &parts, &[], FaceKnife::Sketch(&Frame::WORLD, &[slot]))?;
    let parts = topology(s, &made)?;
    let tilted = Frame::new(Vec3::new(0.0, 0.0, 10.0), Vec3::new(0.0, 0.5, 1.0), Vec3::X).ok_or("a frame")?;
    let made = split_face(s, &made, &parts, &[], FaceKnife::Plane(&tilted))?;
    let made = faces(s, &made, 0.35)?;
    show.from(side).add("split_face", "by a plane, a surface or a sketch thrown onto it", s, &refs(&made))?;

    // Cells
    let end = |way: Vec3, along: f64| End { centre: way * along, radius: 8.0 };
    let bars = [cone(s, end(Vec3::X, -20.0), end(Vec3::X, 20.0))?, cone(s, end(Vec3::Y, -20.0), end(Vec3::Y, 20.0))?];
    let ball = sphere(s, Vec3::ZERO, 11.0)?;
    let cells: Vec<Body> = divide(s, &[&bars[0], &bars[1], &ball])?.solids.into_iter().map(|part| part.body).collect();
    let cells = apart(s, &cells, Vec3::ZERO, 0.6)?;
    show.from(side).add("general_fuse", "every cell between bodies, to pick some of them", s, &refs(&cells))?;
    let choose = |take: &[u32], avoid: &[u32]| Choice { take: take.to_vec(), avoid: avoid.to_vec() };
    let two = select(
        s,
        &[&bars[0], &bars[1], &ball],
        &[vec![choose(&[2], &[])], vec![choose(&[0], &[2]), choose(&[1], &[2])]],
    )?;
    let cutter = cuboid(s, &at(0.0, -30.0, 30.0), Vec3::new(100.0, 60.0, 60.0))?;
    let open = [body::cut(s, &two[0], &[&cutter])?, body::cut(s, &two[1], &[&cutter])?];
    show.from(side).add("general_fuse", "two materials with a wall between them", s, &refs(&open))?;

    // Curves: on the left as they were, on the right their parts, thick where they lie in the ball or the block
    let ball = sphere(s, Vec3::new(-12.0, 0.0, 0.0), 9.0)?;
    let chest = cuboid(s, &at(14.0, 0.0, 0.0), Vec3::new(12.0, 24.0, 12.0))?;
    let curves =
        [line(Vec3::new(-30.0, 0.0, 0.0), Vec3::new(30.0, 0.0, 0.0)), arc(0.0, 0.0, 0.0, 16.0, 0.3, 0.98 * TAU + 0.3)];
    let mut all =
        vec![pushed(s, &ball, Vec3::new(-45.0, -30.0, 0.0))?, pushed(s, &chest, Vec3::new(-45.0, -30.0, 0.0))?];
    for curve in &curves {
        let rod = rod(s, curve, 0.6, 0.0)?;
        all.push(pushed(s, &rod, Vec3::new(-45.0, -30.0, 0.0))?);
    }
    for part in divide_curves(s, &curves, &[&ball, &chest])? {
        all.push(rod(s, &part.curve, if part.inside.is_empty() { 0.6 } else { 1.5 }, 0.7)?);
    }
    show.from(side).add("general_fuse", "curves divided by solids, surface bodies and each other", s, &refs(&all))?;

    // Boundary fill
    let tube = wall(s, Frame::WORLD, vec![(0, arc(0.0, 0.0, 0.0, 16.0, 0.0, TAU))], -6.0, 34.0)?;
    let lid = wall(
        s,
        Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y },
        vec![(0, arc(0.0, -10.0, 0.0, 35.0, 0.6, 2.6))],
        -22.0,
        22.0,
    )?;
    let floor = Frame::WORLD;
    let middle = Frame { origin: Vec3::ZERO, x: Vec3::Y, y: Vec3::Z, z: Vec3::X };
    let rooms = spaces(s, &[Wall::Body(&tube), Wall::Body(&lid), Wall::Plane(&floor), Wall::Plane(&middle)])?;
    let rooms: Vec<Body> = rooms.all(s)?.into_iter().map(|space| space.body).collect();
    let mut rooms = apart(s, &rooms, Vec3::new(0.0, 0.0, 10.0), 0.4)?;
    for sheet in [&tube, &lid] {
        rooms.push(pushed(s, sheet, Vec3::new(-65.0, 0.0, 0.0))?);
    }
    show.from(side).add(
        "general_fuse",
        "closed rooms between surfaces and planes become solids (boundary fill)",
        s,
        &refs(&rooms),
    )?;

    // One common face
    let foot = cuboid(s, &at(0.0, 0.0, 5.0), Vec3::new(40.0, 40.0, 10.0))?;
    let post = cone(
        s,
        End { centre: Vec3::new(0.0, 0.0, 10.0), radius: 10.0 },
        End { centre: Vec3::new(0.0, 0.0, 35.0), radius: 10.0 },
    )?;
    let (made, shared) = with_common_faces(s, &[&foot, &post])?;
    let face = common_face(s, &made[0], &shared[0])?;
    let parts = [made[0].clone(), pushed(s, &face, Vec3::Z * 12.0)?, pushed(s, &made[1], Vec3::Z * 24.0)?];
    show.from(side).add("periodic", "neighbours that share one common face, for simulation", s, &refs(&parts))?;

    // A heap of faces: a block, a hollow in it, a ball in the hollow and a post beside it
    let large = cuboid(s, &at(0.0, 0.0, 0.0), Vec3::new(40.0, 40.0, 40.0))?;
    let hollow = cuboid(s, &at(0.0, 0.0, 0.0), Vec3::new(30.0, 30.0, 30.0))?;
    let ball = sphere(s, Vec3::ZERO, 10.0)?;
    let beside = cuboid(s, &at(45.0, 0.0, 0.0), Vec3::new(10.0, 10.0, 40.0))?;
    let mut heap = Vec::new();
    for body in [&ball, &beside, &hollow, &large] {
        heap.extend(pieces(s, body)?);
    }
    let cutter = cuboid(s, &at(-20.0, -40.0, 20.0), Vec3::new(80.0, 80.0, 80.0))?;
    let mut open = Vec::new();
    for solid in from_heap(s, &heap, 1e-5)? {
        open.push(body::cut(s, &solid, &[&cutter])?);
    }
    show.from(side).add("from_faces", "several shells from one heap of faces, with cavities", s, &refs(&open))?;
    Ok(())
}
