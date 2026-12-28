// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Faces divided along their silhouette, against OpenCascade, OpenSCAD and formulas.

#[path = "../../cases/judged.rs"]
mod judged;

use body::{Body, Shapes, Topology, cut, join, measure, topology};
use feature::{
    Axis, End, Extrude, Radius, Revolve, Rounding, cone, cuboid, extrude, fillet, revolve, sphere, split_silhouette,
    torus,
};
use geom::{Curve, Frame, Segment};
use judged::{Case, Ours, compare};
use num::{Result, Vec3};
use std::f64::consts::{PI, TAU};

const UPRIGHT: Axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };

fn vector(p: &[f64]) -> Vec3 {
    Vec3::new(p[0], p[1], p[2])
}

fn round(shapes: &mut Shapes, low: f64, high: f64, radii: [f64; 2]) -> Result<Body> {
    let end = |z: f64, radius: f64| End { centre: Vec3::new(0.0, 0.0, z), radius };
    cone(shapes, end(low, radii[0]), end(high, radii[1]))
}

/// The body that the cases call `part`.
fn part(shapes: &mut Shapes, case: &Case) -> Result<Body> {
    match case.word("part") {
        "post" => round(shapes, 0.0, case.number("height"), [case.number("r"), case.number("r2")]),
        "ball" => sphere(shapes, Vec3::ZERO, case.number("r")),
        "ring" => torus(shapes, &UPRIGHT, case.number("r"), case.number("r2")),
        "bore" => {
            let size = vector(&case.three("size"));
            let plain = cuboid(shapes, &Frame { origin: Vec3::Z * (size.z / 2.0), ..Frame::WORLD }, size)?;
            let tool = round(shapes, -1.0, size.z + 1.0, [case.number("r"); 2])?;
            cut(shapes, &plain, &[&tool])
        }
        "rounding" => {
            let size = vector(&case.three("size"));
            let plain = cuboid(shapes, &Frame { origin: size / 2.0, ..Frame::WORLD }, size)?;
            let edges = topology(shapes, &plain)?;
            let at = |edge: &u32| {
                let curve = &edges.edges[*edge as usize].curve;
                let p = curve.curve.point((curve.start + curve.end) / 2.0);
                (p.x - size.x).abs() < 1e-6 && (p.z - size.z).abs() < 1e-6
            };
            let chosen = (0..edges.edges.len() as u32).filter(at).collect();
            let radius = Radius::Constant(case.number("r"));
            fillet(shapes, &plain, &edges, &[Rounding { edges: chosen, radius, smooth: false }], false)
        }
        "oval" => {
            let curve = Curve::Ellipse { frame: Frame::WORLD, major: case.number("r"), minor: case.number("r2") };
            let borders = [vec![(0, Segment { curve, start: 0.0, end: TAU })]];
            let (place, end) = (Frame::WORLD, case.number("height"));
            extrude(shapes, &Extrude { place, borders: &borders, start: 0.0, end, taper: [0.0; 2], solid: true })
        }
        _ => {
            let (a, b, h) = (case.number("r") - 5.0, case.number("r2"), case.number("height"));
            // In the plane of the outline, y goes up along the axis, and the longer half axis with it
            let long = Frame::new(Vec3::X * 5.0, Vec3::Z, Vec3::Y).expect("a frame");
            let t = (h / b).acos();
            let place = |z: f64| Vec3::new(5.0 + a * t.sin(), z, 0.0);
            let line = |from: Vec3, to: Vec3| {
                let direction = (to - from).unit().expect("two places");
                Segment { curve: Curve::Line { origin: from, direction }, start: 0.0, end: (to - from).length() }
            };
            // The y of that frame points along -x, so what lies beyond x = 5 has angles from -π to 0
            let curve = Curve::Ellipse { frame: long, major: b, minor: a };
            let arc = Segment { curve, start: t - PI, end: -t };
            assert!((arc.start_point() - place(-h)).length() < 1e-9 && (arc.end_point() - place(h)).length() < 1e-9);
            let (low, high) = (Vec3::new(4.0, -h, 0.0), Vec3::new(4.0, h, 0.0));
            let border = vec![(0, line(low, place(-h))), (1, arc), (2, line(place(h), high)), (3, line(high, low))];
            // `revolve` takes no ellipse in an outline that reaches the axis
            let core = round(shapes, -h, h, [4.0; 2])?;
            let around = barrel(shapes, &[border])?;
            join(shapes, &[&core, &around])
        }
    }
}

