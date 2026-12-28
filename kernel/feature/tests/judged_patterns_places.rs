// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Patterns by places against OpenCascade, OpenSCAD and formulas (`cases/judges/ops/patterns_places.py`): copies on
//! points and frames, grids and random points inside outlines, patterns of patterns, and copies that change.

#[path = "patterns/build.rs"]
mod build;
#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;

use body::{Body, Shapes, join};
use feature::{
    Axis, Change, Row, circle, combined, copies, grid, hexagonal, joined, onto_frames, onto_points, random, screw,
    square, varied,
};
use geom::Frame;
use judged::Case;
use num::{Fault, Matrix, Result, Vec3};
use sketch::Border;
use std::f64::consts::TAU;

/// The body of the case: an L of two boxes with a small box on top, moved by `by`.
fn made(shapes: &mut Shapes, c: &Case, by: Vec3) -> Result<Body> {
    let mut all = Vec::new();
    for p in c.rows("parts") {
        let low = [p[0] + by.x, p[1] + by.y, p[2] + by.z];
        all.push(build::block(shapes, [p[3], p[4], p[5]], low)?);
    }
    join(shapes, &all.iter().collect::<Vec<_>>())
}

/// The frame of a case: the place and the turns in degrees about x, then y, then z.
fn frame(row: &[f64]) -> Frame {
    let (a, b, c) = (row[3].to_radians(), row[4].to_radians(), row[5].to_radians());
    let turn = |v: Vec3| {
        let v = Vec3::new(v.x, v.y * a.cos() - v.z * a.sin(), v.y * a.sin() + v.z * a.cos());
        let v = Vec3::new(v.x * b.cos() + v.z * b.sin(), v.y, -v.x * b.sin() + v.z * b.cos());
        Vec3::new(v.x * c.cos() - v.y * c.sin(), v.x * c.sin() + v.y * c.cos(), v.z)
    };
    Frame { origin: Vec3::new(row[0], row[1], row[2]), x: turn(Vec3::X), y: turn(Vec3::Y), z: turn(Vec3::Z) }
}

/// The plane of a grid: turned by `tilt` about x and by `yaw` about z, and moved to `origin`.
fn plane(c: &Case) -> Frame {
    let [x, y, z] = c.three("origin");
    frame(&[x, y, z, c.number("tilt"), 0.0, c.number("yaw")])
}

/// The borders of a case: the outline and its holes, which go the other way round.
fn outline(c: &Case) -> Vec<Border> {
    let flat = |x: f64, y: f64| Vec3::new(x, y, 0.0);
    let mut borders = Vec::new();
    if c.word("form") == "circle" {
        let [x, y, r] = c.three("circle");
        borders.push(build::round(flat(x, y), r));
    } else {
        borders.push(build::polygon(&c.rows("outer").iter().map(|p| flat(p[0], p[1])).collect::<Vec<_>>()));
    }
    for h in c.rows("holes").iter().filter(|h| h.len() == 3) {
        borders.push(build::border(vec![build::arc(flat(h[0], h[1]), h[2], TAU, 0.0)]));
    }
    for b in c.rows("boxes").iter().filter(|b| b.len() == 4) {
        let corners = [flat(b[0], b[1]), flat(b[0], b[3]), flat(b[2], b[3]), flat(b[2], b[1])];
        borders.push(build::polygon(&corners));
    }
    borders
}

/// The copies of the body whose original stands at the first of the points.
fn at_points(shapes: &mut Shapes, c: &Case, points: &[Vec3]) -> Result<Body> {
    let original = made(shapes, c, points[0])?;
    let places = onto_points(points[0], points)?;
    joined(shapes, &[&original], &places)
}

