// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Merged faces against OpenCascade, OpenSCAD and formulas: the cases of `cases/judged/self-crossing_merge.txt`.
//! `judges/ops/self-crossing_merge.py` says what the three kinds of cases are.
//!
//! `exact_*`: a cut surface becomes one again, and the whole body is compared. `free_*`: the judges have measured the
//! body before the merge; after it, our test checks faces, edges, the distance and the change of the volume itself.
//! `refused_*`: the call has to end in an error.
//!
//! The edges around the merged face stay where they were, cuts included: every exact case checks that only the edges
//! between the merged faces are gone and that what stays is as long as before. The judges' one surface has vertices
//! where the pieces ended, so along a free border they count each piece too. Two pieces of one line between the same
//! two faces count once for them (the walls of the solids), and our count is made the same way before it is compared.

#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;
#[allow(dead_code)]
#[path = "parts/mod.rs"]
mod parts;

use body::faces::Piece;
use body::{Body, Shapes, Topology, crosses_itself, cut, join, measure, topology};
use feature::surface::stitch_pieces;
use feature::{End, Radius, Rounding, cone, fillet, merge_faces, moved};
use geom::{Curve, Frame, Segment, SplineSurface, Surface};
use judged::{Case, Ours};
use num::{Error, Matrix, Result, Vec3};
use parts::{arc, block, lines, polygon, round, upright};
use std::collections::BTreeMap;
use std::f64::consts::PI;
use std::sync::Arc;

#[test]
fn self_crossing_merge() {
    judged::compare("self-crossing_merge", |case| {
        let mut shapes = Shapes::default();
        match case.name.split('_').next() {
            Some("exact") => exact(&mut shapes, case),
            Some("free") => free(&mut shapes, case),
            _ => refused(&mut shapes, case),
        }
    });
}

/// A closed skin without a border has no place for a merged face. The kernel says that this is not written, so it is no
/// refused case of the judges.
#[test]
fn a_whole_closed_body_is_not_written() {
    let mut shapes = Shapes::default();
    let body = block(&mut shapes, [20.0, 16.0, 12.0], [0.0; 3]).unwrap();
    let parts = topology(&shapes, &body).unwrap();
    let before = shapes.surfaces.len();
    let error = merge_faces(&mut shapes, &body, &parts, &[0, 1, 2, 3, 4, 5], 0.1).unwrap_err();
    assert_eq!(error.fault, num::Fault::Missing, "{}", error.text);
    assert_eq!(shapes.surfaces.len(), before);
}

fn point(p: [f64; 3]) -> Vec3 {
    Vec3::new(p[0], p[1], p[2])
}

fn straight(from: Vec3, to: Vec3) -> Segment {
    let along = to - from;
    let curve = Curve::Line { origin: from, direction: along.unit().expect("two points") };
    Segment { curve, start: 0.0, end: along.length() }
}

/// The one surface of the exact cases.
fn surface(case: &Case) -> SplineSurface {
    let points: Vec<Vec3> = case.rows("net").iter().map(|p| Vec3::new(p[0], p[1], p[2])).collect();
    let weights = case.list("weights");
    if weights.len() > 1 {
        let (knots_u, knots_v) = (vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0], vec![0.0, 0.0, 1.0, 1.0]);
        return SplineSurface { degree_u: 2, degree_v: 1, knots_u, knots_v, points, weights };
    }
    let knots_u = vec![0.0, 0.0, 0.0, 0.0, 0.5, 1.0, 1.0, 1.0, 1.0];
    let knots_v = vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0];
    SplineSurface { degree_u: 3, degree_v: 3, knots_u, knots_v, points, weights: Vec::new() }
}

/// The places between which the surface is cut; -1 stands for no cut.
fn cuts(case: &Case, name: &str) -> Vec<f64> {
    let inner = case.list(name).into_iter().filter(|x| *x > 0.0);
    [0.0].into_iter().chain(inner).chain([1.0]).collect()
}

