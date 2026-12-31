// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Rips of boxes, prisms and flat sheets against OpenCascade, OpenSCAD and formulas
//! (`cases/judged/sheet-metal-rip.txt`).

#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;

use body::{Body, Shapes, Topology, topology};
use feature::{Extrude, extrude};
use geom::{Curve, Frame, Segment, Surface};
use judged::Case;
use num::{Result, Vec2, Vec3};
use sheet::*;

fn polygon(corners: &[Vec2]) -> area2d::Border {
    let at = |i: usize| Vec3::new(corners[i % corners.len()].x, corners[i % corners.len()].y, 0.0);
    (0..corners.len())
        .map(|i| {
            let way = at(i + 1) - at(i);
            let curve = Curve::Line { origin: at(i), direction: way.unit().unwrap() };
            (i as u32, Segment { curve, start: 0.0, end: way.length() })
        })
        .collect()
}

/// The inner border of a wall of thickness `t`, for a convex outline that runs counter-clockwise.
fn inset(outline: &[Vec2], t: f64) -> Vec<Vec2> {
    let n = outline.len();
    let lines: Vec<(Vec2, Vec2)> = (0..n)
        .map(|i| {
            let way = (outline[(i + 1) % n] - outline[i]).unit().unwrap();
            (outline[i] + Vec2::new(-way.y, way.x) * t, way)
        })
        .collect();
    (0..n)
        .map(|i| {
            let ((p, d), (q, e)) = (lines[(i + n - 1) % n], lines[i]);
            p + d * ((q - p).cross(e) / d.cross(e))
        })
        .collect()
}

fn outline(case: &Case) -> Vec<Vec2> {
    case.rows("outline").iter().map(|p| Vec2::new(p[0], p[1])).collect()
}

/// A tube with the case's outline, or the closed box of it.
fn solid(shapes: &mut Shapes, case: &Case) -> Result<Body> {
    let (t, h) = (case.number("t"), case.number("height"));
    let outer = polygon(&outline(case));
    let mut inner = inset(&outline(case), t);
    let closed = case.number("closed") > 0.0;
    let mut prism = |borders: &[area2d::Border], start: f64, end: f64| {
        extrude(shapes, &Extrude { place: Frame::WORLD, borders, start, end, taper: [0.0; 2], solid: true })
    };
    if closed {
        let whole = prism(&[outer], 0.0, h)?;
        let hollow = prism(&[polygon(&inner)], t, h - t)?;
        body::cut(shapes, &whole, &[&hollow])
    } else {
        inner.reverse();
        // A hole runs clockwise
        let hole = (0..inner.len()).map(|i| {
            let (a, b) = (inner[i], inner[(i + 1) % inner.len()]);
            let way = Vec3::new(b.x - a.x, b.y - a.y, 0.0);
            let curve = Curve::Line { origin: Vec3::new(a.x, a.y, 0.0), direction: way.unit().unwrap() };
            (i as u32, Segment { curve, start: 0.0, end: way.length() })
        });
        prism(&[outer, hole.collect()], 0.0, h)
    }
}

/// The outward normal of a side of the outline, `top` or `bottom`, and a point of its plane.
fn side(case: &Case, name: &str) -> (Vec3, Vec3) {
    let outline = outline(case);
    let number = |i: usize| {
        let (a, b) = (outline[i], outline[(i + 1) % outline.len()]);
        let way = (b - a).unit().unwrap();
        (Vec3::new(way.y, -way.x, 0.0), Vec3::new(a.x, a.y, 0.0))
    };
    match name {
        "top" => (Vec3::Z, Vec3::Z * case.number("height")),
        "bottom" => (-Vec3::Z, Vec3::ZERO),
        other => number(other.parse::<f64>().unwrap() as usize),
    }
}

/// Whether a face of the body is flat, looks along `normal` and lies through `point`.
fn lies(shapes: &Shapes, parts: &Topology, face: u32, (normal, point): (Vec3, Vec3)) -> bool {
    let own = &parts.faces[face as usize];
    let Some(Surface::Plane { frame }) = shapes.surfaces.get(own.surface as usize) else { return false };
    let z = if own.reversed { -frame.z } else { frame.z };
    z.dot(normal) > 1.0 - 1e-9 && (frame.origin - point).dot(normal).abs() < 1e-6
}

fn face_of(shapes: &Shapes, body: &Body, wanted: (Vec3, Vec3)) -> Result<u32> {
    let parts = topology(shapes, body)?;
    let found = (0..parts.faces.len() as u32).find(|&face| lies(shapes, &parts, face, wanted));
    found.ok_or_else(|| num::Error::refused("the case names a face that the body has not"))
}

