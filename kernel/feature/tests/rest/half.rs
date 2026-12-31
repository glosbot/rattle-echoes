// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A plane as a knife: what `split` leaves on each side of it, and the same with `half_space` and a cut.

use crate::judged::{Case, Ours, compare};
use crate::ours;
use crate::shared::vector;
use body::{Body, Mesh, Shapes, cut, intersect, measure};
use feature::{End, Knife, cone, cuboid, half_space, sphere, split};
use geom::Frame;
use num::{Result, Vec3};

/// The body of a case; see `ops/validate-rest-half.py`.
fn body(shapes: &mut Shapes, kind: u32, size: &[f64]) -> Result<Body> {
    let block = |shapes: &mut Shapes, x: f64, y: f64, z: f64, at: Vec3| {
        cuboid(shapes, &Frame { origin: at, ..Frame::WORLD }, Vec3::new(x, y, z))
    };
    let bar = |shapes: &mut Shapes, radius: f64, height: f64| {
        let end = |z: f64| End { centre: Vec3::new(0.0, 0.0, z), radius };
        cone(shapes, end(-height / 2.0), end(height / 2.0))
    };
    let s = |i: usize| size[i];
    match kind {
        1 => block(shapes, s(0), s(1), s(2), Vec3::ZERO),
        2 => sphere(shapes, Vec3::ZERO, s(0)),
        3 => bar(shapes, s(0), s(1)),
        4 => {
            let (outer, inner) = (bar(shapes, s(0), s(2))?, bar(shapes, s(1), s(2) + 1.0)?);
            cut(shapes, &outer, &[&inner])
        }
        5 => {
            let outer = block(shapes, s(0), s(1), s(2), Vec3::ZERO)?;
            let wall = 2.0 * s(3);
            let inner = block(shapes, s(0) - wall, s(1) - wall, s(2) - wall, Vec3::ZERO)?;
            cut(shapes, &outer, &[&inner])
        }
        _ => {
            let outer = block(shapes, s(0), s(1), s(2), Vec3::ZERO)?;
            let at = Vec3::new(0.0, 0.0, s(2) / 2.0 - s(4) / 2.0 + 0.5);
            let slot = block(shapes, s(3), 2.0 * s(1), s(4) + 1.0, at)?;
            cut(shapes, &outer, &[&slot])
        }
    }
}

/// The pieces of one side as one body: they share the table of surfaces.
fn together(parts: Vec<Body>) -> Option<Body> {
    let mut parts = parts.into_iter();
    let mut whole = parts.next()?;
    for part in parts {
        let first = whole.mesh.points.len() as u32;
        let Mesh { points, triangles, surfaces } = part.mesh;
        whole.mesh.points.extend(points);
        whole.mesh.triangles.extend(triangles.into_iter().map(|t| t.map(|i| i + first)));
        whole.mesh.surfaces.extend(surfaces);
    }
    Some(whole)
}

fn knife(case: &Case) -> Result<(Shapes, Body, Frame, u32)> {
    let mut shapes = Shapes::default();
    let body = body(&mut shapes, case.number("kind") as u32, &case.list("size"))?;
    let plane = Frame::around(vector(&case.list("at")), vector(&case.list("up"))).expect("a plane");
    Ok((shapes, body, plane, case.number("side") as u32))
}

#[test]
fn half_space_as_a_knife() {
    compare("validate-rest-half", |case| {
        let (mut shapes, body, plane, side) = knife(case)?;
        let parts = split(&mut shapes, &body, Knife::Plane(&plane))?;
        let mut sides = [Vec::new(), Vec::new()];
        for part in parts {
            let front = plane.local(measure(&shapes, &part)?.centre).z > 0.0;
            sides[usize::from(front)].push(part);
        }
        match together(std::mem::take(&mut sides[side as usize])) {
            Some(part) => ours::body(&shapes, &part),
            None => Ok(Ours::default()),
        }
    });
}

/// The other way to the same two sides: what `half_space` holds is kept or cut away.
#[test]
fn half_space_and_a_cut() {
    compare("validate-rest-half", |case| {
        let (mut shapes, body, plane, side) = knife(case)?;
        let below = half_space(&mut shapes, &plane, &[&body])?;
        let part = match side {
            0 => intersect(&shapes, &body, &below)?,
            _ => cut(&shapes, &body, &[&below])?,
        };
        ours::body(&shapes, &part)
    });
}

/// Beside the body, on a face, along an edge, through a corner: the knife parts nothing and gives the body back.
#[test]
fn a_knife_that_parts_nothing() {
    let mut shapes = Shapes::default();
    let block = cuboid(&mut shapes, &Frame::WORLD, Vec3::new(40.0, 30.0, 20.0)).expect("a block");
    let cases = [
        ("beside", Vec3::new(0.0, 0.0, 50.0), Vec3::Z),
        ("on the upper face", Vec3::new(0.0, 0.0, 10.0), Vec3::Z),
        ("on the upper face, turned", Vec3::new(3.0, 1.0, 10.0), -Vec3::Z),
        ("along an edge", Vec3::new(20.0, 0.0, 10.0), Vec3::new(1.0, 0.0, 1.0)),
        ("through a corner", Vec3::new(20.0, 15.0, 10.0), Vec3::new(1.0, 1.0, 1.0)),
        ("less than 1e-6 mm inside", Vec3::new(0.0, 0.0, 10.0 - 1e-7), Vec3::Z),
    ];
    for (name, at, up) in cases {
        let plane = Frame::around(at, up).expect("a plane");
        let parts = split(&mut shapes, &block, Knife::Plane(&plane)).unwrap_or_else(|error| panic!("{name}: {error}"));
        assert_eq!(parts.len(), 1, "{name}");
        let volume = measure(&shapes, &parts[0]).expect("a measure").volume;
        assert!((volume - 24000.0).abs() < 1e-6, "{name}: {volume}");
    }
}
