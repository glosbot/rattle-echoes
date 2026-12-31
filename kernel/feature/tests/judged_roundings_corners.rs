// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Where roundings and bevels end, against OpenCascade, OpenSCAD and the formulas: the cases of
//! `kernel/cases/judged/roundings-corners*.txt`, made by `kernel/cases/judges/ops/roundings-corners*.py`.

#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;
#[allow(dead_code)]
#[path = "edges/parts.rs"]
mod parts;

use body::{Body, Shapes};
use feature::{Axis, Bevel, BevelSize, chamfer, moved, turn};
use geom::Frame;
use judged::{Case, Ours, compare};
use num::{Result, Vec3};
use parts::*;
use std::f64::consts::{PI, TAU};

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

fn measured(part: &Part) -> Result<Ours> {
    ours::body(&part.shapes, &part.body)
}

/// A rounding or, in a case with `bevel` in its name, a bevel: each group of edges with its size.
fn changed(case: &Case, part: &mut Part, groups: &[(Vec<u32>, f64)]) -> Result<Part> {
    if !case.name.contains("bevel") {
        return part.round_all(groups);
    }
    let bevels: Vec<Bevel> =
        groups.iter().map(|(edges, size)| Bevel { edges: edges.clone(), size: BevelSize::Equal(*size) }).collect();
    let body = chamfer(&mut part.shapes, &part.body, &part.topology, &bevels)?;
    Ok(Part::new(part.shapes.clone(), body))
}

/// The same size `r` of the case on the edges that pass the test; there is exactly one.
fn one_edge(case: &Case, part: &mut Part, choose: impl Fn(Vec3) -> bool) -> Result<Part> {
    let edges = part.edges(choose);
    assert_eq!(edges.len(), 1, "{}: one edge", case.name);
    changed(case, part, &[(edges, case.number("r"))])
}

fn joined(shapes: Shapes, bodies: &[&Body]) -> Result<Part> {
    let body = body::join(&shapes, bodies)?;
    Ok(Part::new(shapes, body))
}

/// A body between flat faces through points.
fn flat(points: &[Vec3], faces: &[Vec<usize>]) -> Result<Part> {
    let mut shapes = Shapes::default();
    let faces: Vec<Vec<Vec<Vec3>>> = faces.iter().map(|face| vec![face.iter().map(|&k| points[k]).collect()]).collect();
    let body = feature::sew(&mut shapes, &faces)?;
    Ok(Part::new(shapes, body))
}

// ---- a round post ----

fn post_outer(case: &Case) -> Result<Ours> {
    let mut shapes = Shapes::default();
    let bar = polygon(&[(0.0, -5.0), (30.0, -5.0), (30.0, 5.0), (0.0, 5.0)]);
    let bar = prism(&mut shapes, &[bar], 0.0, 10.0);
    let post = prism(&mut shapes, &[circle(0.0, 0.0, 8.0)], -4.0, 18.0);
    let mut body = body::join(&shapes, &[&bar, &post])?;
    // Only the turned case has an axis.
    let mut back = None;
    if case.name.ends_with("turned") {
        let [x, y, z] = case.three("axis");
        let axis = v(x, y, z);
        let axis = Axis { origin: Vec3::ZERO, direction: axis * (1.0 / axis.length()) };
        let angle = case.number("angle").to_radians();
        body = moved(&mut shapes, &body, &turn(&axis, angle)?)?;
        back = Some(turn(&axis, -angle)?);
    }
    let mut part = Part::new(shapes, body);
    let done = one_edge(case, &mut part, |p| {
        let p = back.as_ref().map_or(p, |back| back.point(p));
        near(p.z, 10.0) && near(p.y, 5.0) && p.x > 8.0
    })?;
    measured(&done)
}

fn post_inner(case: &Case) -> Result<Ours> {
    let mut shapes = Shapes::default();
    let plate = prism(&mut shapes, &[rectangle(60.0, 40.0)], -5.0, 0.0);
    let wall = polygon(&[(0.0, -3.0), (25.0, -3.0), (25.0, 3.0), (0.0, 3.0)]);
    let wall = prism(&mut shapes, &[wall], 0.0, 10.0);
    let post = prism(&mut shapes, &[circle(0.0, 0.0, 8.0)], 0.0, 12.0);
    let mut part = joined(shapes, &[&plate, &wall, &post])?;
    let done = one_edge(case, &mut part, |p| near(p.z, 0.0) && near(p.y, 3.0) && p.x > 8.0)?;
    measured(&done)
}

