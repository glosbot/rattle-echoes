// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The outlines of this crate against OpenCascade and OpenSCAD. The meshes and the planes are read from the case file.
//! `judged.rs` finds the case files by CARGO_MANIFEST_DIR; our build sets it for tests whose own folder names it, as here.

use body::Mesh;
use geom::{Curve, Frame, Segment};
use judged::{Case, Ours};
use mesh::outlines::{Outline, Skin, curves, outlines, regions, slices};
use num::{Error, Result, Vec3};

#[path = "../../cases/judged.rs"]
mod judged;

fn mesh_of(case: &Case) -> Mesh {
    let points = case.rows("points").iter().map(|p| Vec3::new(p[0], p[1], p[2])).collect();
    let triangles: Vec<[u32; 3]> = case.rows("tris").iter().map(|t| [t[0], t[1], t[2]].map(|i| i as u32)).collect();
    let surfaces = vec![0; triangles.len()];
    Mesh { points, triangles, surfaces }
}

fn vector(case: &Case, name: &str) -> Vec3 {
    let [x, y, z] = case.three(name);
    Vec3::new(x, y, z)
}

/// The plane of a case. A normal without a length is handed on as it is, for the kernel to refuse.
fn plane_of(case: &Case) -> Frame {
    let (origin, normal) = (vector(case, "origin"), vector(case, "normal"));
    Frame::new(origin, normal, vector(case, "x")).unwrap_or(Frame { origin, x: Vec3::X, y: Vec3::Y, z: normal })
}

fn skin_of(case: &Case) -> Result<Skin> {
    match case.word("skin") {
        "below" => Ok(Skin::Below),
        "above" => Ok(Skin::Above),
        word => Err(Error::argument(format!("an unknown side: {word}"))),
    }
}

/// Area, length, number of lines, areas and the sum of area times centre of one cut.
struct Seen {
    area: f64,
    length: f64,
    chains: usize,
    regions: usize,
    moment: Vec3,
}

/// Area and centre of area of one closed line in the plane, the area above 0 counter-clockwise.
fn moment(line: &Outline, plane: &Frame) -> (f64, Vec3) {
    let flat: Vec<Vec3> = line.points.iter().map(|p| plane.local(*p)).collect();
    let from = flat[0];
    let (mut area, mut sum) = (0.0, Vec3::ZERO);
    for pair in flat[1..].windows(2) {
        let (a, b) = (pair[0] - from, pair[1] - from);
        let part = (a.x * b.y - a.y * b.x) / 2.0;
        area += part;
        sum = sum + (a + b) * (part / 3.0);
    }
    (area, plane.vector(Vec3::new(sum.x, sum.y, sum.z)) + plane.point(from) * area)
}

fn seen(lines: &[Outline], plane: &Frame) -> Result<Seen> {
    let areas = regions(lines, plane)?;
    let mut moments = Vec3::ZERO;
    for line in lines {
        moments = moments + moment(line, plane).1;
    }
    Ok(Seen {
        area: areas.iter().map(|region| region.area(plane.z)).sum(),
        length: lines.iter().map(Outline::length).sum(),
        chains: lines.len(),
        regions: areas.len(),
        moment: moments,
    })
}

fn box_of(lines: &[Outline]) -> Vec<f64> {
    let mut low = Vec3::new(f64::INFINITY, f64::INFINITY, f64::INFINITY);
    let mut high = -low;
    for p in lines.iter().flat_map(|line| &line.points) {
        low = Vec3::new(low.x.min(p.x), low.y.min(p.y), low.z.min(p.z));
        high = Vec3::new(high.x.max(p.x), high.y.max(p.y), high.z.max(p.z));
    }
    vec![low.x, low.y, low.z, high.x, high.y, high.z]
}

