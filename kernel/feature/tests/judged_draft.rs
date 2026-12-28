// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Slanted walls against OpenCascade and OpenSCAD.

#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;

use body::measure::Patch;
use body::{Body, Shapes, Topology, cut, join, topology};
use feature::{Around, Draft, End, Extrude, Radius, Rounding, Slant, cone, cuboid, draft, extrude, fillet, moved};
use geom::{Curve, Frame, Segment};
use judged::{Case, compare};
use num::{Error, Matrix, Result, Vec3};
use sketch::Border;
use std::f64::consts::{PI, TAU};

fn vector(p: &[f64]) -> Vec3 {
    Vec3::new(p[0], p[1], p[2])
}

/// A block from its corner with the smallest coordinates.
fn block(shapes: &mut Shapes, size: Vec3, at: Vec3) -> Result<Body> {
    cuboid(shapes, &Frame { origin: at + size / 2.0, ..Frame::WORLD }, size)
}

fn shifted(shapes: &mut Shapes, body: &Body, by: Vec3) -> Result<Body> {
    moved(shapes, body, &Matrix { origin: by, ..Matrix::IDENTITY })
}

fn round(shapes: &mut Shapes, at: Vec3, along: Vec3, radii: [f64; 2], height: f64) -> Result<Body> {
    let end = |centre: Vec3, radius: f64| End { centre, radius };
    cone(shapes, end(at, radii[0]), end(at + along * height, radii[1]))
}

/// The edges whose middle fulfils a condition.
fn some_edges(topology: &Topology, which: impl Fn(Vec3) -> bool) -> Vec<u32> {
    let middle = |curve: &Segment| curve.curve.point((curve.start + curve.end) / 2.0);
    let edges = topology.edges.iter().enumerate();
    edges.filter(|(_, edge)| which(middle(&edge.curve))).map(|(number, _)| number as u32).collect()
}

