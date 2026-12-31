// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Builds the good body of a judged case from its parameters and breaks it as they say. `cases/judges/ops/healing_*.py`
//! says what the words mean, and its Python does the same for OpenCascade.

use crate::good::*;
use crate::harm::{apart, edge, lose, ring, shift, turn, turn_face};
use crate::judged::Case;
use crate::limits::moved;
use body::exact::{Body, Loop, Shell, Side};
use geom::{Curve, Frame, Segment, Spline, SplineSurface, Surface};
use num::{Matrix, Vec3};
use std::sync::Arc;

/// The rows of a parameter that may be an empty list.
fn filled(case: &Case, name: &str) -> Vec<Vec<f64>> {
    case.rows(name).into_iter().filter(|row| !row.is_empty()).collect()
}

/// The outline with corners cut off: rows of a corner and the length that is cut from each of its sides.
fn cut_way(way: &[Vec3], mut rows: Vec<Vec<f64>>) -> Vec<Vec3> {
    let mut out = way.to_vec();
    rows.sort_by(|a, b| b[0].total_cmp(&a[0]));
    for row in rows {
        let number = row[0] as usize;
        let p = way[number];
        let beside = [way[(number + way.len() - 1) % way.len()], way[(number + 1) % way.len()]];
        out.splice(number..=number, beside.map(|q| p + (q - p).unit().unwrap() * row[1]));
    }
    out
}

/// A short piece at the end of a side: rows of a side and the length of the piece.
fn split_way(way: &[Vec3], mut rows: Vec<Vec<f64>>) -> Vec<Vec3> {
    let mut out = way.to_vec();
    rows.sort_by(|a, b| b[0].total_cmp(&a[0]));
    for row in rows {
        let number = row[0] as usize;
        let (a, b) = (way[number], way[(number + 1) % way.len()]);
        out.insert(number + 1, b - (b - a).unit().unwrap() * row[1]);
    }
    out
}

/// Bottom, top, the walls along the way and the walls of the holes (rows of x, y and radius). Nothing is shared.
pub fn holed(way: &[Vec3], holes: &[Vec<f64>], height: f64) -> Body {
    let mut body = Body { solid: true, ..Default::default() };
    let up = |p: Vec3| p + v(0.0, 0.0, height);
    for (z, flipped) in [(0.0, true), (height, false)] {
        let mut outline: Vec<Vec3> = way.iter().map(|p| v(p.x, p.y, z)).collect();
        if flipped {
            outline.reverse();
        }
        let mut loops = vec![polygon(&outline)];
        loops.extend(holes.iter().map(|h| circle(v(h[0], h[1], z), h[2], !flipped)));
        let frame = Frame { origin: v(0.0, 0.0, z), ..Frame::WORLD };
        add_face(&mut body, Surface::Plane { frame }, flipped, &loops);
    }
    for (i, &a) in way.iter().enumerate() {
        let b = way[(i + 1) % way.len()];
        let x = (b - a).unit().unwrap();
        let frame = Frame { origin: a, x, y: Vec3::Z, z: x.cross(Vec3::Z) };
        add_face(&mut body, Surface::Plane { frame }, false, &[polygon(&[a, b, up(b), up(a)])]);
    }
    for h in holes {
        let foot = v(h[0], h[1], 0.0);
        let frame = Frame { origin: foot, ..Frame::WORLD };
        let loops = [circle(foot, h[2], true), circle(up(foot), h[2], false)];
        add_face(&mut body, Surface::Cylinder { frame, radius: h[2] }, true, &loops);
    }
    body.shells = vec![Shell { closed: true, faces: (0..body.faces.len() as u32).collect() }];
    body
}