/// An angle profile in y and z, cut off all around by a cylinder.
fn open_wall(case: &Case) -> Result<Ours> {
    let mut shapes = Shapes::default();
    let up = Frame { origin: Vec3::ZERO, x: Vec3::Y, y: Vec3::Z, z: Vec3::X };
    let angle = polygon(&[(-10.0, 0.0), (10.0, 0.0), (10.0, 4.0), (-6.0, 4.0), (-6.0, 14.0), (-10.0, 14.0)]);
    let long = placed(&mut shapes, up, &[angle], -30.0, 30.0);
    let rod = prism(&mut shapes, &[circle(0.0, 0.0, 20.0)], -5.0, 20.0);
    let body = body::intersect(&shapes, &long, &rod)?;
    let mut part = Part::new(shapes, body);
    let done = one_edge(case, &mut part, |p| near(p.z, 4.0) && near(p.y, -6.0))?;
    measured(&done)
}

// ---- a tip ----

/// The first edge, from (20, 0, 0) to the tip at the height 25.
fn pyramid(case: &Case) -> Result<Ours> {
    let count = case.number("sides") as usize;
    let mut points: Vec<Vec3> = (0..count)
        .map(|k| {
            let (sin, cos) = (TAU * k as f64 / count as f64).sin_cos();
            v(20.0 * cos, 20.0 * sin, 0.0)
        })
        .collect();
    points.push(v(0.0, 0.0, 25.0));
    let mut faces: Vec<Vec<usize>> = vec![(0..count).rev().collect()];
    faces.extend((0..count).map(|k| vec![k, (k + 1) % count, count]));
    let mut part = flat(&points, &faces)?;
    let done = one_edge(case, &mut part, |p| p.z > 1.0 && p.y.abs() < 1e-6 && p.x > 0.0)?;
    measured(&done)
}

// ---- a leaning plane ----

/// Takes away what lies in front of the plane through `at`, towards `out`.
fn cut(part: &Part, at: Vec3, out: Vec3) -> Result<Part> {
    let mut shapes = part.shapes.clone();
    let place = Frame::around(at, out).expect("a direction");
    let block = placed(&mut shapes, place, &[rectangle(200.0, 200.0)], 0.0, 100.0);
    let body = body::cut(&shapes, &part.body, &[&block])?;
    Ok(Part::new(shapes, body))
}

/// The round edge of radius 10 of a bar, of the foot of a post or of a hole, ending in a plane. We cut first and round
/// then, however the judges went; only `end_slant_bar_first` asks for the other order.
fn slant(case: &Case) -> Result<Ours> {
    let shape = case.word("shape");
    let level = if shape == "bar" { 20.0 } else { 0.0 };
    let mut whole = match shape {
        "bar" => Part::prism(&[circle(0.0, 0.0, 10.0)], 0.0, 20.0),
        "foot" => {
            let mut shapes = Shapes::default();
            let plate = prism(&mut shapes, &[rectangle(60.0, 60.0)], -8.0, 0.0);
            let post = prism(&mut shapes, &[circle(0.0, 0.0, 10.0)], -1.0, 12.0);
            joined(shapes, &[&plate, &post])?
        }
        _ => Part::prism(&[rectangle(60.0, 60.0), hole(circle(0.0, 0.0, 10.0))], -8.0, 0.0),
    };
    let (slope, r) = (case.number("slope"), case.number("r"));
    let (at, out) = (v(case.number("off"), 0.0, level), v(slope.sin(), 0.0, slope.cos()));
    let rim = move |p: Vec3| (p.z - level).abs() < 1e-3 && (p.x.hypot(p.y) - 10.0).abs() < 1e-3;
    if case.name.ends_with("first") {
        let edges = whole.edges(rim);
        let done = changed(case, &mut whole, &[(edges, r)])?;
        return measured(&cut(&done, at, out)?);
    }
    let mut left = cut(&whole, at, out)?;
    let edges = left.edges(|p| rim(p) && (p - at).dot(out) < -1e-6);
    assert!(!edges.is_empty(), "{}: an arc", case.name);
    let done = changed(case, &mut left, &[(edges, r)])?;
    measured(&done)
}

// ---- edges that go straight on ----

fn step_plate() -> Part {
    Part::prism(&[rounded(20.0, 30.0, 3.0)], 0.0, 10.0)
}

/// The straight upper edges with `r`, the arcs between them with `small`.
fn step(case: &Case) -> Result<Ours> {
    let mut part = step_plate();
    let straight = part.edges(|p| near(p.z, 10.0) && (near(p.x.abs(), 10.0) || near(p.y.abs(), 15.0)));
    let arcs = part.edges(|p| near(p.z, 10.0) && p.x.abs() < 9.99 && p.y.abs() < 14.99 && p.x.abs() > 7.01);
    assert_eq!((straight.len(), arcs.len()), (4, 4));
    let done = changed(case, &mut part, &[(straight, case.number("r")), (arcs, case.number("small"))])?;
    measured(&done)
}