fn pieces(case: &Case) -> Result<Vec<Piece>> {
    let whole = surface(case);
    let (u, v) = (cuts(case, "cuts_u"), cuts(case, "cuts_v"));
    let turn = case.number("turn") as u32;
    let mut found = Vec::new();
    for a in u.windows(2) {
        for b in v.windows(2) {
            let part = whole.piece((a[0], a[1]), (b[0], b[1]));
            let number = found.len();
            found.push(match (turn, number) {
                (1, 0) => Piece::whole(part.reversed_u())?,
                (1, _) => Piece::whole(part.swapped())?,
                (2, 0) => {
                    let corners = [[a[0], b[0]], [a[1], b[0]], [a[1], b[1]], [a[0], b[1]]];
                    let outline: Vec<Segment> = polygon(&corners).into_iter().map(|(_, segment)| segment).collect();
                    Piece::outlined(Surface::Spline(Arc::new(whole.clone())), &outline, &[])?
                }
                _ => Piece::whole(part)?,
            });
        }
    }
    Ok(found)
}

/// The four walls and the floor of the block below the surface; x goes to 40 and y to 30.
fn walls(case: &Case) -> Result<Vec<Piece>> {
    let whole = surface(case);
    let line = |spline: geom::Spline| {
        let (start, end) = spline.domain();
        Segment { curve: Curve::Spline(Arc::new(spline)), start, end }
    };
    let low = line(whole.line_at_v(0.0));
    let high = line(whole.line_at_v(1.0));
    let left = line(whole.line_at_u(0.0));
    let right = line(whole.line_at_u(1.0));
    let plane = |origin: Vec3, normal: Vec3, border: Vec<Segment>| {
        let frame = Frame::around(origin, normal).expect("a normal");
        Piece { surface: Surface::Plane { frame }, borders: vec![border] }
    };
    // A wall from `a` to `b` on the floor with the curve above it, seen from outside
    let wall = |top: &Segment, a: Vec3, b: Vec3, normal: Vec3| {
        let (from, to) = (top.start_point(), top.end_point());
        let at_a = |p: Vec3| (Vec3::new(p.x, p.y, 0.0) - a).length() < 1e-9;
        let (near_a, near_b, top) = if at_a(from) { (from, to, top.reversed()) } else { (to, from, top.clone()) };
        plane(a, normal, vec![straight(a, b), straight(b, near_b), top, straight(near_a, a)])
    };
    let corner = |x: f64, y: f64| Vec3::new(x, y, 0.0);
    let floor = [corner(0.0, 0.0), corner(0.0, 30.0), corner(40.0, 30.0), corner(40.0, 0.0)];
    let floor_lines = (0..4).map(|i| straight(floor[i], floor[(i + 1) % 4])).collect();
    Ok(vec![
        wall(&low, corner(0.0, 0.0), corner(40.0, 0.0), -Vec3::Y),
        wall(&right, corner(40.0, 0.0), corner(40.0, 30.0), Vec3::X),
        wall(&high, corner(40.0, 30.0), corner(0.0, 30.0), Vec3::Y),
        wall(&left, corner(0.0, 30.0), corner(0.0, 0.0), -Vec3::X),
        plane(floor[0], -Vec3::Z, floor_lines),
    ])
}

