// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The middle line of bodies that look like pipes against OpenCascade and formulas (`cases/judges/ops/helpers_pipe.py`).
//! Each body is built from the path of the case; the line has to come back out of the body.

#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;

use body::{Body, Shapes, join, topology};
use feature::helpers::middle_line;
use feature::{End, PathCorners, Pipe, PipeSection, cone, cuboid, pipe};
use geom::{Curve, Frame, Segment, Spline, Surface};
use judged::{Case, Ours};
use num::{Error, Result, Vec3};

fn point(row: &[f64]) -> Vec3 {
    Vec3::new(row[0], row[1], row[2])
}

fn three(c: &Case, name: &str) -> Vec3 {
    point(&c.three(name))
}

/// The pieces of the path of a case: lines and arcs from `start`, or one Bezier curve.
fn path(c: &Case) -> Result<Vec<Segment>> {
    if c.word("what") == "curve" {
        let points = c.rows("bezier").iter().map(|row| point(row)).collect();
        let spline = Spline { degree: 3, knots: [[0.0; 4], [1.0; 4]].concat(), points, weights: Vec::new() };
        return Ok(vec![Segment { curve: Curve::Spline(spline.into()), start: 0.0, end: 1.0 }]);
    }
    let mut at = three(c, "start");
    let mut pieces = Vec::new();
    for row in c.rows("path") {
        let piece = if row[0] == 1.0 {
            let way = point(&row[1..4]) - at;
            let direction = way.unit().ok_or_else(|| Error::argument("a piece without length"))?;
            Segment { curve: Curve::Line { origin: at, direction }, start: 0.0, end: way.length() }
        } else {
            let centre = point(&row[1..4]);
            let frame = Frame::new(centre, point(&row[4..7]), at - centre);
            let frame = frame.ok_or_else(|| Error::argument("an arc without a place"))?;
            let radius = (at - centre).length();
            Segment { curve: Curve::Circle { frame, radius }, start: 0.0, end: row[7].to_radians() }
        };
        at = piece.curve.point(piece.end);
        pieces.push(piece);
    }
    Ok(pieces)
}

/// The body of a case and the two places beside which its end faces lie.
fn made(shapes: &mut Shapes, c: &Case) -> Result<(Body, [Vec3; 2])> {
    Ok(match c.word("what") {
        "pipe" | "curve" => {
            let path = path(c)?;
            let section = if c.word("section") == "round" { PipeSection::Round } else { PipeSection::Square };
            let wall = Some(c.number("wall")).filter(|wall| *wall > 0.0);
            let size = c.number("size");
            let step = Pipe { path: &path, section, size, wall, corners: PathCorners::Cut, part: 1.0 };
            let ends = [path[0].start_point(), path[path.len() - 1].end_point()];
            (pipe(shapes, &step)?, ends)
        }
        "cone" => {
            let ([low, high], [r, s]) = ([three(c, "low"), three(c, "high")], c.two("radii"));
            (cone(shapes, End { centre: low, radius: r }, End { centre: high, radius: s })?, [low, high])
        }
        "block" | "side" => {
            let size = three(c, "size");
            // `cuboid` has its middle at the origin of its frame
            let at = if c.word("what") == "block" { three(c, "at") } else { Vec3::ZERO };
            let low = at + Vec3::new(size.x / 2.0, size.y / 2.0, 0.0);
            let body = cuboid(shapes, &Frame { origin: at + size * 0.5, ..Frame::WORLD }, size)?;
            let top = low + Vec3::Z * size.z;
            let side = at + Vec3::new(size.x / 2.0, 0.0, size.z / 2.0);
            (body, [low, if c.word("what") == "side" { side } else { top }])
        }
        _ => {
            let (run, rise) = (c.number("run"), c.number("rise"));
            let (radius, branch) = (c.number("radius"), c.number("branch"));
            let end = |centre: Vec3, radius: f64| End { centre, radius };
            let long = cone(shapes, end(Vec3::ZERO, radius), end(Vec3::X * run, radius))?;
            let from = Vec3::X * (run / 2.0);
            let side = cone(shapes, end(from, branch), end(from + Vec3::Y * rise, branch))?;
            (join(shapes, &[&long, &side])?, [Vec3::ZERO, Vec3::X * run])
        }
    })
}

/// The place at half the length of the whole line.
fn half_way(pieces: &[Segment], length: f64) -> Vec3 {
    let mut left = length / 2.0;
    for piece in pieces {
        let size = piece.length();
        if left <= size {
            // The share of the parameter is that of the length on a line and an arc; a spline is halved until it fits
            if !matches!(piece.curve, Curve::Spline(_)) {
                return piece.curve.point(piece.start + (piece.end - piece.start) * left / size);
            }
            let (mut low, mut high) = (piece.start, piece.end);
            for _ in 0..50 {
                let middle = (low + high) / 2.0;
                let part = Segment { curve: piece.curve.clone(), start: piece.start, end: middle };
                (low, high) = if part.length() < left { (middle, high) } else { (low, middle) };
            }
            return piece.curve.point(low);
        }
        left -= size;
    }
    pieces[pieces.len() - 1].end_point()
}

fn answer(c: &Case) -> Result<Ours> {
    let mut shapes = Shapes::default();
    let (body, ends) = made(&mut shapes, c)?;
    let parts = topology(&shapes, &body)?;
    let flat = |number: &u32| {
        let face = &parts.faces[*number as usize];
        matches!(shapes.surfaces[face.surface as usize], Surface::Plane { .. })
    };
    let [from, to] = ends.map(|at| {
        let far = |number: &u32| (parts.faces[*number as usize].centre - at).length();
        (0..parts.faces.len() as u32).filter(flat).min_by(|a, b| far(a).total_cmp(&far(b)))
    });
    let (Some(from), Some(to)) = (from, to) else { return Err(Error::broken("a body without flat faces")) };
    let (pieces, _) = middle_line(&shapes, &body, &parts, [from, to])?;
    let length: f64 = pieces.iter().map(Segment::length).sum();
    let mut found = [pieces[0].start_point(), pieces[pieces.len() - 1].end_point()];
    // In one order: by x, then y, then z, to 1e-6 mm
    let key = |p: Vec3| [p.x, p.y, p.z].map(|x| (x * 1e6).round());
    if key(found[1]).partial_cmp(&key(found[0])) == Some(std::cmp::Ordering::Less) {
        found.swap(0, 1);
    }
    let [a, b] = found;
    let middle = half_way(&pieces, length);
    let mut ours = Ours::numbers(&[
        ("length", length),
        ("x1", a.x),
        ("y1", a.y),
        ("z1", a.z),
        ("x2", b.x),
        ("y2", b.y),
        ("z2", b.z),
        ("pieces", pieces.len() as f64),
    ]);
    ours.values.push(("centre".into(), vec![middle.x, middle.y, middle.z]));
    Ok(ours)
}

#[test]
fn helpers_pipe() {
    judged::compare("helpers_pipe", |c| answer(c));
}