/// A tube or a cone standing on z = 0: bottom, top, outer wall and, with a radius inside, inner wall.
fn round(radii: [f64; 2], inner: f64, height: f64) -> Body {
    let mut body = Body { solid: true, ..Default::default() };
    for (z, radius, flipped) in [(0.0, radii[0], true), (height, radii[1], false)] {
        let mut loops = vec![circle(v(0.0, 0.0, z), radius, flipped)];
        if inner > 0.0 {
            loops.push(circle(v(0.0, 0.0, z), inner, !flipped));
        }
        let frame = Frame { origin: v(0.0, 0.0, z), ..Frame::WORLD };
        add_face(&mut body, Surface::Plane { frame }, flipped, &loops);
    }
    let up = v(0.0, 0.0, height);
    let wall = if radii[0] == radii[1] {
        Surface::Cylinder { frame: Frame::WORLD, radius: radii[0] }
    } else {
        let half_angle = ((radii[1] - radii[0]) / height).atan();
        Surface::Cone { frame: Frame::WORLD, radius: radii[0], half_angle }
    };
    add_face(&mut body, wall, false, &[circle(Vec3::ZERO, radii[0], false), circle(up, radii[1], true)]);
    if inner > 0.0 {
        let wall = Surface::Cylinder { frame: Frame::WORLD, radius: inner };
        add_face(&mut body, wall, true, &[circle(Vec3::ZERO, inner, true), circle(up, inner, false)]);
    }
    body.shells = vec![Shell { closed: true, faces: (0..body.faces.len() as u32).collect() }];
    body
}

/// Puts the faces of a second body, placed, behind those of the first one.
fn beside(mut one: Body, mut two: Body) -> Body {
    let (edges, corners, faces) = (one.edges.len() as u32, one.corners.len() as u32, one.faces.len() as u32);
    for face in &mut two.faces {
        for border in &mut face.loops {
            if let Loop::Edges(sides) = border {
                sides.iter_mut().for_each(|side| side.edge += edges);
            }
        }
    }
    for edge in &mut two.edges {
        (edge.start, edge.end) = (edge.start + corners, edge.end + corners);
    }
    one.shells[0].faces.extend(faces..faces + two.faces.len() as u32);
    one.corners.extend(two.corners);
    one.edges.extend(two.edges);
    one.faces.extend(two.faces);
    one
}

fn translated(body: &Body, by: &[f64]) -> Body {
    moved(body, &Matrix { origin: v(by[0], by[1], by[2]), ..Matrix::IDENTITY })
}

/// The broken body of a case.
pub fn broken(case: &Case) -> Body {
    let damage = case.word("damage").to_string();
    let k = || case.rows("k");
    let numbers = || case.rows("k").concat();
    if case.word("shape") == "tube" || case.word("shape") == "cone" {
        let radii = case.two("r");
        let body = round(radii, case.number("inner"), case.number("height"));
        return harm(case, &damage, body);
    }
    let mut way: Vec<Vec3> = case.rows("way").iter().map(|p| v(p[0], p[1], 0.0)).collect();
    let holes = filled(case, "holes");
    if case.word("shape") == "sheet" {
        let mut outlines = vec![polygon(&way)];
        outlines.extend(holes.iter().map(|h| circle(v(h[0], h[1], 0.0), h[2], true)));
        let mut body = sheet(Surface::Plane { frame: Frame::WORLD }, &outlines);
        if damage == "short" {
            let first = &mut body.edges[0];
            first.curve.end -= numbers()[0];
            let end = first.curve.end_point();
            body.corners.push(end);
            body.edges[0].end = body.corners.len() as u32 - 1;
        }
        return body;
    }
    if damage == "cut" {
        way = cut_way(&way, k());
    }
    if damage == "split" {
        way = split_way(&way, k());
    }
    let height = case.number("height");
    let mut body = holed(&way, &holes, height);
    if case.word("shape") == "two" {
        let s = case.list("second");
        let base = [(0.0, 0.0), (s[3], 0.0), (s[3], s[4]), (0.0, s[4])].map(|(x, y)| v(x, y, 0.0));
        body = beside(body, translated(&holed(&base, &[], s[5]), &s[..3]));
    }
    translated(&harm(case, &damage, body), &case.list("at"))
}