fn level(case: &Case, plane: &Frame) -> Result<Ours> {
    let lines = outlines(&mesh_of(case), plane, skin_of(case)?)?;
    let found = seen(&lines, plane)?;
    let mut ours = Ours::numbers(&[
        ("area", found.area),
        ("length", found.length),
        ("chains", found.chains as f64),
        ("regions", found.regions as f64),
    ]);
    if found.area > 0.0 {
        let centre = found.moment / found.area;
        ours.values.push(("centre".into(), vec![centre.x, centre.y, centre.z]));
        ours.values.push(("box".into(), box_of(&lines)));
    }
    Ok(ours)
}

fn stack(case: &Case, plane: &Frame) -> Result<Ours> {
    let heights = case.list("heights");
    let cuts = slices(&mesh_of(case), plane, &heights, skin_of(case)?)?;
    let mut ours = Ours::default();
    let mut total = [0.0; 4];
    for (i, lines) in cuts.iter().enumerate() {
        let found = seen(lines, plane)?;
        for (sum, x) in total.iter_mut().zip([found.area, found.length, found.chains as f64, found.regions as f64]) {
            *sum += x;
        }
        ours.values.push((format!("area_{i}"), vec![found.area]));
        ours.values.push((format!("length_{i}"), vec![found.length]));
    }
    ours.values.extend(Ours::numbers(&[("area", total[0]), ("length", total[1])]).values);
    ours.values.extend(Ours::numbers(&[("chains", total[2]), ("regions", total[3])]).values);
    Ok(ours)
}

fn open(case: &Case, plane: &Frame) -> Result<Ours> {
    let lines = outlines(&mesh_of(case), plane, skin_of(case)?)?;
    if lines.iter().any(|line| line.closed) {
        return Err(Error::broken("a line of an open skin is closed"));
    }
    let length = lines.iter().map(Outline::length).sum();
    Ok(Ours::numbers(&[("length", length), ("chains", lines.len() as f64)]))
}

/// The length of a piece of a line or of a circle.
fn length_of(piece: &Segment) -> Result<f64> {
    match &piece.curve {
        Curve::Line { .. } => Ok(piece.end - piece.start),
        Curve::Circle { radius, .. } => Ok(radius * (piece.end - piece.start)),
        _ => Err(Error::broken("a curve that is neither a line nor a circle")),
    }
}

/// The lines and arcs through the cut: their length, and the centre of the area of the line from point to point. The
/// pieces have to be those of the shape: one circle, or four sides and four quarter circles.
fn curved(case: &Case, plane: &Frame) -> Result<Ours> {
    let lines = outlines(&mesh_of(case), plane, skin_of(case)?)?;
    let found = seen(&lines, plane)?;
    let mut length = 0.0;
    let mut kinds = Vec::new();
    for line in &lines {
        for piece in curves(line, plane, case.number("within"), 0.5)? {
            length += length_of(&piece)?;
            kinds.push(match piece.curve {
                Curve::Circle { radius, .. } => format!("circle {radius:.3}"),
                _ => "line".into(),
            });
        }
    }
    kinds.sort();
    let wanted: Vec<String> = match case.name.as_str() {
        "cylinder_arcs" => vec!["circle 10.000".into()],
        _ => [vec!["circle 6.000".into(); 4], vec!["line".into(); 4]].concat(),
    };
    if kinds != wanted {
        return Err(Error::broken(format!("the pieces are {kinds:?}")));
    }
    let centre = found.moment / found.area;
    let mut ours = Ours::numbers(&[("length", length), ("chains", found.chains as f64)]);
    ours.values.push(("centre".into(), vec![centre.x, centre.y, centre.z]));
    Ok(ours)
}

#[test]
fn mesh_shapes_cut() {
    judged::compare("mesh-shapes-cut", |case| {
        let plane = plane_of(case);
        match case.word("mode") {
            "cut" if case.list("heights").len() > 1 => stack(case, &plane),
            "cut" | "refused" => level(case, &plane),
            "open" => open(case, &plane),
            "curves" => curved(case, &plane),
            word => Err(Error::argument(format!("an unknown kind of case: {word}"))),
        }
    });
}