fn exact(shapes: &mut Shapes, case: &Case) -> Result<Ours> {
    let solid = case.number("solid") > 0.0;
    let mut all = pieces(case)?;
    let count = all.len();
    if solid {
        all.extend(walls(case)?);
    }
    let sewn = stitch_pieces(shapes, &all, 1e-6, solid)?;
    if sewn.bodies.len() != 1 || (solid && !sewn.free.is_empty()) {
        return Err(Error::broken("the pieces were not sewn to one body"));
    }
    let mut body = sewn.bodies[0].clone();
    body.solid = solid;
    let hole = case.list("hole");
    if hole.len() == 3 {
        let drill = round(shapes, hole[2], point([hole[0], hole[1], -10.0]), point([hole[0], hole[1], 70.0]))?;
        body = cut(shapes, &body, &[&drill])?;
    }
    let parts = topology(shapes, &body)?;
    let spline = |face: &body::Face| matches!(shapes.surfaces[face.surface as usize], Surface::Spline(_));
    let faces: Vec<u32> = (0..).zip(&parts.faces).filter(|(_, face)| spline(face)).map(|(number, _)| number).collect();
    if faces.len() != count {
        return Err(Error::broken(format!("{} faces of the surface before the merge, not {count}", faces.len())));
    }
    let (result, distance) = merge_faces(shapes, &body, &parts, &faces, 0.001)?;
    println!("case {}: distance {distance:.3e}", case.name);
    if distance.is_nan() || distance >= 1e-6 {
        return Err(Error::broken(format!("the pieces of one surface are merged {distance} mm from it")));
    }
    check_sound(shapes, &result, solid)?;
    let inner = |edge: &&body::Edge| edge.faces.len() > 1 && edge.faces.iter().all(|face| faces.contains(face));
    // No border is lost: what stays is as long as before. Pieces that are of one curve, like the two arcs of a hole
    // that the cut went through, may have become one edge again
    let stay: Vec<f64> = parts.edges.iter().filter(|edge| !inner(edge)).map(|edge| edge.length).collect();
    let after = topology(shapes, &result)?;
    let apart = (after.edges.iter().map(|edge| edge.length).sum::<f64>() - stay.iter().sum::<f64>()).abs();
    if after.faces.len() != parts.faces.len() + 1 - count || after.edges.len() > stay.len() || apart > 1e-5 {
        let text = format!("{} faces and {} edges of {}", after.faces.len(), after.edges.len(), stay.len());
        return Err(Error::broken(format!("{text}, their length {apart} mm apart")));
    }
    let mut measured = ours::body(shapes, &result)?;
    for (name, number) in &mut measured.counts {
        if name == "edges" {
            *number -= joints(&after);
        }
    }
    Ok(measured)
}

/// How often two pieces of one line between the same two faces meet at a corner where nothing else does: what the
/// judges take off their count of edges. A ring of pieces stays one edge.
fn joints(parts: &Topology) -> usize {
    let mut at: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
    for (number, edge) in parts.edges.iter().enumerate() {
        for corner in edge.corners.into_iter().flatten() {
            at.entry(corner).or_default().push(number);
        }
    }
    let mut group: Vec<usize> = (0..parts.edges.len()).collect();
    let top = |group: &[usize], mut i: usize| {
        while group[i] != i {
            i = group[i];
        }
        i
    };
    let pair = |i: usize| {
        let mut faces = parts.edges[i].faces.clone();
        faces.sort_unstable();
        faces
    };
    let mut links = 0;
    for edges in at.values() {
        if let [a, b] = edges[..]
            && pair(a).len() == 2
            && pair(a) == pair(b)
        {
            let (one, two) = (top(&group, a), top(&group, b));
            links += usize::from(one != two);
            group[one] = two;
        }
    }
    links
}

fn check_sound(shapes: &Shapes, body: &Body, solid: bool) -> Result<()> {
    if body.solid != solid {
        return Err(Error::broken("a solid became a sheet or the other way round"));
    }
    match crosses_itself(shapes, body)?.first() {
        Some(found) => Err(Error::broken(format!("the merged body crosses itself at {:?}", found.at))),
        None => Ok(()),
    }
}