fn harm(case: &Case, damage: &str, mut body: Body) -> Body {
    let k = || case.rows("k");
    let numbers = || case.rows("k").concat();
    let whole = |x: f64| x as usize;
    match damage {
        "none" | "crossed" | "cut" | "split" => {}
        "swap" | "swap_gap" => {
            for row in k().iter().filter(|row| row.len() == 4) {
                ring(&mut body, whole(row[0]), whole(row[1])).swap(whole(row[2]), whole(row[3]));
            }
            if damage == "swap_gap" {
                gap(&mut body, numbers()[numbers().len() - 1]);
            }
        }
        "gap" => gap(&mut body, numbers()[0]),
        "reverse" => {
            for row in k() {
                let side = &mut ring(&mut body, whole(row[0]), whole(row[1]))[whole(row[2])];
                side.forward = !side.forward;
            }
        }
        "turnring" => k().iter().for_each(|row| turn(ring(&mut body, whole(row[0]), whole(row[1])))),
        "drop" => {
            for row in k() {
                ring(&mut body, whole(row[0]), whole(row[1])).remove(whole(row[2]));
            }
        }
        "turn" => numbers().iter().for_each(|face| turn_face(&mut body, whole(*face))),
        "mark" => {
            for face in numbers() {
                body.faces[whole(face)].flipped = !body.faces[whole(face)].flipped;
            }
        }
        "keep" => {
            let kept: Vec<usize> = numbers().into_iter().map(whole).collect();
            for face in (0..body.faces.len()).rev().filter(|face| !kept.contains(face)) {
                lose(&mut body, face);
            }
            body.solid = false;
        }
        "tail" => {
            for row in k() {
                tail(&mut body, whole(row[0]), [row[1], row[2]]);
            }
        }
        "spot" => {
            for row in k() {
                spot(&mut body, case.number("height"), &row);
            }
        }
        "shift" => {
            let by = numbers()[0];
            for face in 0..body.faces.len() {
                let i = face as f64;
                shift(&mut body, face, v((2.4 * i).cos(), (2.4 * i).sin(), (4.08 * i).sin()) * by);
            }
        }
        "shift_one" => {
            let row = numbers();
            shift(&mut body, whole(row[0]), v(row[1], row[2], row[3]));
        }
        "double" => {
            for face in numbers() {
                body.faces.push(body.faces[whole(face)].clone());
                body.shells[0].faces.push(body.faces.len() as u32 - 1);
            }
            body = apart(&body);
        }
        "lose" => {
            let mut lost: Vec<usize> = numbers().into_iter().map(whole).collect();
            lost.sort_unstable();
            lost.iter().rev().for_each(|face| lose(&mut body, *face));
        }
        "pieces" => {
            let row = numbers();
            pieces(&mut body, whole(row[0]), whole(row[1]), whole(row[2]), [row[3], row[4]]);
        }
        "surface" => {
            let row = numbers();
            let face = &mut body.faces[whole(row[0])];
            let Surface::Plane { frame } = &face.surface else { panic!("only a plane is moved") };
            let out = if face.flipped { -frame.z } else { frame.z };
            let place = Matrix { origin: out * row[1], ..Matrix::IDENTITY };
            face.surface = face.surface.moved(&place).unwrap();
        }
        "kink" => kink(&mut body, case),
        "noborder" => {
            for pair in numbers().chunks(2) {
                body.faces[whole(pair[0])].loops.remove(whole(pair[1]));
            }
        }
        _ => panic!("{}: no such damage: {damage}", case.name),
    }
    body
}

/// Every straight side ends this far before its corners.
fn gap(body: &mut Body, by: f64) {
    for number in 0..body.edges.len() {
        let curve = &mut body.edges[number].curve;
        if !matches!(curve.curve, Curve::Line { .. }) {
            continue;
        }
        let sign = if curve.end > curve.start { 1.0 } else { -1.0 };
        (curve.start, curve.end) = (curve.start + by * sign, curve.end - by * sign);
        let ends = [curve.start_point(), curve.end_point()];
        let first = body.corners.len() as u32;
        body.corners.extend(ends);
        (body.edges[number].start, body.edges[number].end) = (first, first + 1);
    }
}