/// A bar whose side leans from y = 20 on. `first` and `second` are the sizes on the two halves of the upper edge, 0 none.
fn halves(case: &Case) -> Result<Ours> {
    #[rustfmt::skip]
    let points = [
        v(0.0, 0.0, 0.0), v(10.0, 0.0, 0.0), v(10.0, 20.0, 0.0), v(0.0, 20.0, 0.0),
        v(0.0, 0.0, 8.0), v(10.0, 0.0, 8.0), v(10.0, 20.0, 8.0), v(0.0, 20.0, 8.0),
        v(6.0, 40.0, 0.0), v(0.0, 40.0, 0.0), v(10.0, 40.0, 8.0), v(0.0, 40.0, 8.0), v(2.0, 20.0, 0.0), v(2.0, 40.0, 0.0),
    ];
    #[rustfmt::skip]
    let faces: [&[usize]; 9] = [
        &[4, 5, 6, 10, 11, 7], &[0, 1, 5, 4], &[1, 2, 6, 5], &[2, 12, 6], &[12, 13, 10, 6], &[9, 11, 10, 13],
        &[0, 4, 7, 3], &[3, 7, 11, 9], &[0, 3, 9, 13, 12, 2, 1],
    ];
    let mut part = flat(&points, &faces.map(<[usize]>::to_vec))?;
    let upper = |low: f64, high: f64| part.edges(|p| near(p.x, 10.0) && near(p.z, 8.0) && p.y > low && p.y < high);
    let (first, second) = (case.number("first"), case.number("second"));
    let mut groups = vec![(upper(0.0, 20.0), first), (upper(20.0, 40.0), second)];
    groups.retain(|group| group.1 > 0.0);
    // One size for both halves is one rounding of both edges.
    if first == second {
        groups = vec![(upper(0.0, 40.0), first)];
    }
    let done = changed(case, &mut part, &groups)?;
    measured(&done)
}

// ---- what has to be refused ----

fn refused(case: &Case) -> Result<Ours> {
    if case.name != "end_refused_smooth" {
        return post_outer(case);
    }
    let mut part = step_plate();
    let done = one_edge(case, &mut part, |p| near(p.x, 10.0) && near(p.y, 12.0) && near(p.z, 5.0))?;
    measured(&done)
}

// ---- other angles ----

/// A prism from 0 to 20 with an edge of `angle` degrees at the origin, outer or, with `inner`, in a notch.
fn angle(case: &Case) -> Result<Ours> {
    let half = case.number("angle") * PI / 360.0;
    let (sin, cos) = half.sin_cos();
    let outline = if case.number("inner") > 0.0 {
        let (x, y) = (15.0 * sin, 15.0 * cos);
        let wide = x + 3.0;
        polygon(&[(0.0, 0.0), (-x, y), (-wide, y), (-wide, -5.0), (wide, -5.0), (wide, y), (x, y)])
    } else {
        polygon(&[(0.0, 0.0), (15.0 * cos, -15.0 * sin), (15.0 * cos, 15.0 * sin)])
    };
    let mut part = Part::prism(&[outline], 0.0, 20.0);
    let done = one_edge(case, &mut part, |p| near(p.x, 0.0) && near(p.y, 0.0) && near(p.z, 10.0))?;
    measured(&done)
}

/// Where a rounding or a bevel ends.
fn ends(case: &Case) -> Result<Ours> {
    let name = case.name.as_str();
    let kind = name.split('_').nth(1).unwrap_or("");
    match kind {
        "post" if name.starts_with("end_post_outer") => post_outer(case),
        "post" => post_inner(case),
        "wall" => open_wall(case),
        "pyramid" => pyramid(case),
        "slant" => slant(case),
        "step" if name != "end_step_halves" => step(case),
        "step" | "along" => halves(case),
        "refused" => refused(case),
        "angle" => angle(case),
        _ => panic!("a case that this test does not know: {name}"),
    }
}

/// The part of an operation that a case belongs to is the first word of its name.
fn corners(case: &Case) -> Result<Ours> {
    match case.name.split('_').next() {
        Some("end") => ends(case),
        _ => panic!("a case that this test does not know: {}", case.name),
    }
}

#[test]
fn roundings_corners() {
    compare("roundings-corners", corners);
}

#[test]
fn roundings_corners_arcs() {
    compare("roundings-corners_arcs", corners);
}