/// The body of a free or a refused case.
fn shape(shapes: &mut Shapes, case: &Case) -> Result<Body> {
    match case.word("shape") {
        "bent" => {
            let mut outline = lines(&[[0.0, 0.0], [40.0, 0.0]]);
            outline.push((1, arc(40.0, 15.0, 15.0, -PI / 2.0, 0.0)));
            let rest = lines(&[[55.0, 15.0], [55.0, 30.0], [0.0, 30.0], [0.0, 0.0]]);
            outline.extend(rest.into_iter().map(|(i, piece)| (i + 2, piece)));
            let mut body = prism(shapes, outline, 25.0)?;
            let drill = case.list("drill");
            if drill.len() == 3 {
                let from = point([drill[0], -10.0, drill[1]]);
                let tool = round(shapes, drill[2], from, point([drill[0], 50.0, drill[1]]))?;
                body = cut(shapes, &body, &[&tool])?;
            }
            shift(shapes, &body, case)
        }
        "fan" => {
            let (radius, count) = (case.number("radius"), case.number("count") as u32);
            let mut corners = vec![[0.0, 0.0]];
            corners.extend((0..=count).map(|k| PI / 2.0 * f64::from(k) / f64::from(count)).map(|t| {
                let (s, c) = t.sin_cos();
                [radius * c, radius * s]
            }));
            let body = prism(shapes, polygon(&corners), case.number("height"))?;
            shift(shapes, &body, case)
        }
        "drum" => {
            let (radius, count) = (case.number("radius"), case.number("count") as u32);
            let corner = |k: u32| (2.0 * PI * f64::from(k) / f64::from(count)).sin_cos();
            let corners: Vec<[f64; 2]> = (0..count).map(corner).map(|(s, c)| [radius * c, radius * s]).collect();
            prism(shapes, polygon(&corners), case.number("height"))
        }
        "block" => block(shapes, case.three("size"), [0.0; 3]),
        "cones" => {
            let ([a, b, c], high) = (case.three("radii"), case.number("high"));
            let end = |z: f64, radius: f64| End { centre: Vec3::new(0.0, 0.0, z), radius };
            let low = cone(shapes, end(0.0, a), end(high, b))?;
            let top = cone(shapes, end(high, b), end(2.0 * high, c))?;
            join(shapes, &[&low, &top])
        }
        "knob" => {
            let (radius, high) = (case.number("radius"), case.number("high"));
            let body = upright(shapes, radius, 0.0, high, [0.0, 0.0])?;
            let parts = topology(shapes, &body)?;
            let top = parts.edges.iter().position(|edge| edge.curve.start_point().z > high - 1.0);
            let top = top.ok_or_else(|| Error::broken("no edge at the top"))? as u32;
            let radius = Radius::Constant(case.number("round"));
            fillet(shapes, &body, &parts, &[Rounding { edges: vec![top], radius, smooth: false }], false)
        }
        other => panic!("an unknown shape: {other}"),
    }
}

fn prism(shapes: &mut Shapes, outline: sketch::Border, height: f64) -> Result<Body> {
    let borders = &[outline];
    let step = feature::Extrude { place: Frame::WORLD, borders, start: 0.0, end: height, taper: [0.0; 2], solid: true };
    feature::extrude(shapes, &step)
}

fn shift(shapes: &mut Shapes, body: &Body, case: &Case) -> Result<Body> {
    let place = Matrix { origin: point(case.three("at")), ..Matrix::IDENTITY };
    moved(shapes, body, &place)
}

/// The faces that are to become one, as the case file of the judges chooses them.
fn chosen(shapes: &Shapes, parts: &Topology, case: &Case) -> Vec<u32> {
    let at = if matches!(case.word("shape"), "bent" | "fan") { point(case.three("at")) } else { Vec3::ZERO };
    let surface = |face: &body::Face| shapes.surfaces[face.surface as usize].clone();
    let picked = |face: &body::Face| {
        let c = face.centre - at;
        match case.word("shape") {
            "bent" => match surface(face) {
                Surface::Cylinder { radius, .. } => (radius - 15.0).abs() < 1e-9,
                _ => c.y < 14.0 && c.x > 1.0,
            },
            "fan" => (c.z - case.number("height") / 2.0).abs() < 1e-6 && c.x > 1e-3 && c.y > 1e-3,
            "drum" => (c.z - case.number("height") / 2.0).abs() < 1e-6,
            "block" => c.x > 19.0 || c.y > 15.0,
            "cones" => !matches!(surface(face), Surface::Plane { .. }),
            _ => match surface(face) {
                Surface::Torus { .. } => true,
                Surface::Cylinder { .. } => case.word("which") == "side",
                _ => case.word("which") == "top" && c.z > 1.0,
            },
        }
    };
    (0..).zip(&parts.faces).filter(|(_, face)| picked(face)).map(|(number, _)| number).collect()
}