fn part(c: &Case, word: &str) -> Result<Vec<Matrix>> {
    let v = c.list(word);
    let axis = build::axis(c.three("axis"), [0.0, 0.0, 1.0])?;
    if word.starts_with("row") {
        let direction = Vec3::new(v[1], v[2], v[3]);
        grid(&[Row { direction, count: v[0] as u32, spacing: direction.length(), symmetric: false }])
    } else if word.starts_with("ring") {
        circle(&axis, v[0] as u32, v[1].to_radians(), false)
    } else {
        screw(&Axis { origin: Vec3::ZERO, direction: Vec3::Z }, v[0] as u32, v[1].to_radians(), v[2], false)
    }
}

fn build_case(shapes: &mut Shapes, c: &Case) -> Result<Body> {
    match c.word("what") {
        "points" => {
            let base = build::at(c.three("base"));
            let original = made(shapes, c, base)?;
            let places = onto_points(base, &build::points(&c.rows("points")))?;
            joined(shapes, &[&original], &places)
        }
        "frames" => {
            let start = frame(&c.list("start"));
            let flat = made(shapes, c, Vec3::ZERO)?;
            let place = Matrix { x: start.x, y: start.y, z: start.z, origin: start.origin };
            let original = copies(shapes, &flat, &[place])?.remove(0);
            let frames: Vec<Frame> = c.rows("frames").iter().map(|r| frame(r)).collect();
            let places = onto_frames(&start, &frames)?;
            joined(shapes, &[&original], &places)
        }
        "grid" => {
            let grid = if c.word("kind") == "square" { square } else { hexagonal };
            let angle = c.number("angle").to_radians();
            let points = grid(&plane(c), &outline(c), c.number("spacing"), angle, c.number("margin"))?;
            at_points(shapes, c, &points)
        }
        "random" => {
            let points = random(
                &plane(c),
                &outline(c),
                c.number("count") as usize,
                c.number("distance"),
                c.number("margin"),
                c.number("seed") as u64,
            )?;
            at_points(shapes, c, &points)
        }
        "combined" => {
            let original = made(shapes, c, build::at(c.three("at")))?;
            let mut places = vec![Matrix::IDENTITY];
            for word in c.word("order").split('+') {
                places = combined(&places, &part(c, word)?)?;
            }
            joined(shapes, &[&original], &places)
        }
        _ => {
            let [x, y, z] = c.three("at");
            let offset = Vec3::new(x, y, z);
            let original = match c.word("form") {
                "body" => made(shapes, c, offset)?,
                _ => build::pin(shapes, [x, y, z], c.number("rad"), c.number("high"))?,
            };
            let count = c.number("count");
            let places = if c.word("how") == "row" {
                grid(&[build::row([1.0, 0.0, 0.0], count, c.number("pitch"), false)])?
            } else {
                let axis = build::axis([0.0; 3], [0.0, 0.0, 1.0])?;
                circle(&axis, count as u32, c.list("ring")[1].to_radians(), false)?
            };
            let change = Change {
                centre: build::at(c.three("centre")) + offset,
                growth: c.number("growth"),
                axis: build::at(c.three("axis")).unit().ok_or_else(|| num::Error::argument("no axis"))?,
                angle: c.number("angle").to_radians(),
            };
            let places = varied(&places, &change)?;
            joined(shapes, &[&original], &places)
        }
    }
}

fn compare(operation: &str) {
    judged::compare(operation, |c| {
        let mut shapes = Shapes::default();
        let body = build_case(&mut shapes, c)?;
        ours::body(&shapes, &body)
    });
}

#[test]
fn patterns_places() {
    compare("patterns_places");
}

/// As the judges see it, unchanged; it fails.
#[test]
#[ignore = "open: the judges cut an edge where another solid of the same body touches a part of it, the kernel does not"]
fn patterns_open_places() {
    compare("patterns_open_places");
}

fn refused<T: std::fmt::Debug>(result: Result<T>, fault: Fault, word: &str) {
    let error = result.expect_err(word);
    assert_eq!(error.fault, fault, "{error}");
    assert!(error.text.contains(word), "{error} does not say {word}");
}