/// The body that the cases call `part`.
fn part(shapes: &mut Shapes, case: &Case) -> Result<Body> {
    let near = |a: f64, b: f64| (a - b).abs() < 1e-6;
    let size = || vector(&case.three("size"));
    match case.word("part") {
        "block" => block(shapes, size(), Vec3::ZERO),
        "rounded" => {
            let (size, rims) = (size(), case.word("rims").to_string());
            let plain = block(shapes, size, Vec3::ZERO)?;
            let topology = topology(shapes, &plain)?;
            let edges = some_edges(&topology, |p| match rims.as_str() {
                "upright" => near(p.z, size.z / 2.0),
                "top" => near(p.z, size.z),
                "eight" => p.z > 0.1 * size.z,
                _ => near(p.z, size.z) && near(p.y, 0.0),
            });
            let radius = Radius::Constant(case.number("r"));
            fillet(shapes, &plain, &topology, &[Rounding { edges, radius, smooth: false }], true)
        }
        "soft" => {
            let (size, radius) = (size(), Radius::Constant(case.number("r2")));
            let plain = block(shapes, size, Vec3::ZERO)?;
            let bars = topology(shapes, &plain)?;
            let edges = some_edges(&bars, |p| near(p.z, size.z / 2.0));
            let bars_radius = Radius::Constant(case.number("r"));
            let edges = [Rounding { edges, radius: bars_radius, smooth: false }];
            let body = fillet(shapes, &plain, &bars, &edges, false)?;
            let topology = topology(shapes, &body)?;
            let edges = some_edges(&topology, |p| near(p.z, size.z));
            fillet(shapes, &body, &topology, &[Rounding { edges, radius, smooth: false }], true)
        }
        "rim" | "foot" => {
            let (size, [x, y], r) = (size(), case.two("at"), case.number("r"));
            let radius = Radius::Constant(case.number("r2"));
            let (body, level) = if case.word("part") == "rim" {
                let tool = round(shapes, Vec3::new(x, y, -1.0), Vec3::Z, [r; 2], size.z + 2.0)?;
                let plain = block(shapes, size, Vec3::ZERO)?;
                (cut(shapes, &plain, &[&tool])?, size.z)
            } else {
                let plate = case.number("plate");
                let post = round(shapes, Vec3::new(x, y, 0.0), Vec3::Z, [r; 2], size.z)?;
                let plain = block(shapes, Vec3::new(size.x, size.y, plate), Vec3::ZERO)?;
                (join(shapes, &[&plain, &post])?, plate)
            };
            let topology = topology(shapes, &body)?;
            let edges = some_edges(&topology, |p| near(p.z, level) && near((p.x - x).hypot(p.y - y), r));
            fillet(shapes, &body, &topology, &[Rounding { edges, radius, smooth: false }], true)
        }
        "post" => round(shapes, Vec3::ZERO, Vec3::Z, [case.number("r"), case.number("r2")], case.number("height")),
        "drilled" => {
            let (size, [x, y]) = (size(), case.two("at"));
            let r = case.number("r");
            let tool = round(shapes, Vec3::new(x, y, -1.0), Vec3::Z, [r; 2], size.z + 2.0)?;
            let plain = block(shapes, size, Vec3::ZERO)?;
            cut(shapes, &plain, &[&tool])
        }
        "crossed" => {
            let (size, [x, z]) = (size(), case.two("at"));
            let r = case.number("r");
            let tool = round(shapes, Vec3::new(x, -1.0, z), Vec3::Y, [r; 2], size.y + 2.0)?;
            let plain = block(shapes, size, Vec3::ZERO)?;
            cut(shapes, &plain, &[&tool])
        }
        "ellipse" | "bore" => {
            let (a, b, m) = (case.number("a"), case.number("b"), case.number("m"));
            let inside = |shapes: &mut Shapes, low: f64, high: f64| {
                if a == b {
                    let radii = [low, high].map(|z| a * (1.0 + m * z));
                    return round(shapes, Vec3::Z * low, Vec3::Z, radii, high - low);
                }
                let curve = Curve::Ellipse { frame: Frame::WORLD, major: a, minor: b };
                let border = vec![(0, Segment { curve, start: 0.0, end: TAU })];
                raised(shapes, &border, [low, high])
            };
            if case.word("part") == "bore" {
                let size = size();
                let tool = inside(shapes, -1.0, size.z + 1.0)?;
                let plain = block(shapes, size, Vec3::new(-size.x / 2.0, -size.y / 2.0, 0.0))?;
                return cut(shapes, &plain, &[&tool]);
            }
            let whole = inside(shapes, 0.0, case.number("height"))?;
            if case.name != "half_post" {
                return Ok(whole);
            }
            let half = block(shapes, Vec3::new(100.0, 50.0, 100.0), Vec3::new(-50.0, -50.0, -50.0))?;
            cut(shapes, &whole, &[&half])
        }
        "stadium" => {
            let (r, d) = (case.number("a"), case.number("d"));
            let line = |from: Vec3, along: Vec3| {
                let curve = Curve::Line { origin: from, direction: along };
                Segment { curve, start: 0.0, end: 2.0 * d }
            };
            let arc = |x: f64, start: f64| {
                let frame = Frame { origin: Vec3::new(x, 0.0, 0.0), ..Frame::WORLD };
                Segment { curve: Curve::Circle { frame, radius: r }, start, end: start + PI }
            };
            let (low, high) = (line(Vec3::new(-d, -r, 0.0), Vec3::X), line(Vec3::new(d, r, 0.0), -Vec3::X));
            let border = vec![(0, low), (1, arc(d, -PI / 2.0)), (2, high), (3, arc(-d, PI / 2.0))];
            raised(shapes, &border, [0.0, case.number("height")])
        }
        "outline" => {
            let corners: Vec<Vec3> = case.rows("outline").iter().map(|p| Vec3::new(p[0], p[1], 0.0)).collect();
            raised(shapes, &polygon(&corners), [0.0, case.number("height")])
        }
        "pocket" => {
            let plain = block(shapes, size(), Vec3::ZERO)?;
            let tool = block(shapes, vector(&case.three("hole")), vector(&case.three("at")))?;
            cut(shapes, &plain, &[&tool])
        }
        other => Err(Error::argument(format!("no part {other}"))),
    }
}

fn polygon(corners: &[Vec3]) -> Border {
    let line = |i: usize| {
        let (a, along) = (corners[i], corners[(i + 1) % corners.len()] - corners[i]);
        let curve = Curve::Line { origin: a, direction: along.unit().expect("two points") };
        (i as u32, Segment { curve, start: 0.0, end: along.length() })
    };
    (0..corners.len()).map(line).collect()
}