/// The outline of a face goes from its first corner to a point and comes back.
fn tail(body: &mut Body, face: usize, to: [f64; 2]) {
    let first = ring(body, face, 0)[0];
    let old = &body.edges[first.edge as usize];
    let from = if first.forward { old.start } else { old.end };
    let p = body.corners[from as usize];
    let tip = v(to[0], to[1], p.z);
    body.corners.push(tip);
    let end = body.corners.len() as u32 - 1;
    let new = edge(body, line(p, tip), from, end);
    ring(body, face, 0).splice(0..0, [Side { edge: new, forward: true }, Side { edge: new, forward: false }]);
}

/// A tiny hole in the top (x, y, radius), with a disc in it when the fourth number says so.
fn spot(body: &mut Body, height: f64, row: &[f64]) {
    let hole = circle(v(row[0], row[1], height), row[2], true);
    body.corners.push(hole[0].start_point());
    let corner = body.corners.len() as u32 - 1;
    let new = edge(body, hole[0].clone(), corner, corner);
    body.faces[1].loops.push(Loop::Edges(vec![Side { edge: new, forward: true }]));
    if row[3] != 0.0 {
        let mut disc = body.faces[1].clone();
        disc.loops = vec![Loop::Edges(vec![Side { edge: new, forward: false }])];
        body.faces.push(disc);
        body.shells[0].faces.push(body.faces.len() as u32 - 1);
    }
}

/// A straight side becomes three, at two shares of its way.
fn pieces(body: &mut Body, face: usize, border: usize, number: usize, shares: [f64; 2]) {
    let side = ring(body, face, border)[number];
    let old = body.edges[side.edge as usize].clone();
    // The shares count in the direction of the side
    let [start, end] = if side.forward { [old.start, old.end] } else { [old.end, old.start] };
    let [from, to] = if side.forward { [old.curve.start, old.curve.end] } else { [old.curve.end, old.curve.start] };
    let at = shares.map(|share| from + (to - from) * share);
    let first = body.corners.len() as u32;
    body.corners.extend(at.map(|t| old.curve.curve.point(t)));
    let piece = |start: f64, end: f64| Segment { curve: old.curve.curve.clone(), start, end };
    let new = [
        edge(body, piece(from, at[0]), start, first),
        edge(body, piece(at[0], at[1]), first, first + 1),
        edge(body, piece(at[1], to), first + 1, end),
    ];
    ring(body, face, border).splice(number..=number, new.map(|edge| Side { edge, forward: true }));
}

/// The walls at the largest x and y of a box become one surface of degree 1 with a kink.
fn kink(body: &mut Body, case: &Case) {
    let way = case.rows("way");
    let up = v(0.0, 0.0, case.number("height"));
    let [b, c, d] = [1, 2, 3].map(|i| v(way[i][0], way[i][1], 0.0));
    for normal in [Vec3::X, Vec3::Y] {
        let number = facing(body, normal);
        lose(body, number);
    }
    let knots = vec![0.0, 0.0, 1.0, 2.0, 2.0];
    let bent = |by: Vec3| Spline {
        degree: 1,
        knots: knots.clone(),
        points: [b, c, d].map(|p| p + by).to_vec(),
        weights: Vec::new(),
    };
    let surface = SplineSurface {
        degree_u: 1,
        degree_v: 1,
        knots_u: knots.clone(),
        knots_v: vec![0.0, 0.0, 1.0, 1.0],
        points: [b, c, d].iter().flat_map(|p| [*p, *p + up]).collect(),
        weights: Vec::new(),
    };
    let curve = |by: Vec3, start: f64, end: f64| Segment { curve: Curve::Spline(Arc::new(bent(by))), start, end };
    let outline = vec![curve(Vec3::ZERO, 0.0, 2.0), line(d, d + up), curve(up, 2.0, 0.0), line(b + up, b)];
    add_face(body, Surface::Spline(Arc::new(surface)), false, &[outline]);
    body.shells[0].faces.push(body.faces.len() as u32 - 1);
}