#[test]
fn places_refuse_wrong_points_and_frames() {
    let points = [Vec3::X, Vec3::Y, Vec3::X];
    refused(onto_points(Vec3::ZERO, &points), Fault::Refused, "lie at");
    refused(onto_points(Vec3::ZERO, &[Vec3::new(f64::NAN, 0.0, 0.0)]), Fault::Argument, "finite");
    refused(onto_points(Vec3::new(f64::INFINITY, 0.0, 0.0), &[]), Fault::Argument, "finite");
    let left = Frame { z: -Vec3::Z, ..Frame::WORLD };
    refused(onto_frames(&Frame::WORLD, &[left]), Fault::Argument, "right-handed");
    let long = Frame { x: Vec3::X * 2.0, ..Frame::WORLD };
    refused(onto_frames(&long, &[Frame::WORLD]), Fault::Argument, "right-handed");
    let row = |n: u32, spacing: f64| grid(&[Row { direction: Vec3::X, count: n, spacing, symmetric: false }]).unwrap();
    refused(combined(&row(3, 5.0), &row(2, 10.0)), Fault::Refused, "lies on another");
    let change = |growth: f64| Change { centre: Vec3::ZERO, growth, axis: Vec3::Z, angle: 0.1 };
    refused(varied(&row(5, 5.0), &change(-0.25)), Fault::Refused, "times the size");
    refused(varied(&row(3, 5.0), &change(-0.5)), Fault::Refused, "times the size");
}

#[test]
fn grids_refuse_wrong_input() {
    let ring = [build::round(Vec3::ZERO, 10.0)];
    for grid in [square, hexagonal] {
        let at = |spacing: f64, angle: f64, margin: f64| grid(&Frame::WORLD, &ring, spacing, angle, margin);
        refused(at(0.0, 0.0, 0.0), Fault::Argument, "distance");
        refused(at(f64::NAN, 0.0, 0.0), Fault::Argument, "distance");
        refused(at(1.0, f64::INFINITY, 0.0), Fault::Argument, "angle");
        refused(at(1.0, 0.0, -1.0), Fault::Argument, "margin");
        refused(at(0.001, 0.0, 0.0), Fault::Refused, "million");
        refused(grid(&Frame::WORLD, &[], 1.0, 0.0, 0.0), Fault::Argument, "outline");
    }
}

/// Count, distances, margins, the same seed, and what is refused when there is no room. The distance from the borders
/// is worked out here by hand: a ring from 7 to 20 around (3, 4).
#[test]
fn random_points_keep_to_their_rules() {
    let centre = Vec3::new(3.0, 4.0, 0.0);
    let ring = [build::round(centre, 20.0), build::border(vec![build::arc(centre, 7.0, TAU, 0.0)])];
    let at = |count: usize, distance: f64, margin: f64, seed: u64| {
        random(&Frame::WORLD, &ring, count, distance, margin, seed)
    };
    let points = at(40, 3.0, 1.0, 11).unwrap();
    assert_eq!(points.len(), 40);
    for (i, p) in points.iter().enumerate() {
        let far = (*p - centre).length();
        assert!(far >= 8.0 - 1e-6 && far <= 19.0 + 1e-6 && p.z == 0.0, "{p:?}");
        assert!(points[..i].iter().all(|q| (*p - *q).length() >= 3.0), "{p:?}");
    }
    assert_eq!(points, at(40, 3.0, 1.0, 11).unwrap());
    assert_ne!(points, at(40, 3.0, 1.0, 12).unwrap());
    refused(at(1000, 3.0, 1.0, 11), Fault::Refused, "of 1000");
    refused(at(3, 3.0, 20.0, 11), Fault::Refused, "of 3");
    refused(at(3, -1.0, 0.0, 11), Fault::Argument, "distance");
    refused(at(3, f64::NAN, 0.0, 11), Fault::Argument, "distance");
    refused(at(2_000_000, 0.0, 0.0, 11), Fault::Argument, "million");
    assert!(at(0, 1.0, 0.0, 11).unwrap().is_empty());
}