fn free(shapes: &mut Shapes, case: &Case) -> Result<Ours> {
    let body = shape(shapes, case)?;
    let parts = topology(shapes, &body)?;
    let faces = chosen(shapes, &parts, case);
    let area: f64 = faces.iter().map(|face| parts.faces[*face as usize].area).sum();
    let volume = measure(shapes, &body)?.volume;
    let tolerance = case.number("tolerance");
    let (result, distance) = merge_faces(shapes, &body, &parts, &faces, tolerance)?;
    let after = topology(shapes, &result)?;
    let change = (measure(shapes, &result)?.volume - volume).abs();
    let inner = |edge: &&body::Edge| edge.faces.iter().all(|face| faces.contains(face));
    let inner = parts.edges.iter().filter(inner).count();
    println!(
        "case {}: distance {distance:.3e} of {tolerance}, volume by {change:.3e} of {:.3e}",
        case.name,
        distance * area
    );
    // None of these shapes lies on one of its own surfaces
    if distance.is_nan() || distance <= 1e-6 || distance > tolerance {
        return Err(Error::broken(format!("a distance of {distance} with a tolerance of {tolerance}")));
    }
    if change.is_nan() || change > distance * area {
        return Err(Error::broken(format!("the volume changes by {change}, more than {}", distance * area)));
    }
    let (faces_after, edges_after) = (parts.faces.len() + 1 - faces.len(), parts.edges.len() - inner);
    if (after.faces.len(), after.edges.len()) != (faces_after, edges_after) {
        let text =
            format!("{} faces and {} edges, not {faces_after} and {edges_after}", after.faces.len(), after.edges.len());
        return Err(Error::broken(text));
    }
    check_sound(shapes, &result, true)?;
    Ok(Ours::numbers(&[
        ("volume", volume),
        ("area_merged", area),
        ("faces_before", parts.faces.len() as f64),
        ("edges_before", parts.edges.len() as f64),
        ("merged", faces.len() as f64),
    ]))
}

fn refused(shapes: &mut Shapes, case: &Case) -> Result<Ours> {
    let body = shape(shapes, case)?;
    let parts = topology(shapes, &body)?;
    let faces: Vec<u32> = match case.name.as_str() {
        "refused_tolerance" => chosen(shapes, &parts, case),
        "refused_apart" => {
            let far = |b: &u32| !parts.edges.iter().any(|edge| edge.faces.contains(&0) && edge.faces.contains(b));
            vec![0, (1..parts.faces.len() as u32).find(far).expect("an opposite face")]
        }
        _ => case.list("faces").iter().map(|x| *x as u32).collect(),
    };
    let (tolerance, before) = (case.number("tolerance"), shapes.surfaces.len());
    let error = match merge_faces(shapes, &body, &parts, &faces, tolerance) {
        Ok(_) => return Ok(Ours::default()),
        Err(error) => error,
    };
    println!("case {}: {}", case.name, error.text);
    if shapes.surfaces.len() != before {
        return Err(Error::broken("a refused call changed the table of surfaces"));
    }
    if case.name == "refused_tolerance" {
        let text = error.text.split("it takes ").nth(1);
        let takes = text.and_then(|text| text.trim_end_matches(" mm").parse::<f64>().ok());
        let takes = takes.ok_or_else(|| Error::broken(format!("no distance in: {}", error.text)))?;
        let (_, distance) = merge_faces(shapes, &body, &parts, &faces, takes)
            .map_err(|e| Error::broken(format!("with the distance it names, {takes}: {}", e.text)))?;
        println!("case {}: it takes {takes}, then {distance:.3e}", case.name);
        if distance > takes || takes <= tolerance {
            return Err(Error::broken(format!("{distance} mm with the {takes} mm that were named")));
        }
    }
    Err(error)
}