fn raised(shapes: &mut Shapes, border: &Border, [start, end]: [f64; 2]) -> Result<Body> {
    let borders = std::slice::from_ref(border);
    extrude(shapes, &Extrude { place: Frame::WORLD, borders, start, end, taper: [0.0; 2], solid: true })
}

/// The faces on which these places lie.
fn faces_at(shapes: &Shapes, body: &Body, topology: &Topology, places: &[Vec<f64>]) -> Result<Vec<u32>> {
    let mut result = Vec::new();
    for place in places {
        for face in 0..topology.faces.len() {
            let patch = Patch::new(shapes, &body.mesh, topology, face)?;
            let foot = patch.surface().nearest(vector(place));
            if foot.distance.abs() < 1e-6 && patch.has(foot.u, foot.v) {
                result.push(face as u32);
            }
        }
    }
    assert!(result.len() >= places.len(), "a place is on no face");
    Ok(result)
}

/// Leans the faces on which the places `on` lie, moved by `far` where there is one.
fn leaning(case: &Case, far: bool, tangent: bool) -> Result<judged::Ours> {
    let mut shapes = Shapes::default();
    let mut body = part(&mut shapes, case)?;
    let far = if far { vector(&case.three("far")) } else { Vec3::ZERO };
    if far != Vec3::ZERO {
        body = shifted(&mut shapes, &body, far)?;
    }
    let topology = topology(&shapes, &body)?;
    let away = |mut places: Vec<Vec<f64>>| {
        for place in &mut places {
            (place[0], place[1], place[2]) = (place[0] + far.x, place[1] + far.y, place[2] + far.z);
        }
        places
    };
    let on = if case.operation == "draft_slope" {
        // A place on the round wall, away from the flat half
        let half = if case.word("part") == "bore" { case.three("size")[2] } else { case.number("height") } / 2.0;
        let wide = case.number("b") * (1.0 + case.number("m") * half);
        vec![vec![0.0, wide, half]]
    } else {
        case.rows("on")
    };
    let faces = faces_at(&shapes, &body, &topology, &away(on))?;
    let angles: Vec<f64> =
        if case.name.starts_with("parting") { case.list("angles") } else { vec![case.number("angle")] };
    let slant = match angles[..] {
        [a, b] => Slant::Both([a.to_radians(), b.to_radians()]),
        [a] if case.name.starts_with("parting") => Slant::Front(a.to_radians()),
        [a] => Slant::Whole(a.to_radians()),
        _ => unreachable!("one or two angles"),
    };
    let (plane, edges);
    let around = if case.operation == "draft_edge" {
        let places = away(case.rows("edges"));
        let on = |edge: usize, p: &[f64]| {
            let curve = &topology.edges[edge].curve;
            (curve.curve.point(curve.nearest(vector(p))) - vector(p)).length() < 1e-6
        };
        let all = 0..topology.edges.len();
        edges = all.filter(|edge| places.iter().any(|p| on(*edge, p))).map(|edge| edge as u32).collect::<Vec<u32>>();
        assert_eq!(edges.len(), places.len(), "a place is on no edge, or on two");
        Around::Edges(&edges)
    } else {
        let rows = case.rows("plane");
        plane = Frame::around(vector(&rows[0]) + far, vector(&rows[1])).expect("a plane");
        Around::Plane(&plane)
    };
    let step = Draft { faces: &faces, pull: vector(&case.three("pull")), around, slant, tangent };
    let result = draft(&mut shapes, &body, &topology, &step)?;
    ours::body(&shapes, &result)
}

#[test]
fn walls() {
    compare("draft", |case| leaning(case, case.name == "flat_far_away", true));
}

#[test]
fn roundings() {
    // Upright roundings either lean with the walls or keep their radius
    compare("draft_follow", |case| leaning(case, case.name == "far_away", case.name == "rings"));
}

#[test]
fn edges() {
    compare("draft_edge", |case| leaning(case, case.name == "far_away", true));
}

#[test]
fn slopes() {
    compare("draft_slope", |case| leaning(case, case.name == "far_away", true));
}