fn barrel(shapes: &mut Shapes, borders: &[sketch::Border]) -> Result<Body> {
    let place = Frame::new(Vec3::ZERO, -Vec3::Y, Vec3::X).expect("a frame");
    revolve(shapes, &Revolve { place, borders, axis: UPRIGHT, start: 0.0, end: TAU, solid: true })
}

/// Areas in front of the outline and behind it, the shadow, the length of the lines, and the number of faces.
fn seen(shapes: &Shapes, body: &Body, topology: &Topology, lines: usize, pull: Vec3) -> Result<Ours> {
    let mut sums = [0.0; 3];
    for (number, face) in topology.faces.iter().enumerate() {
        let patch = body::measure::Patch::new(shapes, &body.mesh, topology, number)?;
        // All of a face lies on one side now
        let own = (0..body.mesh.triangles.len()).filter(|t| body.mesh.surfaces[*t] == face.surface);
        let (mut most, mut other) = (0.0f64, 0.0f64);
        for t in own {
            let p = body.mesh.triangles[t].iter().fold(Vec3::ZERO, |sum, i| sum + body.mesh.points[*i as usize]) / 3.0;
            if let Some(normal) = patch.normal_at(p) {
                (most, other) = (most.max(normal.dot(pull)), other.min(normal.dot(pull)));
            }
        }
        assert!(most < 1e-6 || other > -1e-6, "face {number} looks both ways: {most} {other}");
        if most > 1e-6 {
            sums[0] += face.area;
            for side in face.loops.iter().flat_map(|border| &border.edges) {
                let curve = &topology.edges[side.0 as usize].curve;
                sums[2] += covered(curve, pull) * if side.1 { -1.0 } else { 1.0 };
            }
        } else if other < -1e-6 {
            sums[1] += face.area;
        }
    }
    // Not those that only have a second name now
    let between_parts = |border: &&body::Border| {
        let [one, two] = border.surfaces.map(|number| &shapes.surfaces[number as usize]);
        one == two
    };
    let line: f64 = shapes.borders[lines..].iter().filter(between_parts).map(|border| border.curve.length()).sum();
    Ok(Ours::numbers(&[
        ("front", sums[0]),
        ("back", sums[1]),
        ("shadow", sums[2]),
        ("line", line),
        ("pieces", topology.faces.len() as f64),
    ]))
}

/// Half the integral of (place x step) · pull along a curve, by Simpson's rule.
fn covered(curve: &Segment, pull: Vec3) -> f64 {
    let steps = 20_000;
    let step = (curve.end - curve.start) / f64::from(steps);
    let value = |i: i32| {
        let t = curve.start + step * f64::from(i);
        curve.curve.point(t).cross(derivative(&curve.curve, t)).dot(pull)
    };
    let sum: f64 =
        (0..=steps).map(|i| value(i) * if i == 0 || i == steps { 1.0 } else { f64::from(2 + 2 * (i % 2)) }).sum();
    sum * step / 6.0
}

fn derivative(curve: &Curve, t: f64) -> Vec3 {
    match curve {
        Curve::Line { direction, .. } => *direction,
        Curve::Circle { frame, radius } => (frame.y * t.cos() - frame.x * t.sin()) * *radius,
        Curve::Ellipse { frame, major, minor } => frame.y * (minor * t.cos()) - frame.x * (major * t.sin()),
        Curve::Spline(spline) => spline.derivatives(t)[1],
    }
}

#[test]
fn silhouettes() {
    compare("draft_silhouette", |case| {
        let mut shapes = Shapes::default();
        let whole = part(&mut shapes, case)?;
        let parts = topology(&shapes, &whole)?;
        let faces: Vec<u32> = (0..parts.faces.len() as u32).collect();
        let pull = vector(&case.three("pull")).unit().expect("a direction");
        let known = shapes.borders.len();
        let result = split_silhouette(&mut shapes, &whole, &parts, &faces, pull)?;
        let after = topology(&shapes, &result)?;
        measure(&shapes, &result)?;
        seen(&shapes, &result, &after, known, pull)
    });
}