fn ripped(shapes: &mut Shapes, case: &Case) -> Result<Body> {
    let t = case.number("t");
    let body = solid(shapes, case)?;
    if case.name.starts_with("face") {
        let face = face_of(shapes, &body, side(case, case.word("face")))?;
        return rip_face(shapes, &body, face, t);
    }
    let gap = case.number("gap");
    if case_has_ends(case) {
        let ends = case.list("ends");
        let ends = [Vec3::new(ends[0], ends[1], ends[2]), Vec3::new(ends[3], ends[4], ends[5])];
        let face = face_of(shapes, &body, side(case, case.word("face")))?;
        return rip_between(shapes, &body, face, ends, t, gap);
    }
    let edge = case.list("edge");
    let middle = Vec3::new(edge[0] + edge[3], edge[1] + edge[4], edge[2] + edge[5]) * 0.5;
    let parts = topology(shapes, &body)?;
    let found = parts.edges.iter().position(|edge| {
        let place = edge.curve.curve.point((edge.curve.start + edge.curve.end) / 2.0);
        (place - middle).length() < 1e-6
    });
    let number = found.ok_or_else(|| num::Error::refused("the case names an edge that the body has not"))?;
    let wanted = side(case, case.word("whole"));
    let whole = parts.edges[number].faces.iter().copied().find(|&face| lies(shapes, &parts, face, wanted));
    let whole = whole.ok_or_else(|| num::Error::refused("the face that stays whole is not at the edge"))?;
    rip_edge(shapes, &body, number as u32, whole, t, gap)
}

/// The names of the cases of a slit between two points.
fn case_has_ends(case: &Case) -> bool {
    ["across", "around", "inside", "to_border", "aslant", "lid"].contains(&case.name.as_str())
}

fn plate(rule: &Rule) -> Result<Sheet> {
    let corners = [(0.0, 0.0), (60.0, 0.0), (60.0, 40.0), (0.0, 40.0)].map(|(x, y)| Vec2::new(x, y));
    Sheet::flat(rule, &Frame::WORLD, &[polygon(&corners)])
}

#[test]
fn rip() {
    judged::compare("sheet-metal-rip", |case| {
        let mut shapes = Shapes::default();
        let body = if case.name.starts_with("flat") {
            let ends = case.list("ends");
            let sheet = plate(&Rule::new(case.number("t")))?;
            let sheet = sheet.rip(Vec2::new(ends[0], ends[1]), Vec2::new(ends[2], ends[3]), case.number("gap"))?;
            sheet.body(&mut shapes)?
        } else if case.name.starts_with("flange") {
            let rule = Rule {
                radius: case.number("r"),
                allowance: Allowance::K(case.number("k")),
                ..Rule::new(case.number("t"))
            };
            let [angle, height] = case.two("flange");
            let sheet = plate(&rule)?;
            let edge = sheet.edge_near(Vec3::new(60.0, 20.0, rule.thickness / 2.0))?;
            let sheet = sheet.flange(&edge, &Flange { angle: angle.to_radians(), ..Flange::new(height) })?;
            let (far, at) = (sheet.flat_pattern()?.high.x, case.number("at"));
            let sheet = sheet.rip(Vec2::new(far, at), Vec2::new(far - case.number("deep"), at), case.number("gap"))?;
            if case.word("state") == "flat" { sheet.flat_body(&mut shapes)? } else { sheet.body(&mut shapes)? }
        } else {
            ripped(&mut shapes, case)?
        };
        ours::body(&shapes, &body)
    });
}

#[test]
fn what_a_rip_refuses() {
    let sheet = plate(&Rule::new(2.0)).unwrap();
    // Right through: two pieces. Without a gap, without a length
    assert!(sheet.rip(Vec2::new(30.0, 0.0), Vec2::new(30.0, 40.0), 1.0).is_err());
    assert!(sheet.rip(Vec2::new(30.0, 0.0), Vec2::new(30.0, 20.0), 0.0).is_err());
    assert!(sheet.rip(Vec2::new(30.0, 5.0), Vec2::new(30.0, 5.0), 1.0).is_err());
    let mut shapes = Shapes::default();
    let body = sheet.body(&mut shapes).unwrap();
    assert!(rip_face(&mut shapes, &body, 99, 2.0).is_err());
    assert!(rip_edge(&mut shapes, &body, 999, 0, 2.0, 1.0).is_err());
    let top = face_of(&shapes, &body, (Vec3::Z, Vec3::Z * 2.0)).unwrap();
    // A plate has no inner face 5 mm behind, and the points have to lie on the face and apart
    assert!(rip_face(&mut shapes, &body, top, 5.0).is_err());
    let on = Vec3::new(10.0, 10.0, 2.0);
    for ends in [[on, on], [on, Vec3::new(20.0, 10.0, 3.0)]] {
        assert!(rip_between(&mut shapes, &body, top, ends, 2.0, 1.0).is_err());
    }
}
