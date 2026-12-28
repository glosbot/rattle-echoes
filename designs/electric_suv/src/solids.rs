// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The few kinds of bodies that the parts are made of, and what is done with them.

use crate::drawing::{Axis, Drawing, line};
use echoes_kernel::{
    Axis as Line, Body, Error, Frame, Matrix, Mesh, Result, Shapes, Vec3, common,
    curve::{Curve, Segment},
    cut,
    edge::{Radius, Rounding, fillet},
    join, measure, moved, pieces,
    solid::{End, Extrude, PathCorners, Pipe, PipeSection, Revolve, cone, extrude, pipe, revolve},
    surface::Surface,
    topology, turn,
};
use std::f64::consts::{PI, TAU};

/// Outlines pushed along an axis; the first one is the outer one, the others are holes.
pub fn push(shapes: &mut Shapes, axis: Axis, drawings: &[Drawing], from: f64, to: f64) -> Result<Body> {
    let borders = drawings.iter().enumerate().map(|(i, drawing)| {
        // Seen along y the drawing (x, z) is a mirror image
        drawing.border(i > 0)
    });
    let borders = borders.collect::<Result<Vec<_>>>()?;
    let (place, start, end) = match axis {
        Axis::X => (Frame { origin: Vec3::ZERO, x: Vec3::Y, y: Vec3::Z, z: Vec3::X }, from, to),
        Axis::Y => (Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y }, -to, -from),
        Axis::Z => (Frame::WORLD, from, to),
    };
    extrude(shapes, &Extrude { place, borders: &borders, start, end, taper: [0.0; 2], solid: true })
}

/// A direction square to another one.
pub fn beside(along: Vec3) -> Vec3 {
    let other = if along.x.abs() < 0.9 { Vec3::X } else { Vec3::Z };
    (other - along * other.dot(along)).unit().unwrap_or(Vec3::Z)
}

/// The outline (distance from the axis, place along the axis) turned around an axis through the origin.
/// Corners on the axis stay sharp: rounded ones would leave a dimple there.
pub fn lathe(shapes: &mut Shapes, along: Vec3, profile: &Drawing) -> Result<Body> {
    let profile = match profile {
        Drawing::Corners(corners) => Drawing::Corners(
            corners.iter().map(|(u, v, radius)| (*u, *v, if *u < 1e-9 { 0.0 } else { *radius })).collect(),
        ),
        round => round.clone(),
    };
    let x = beside(along);
    let place = Frame { origin: Vec3::ZERO, x, y: along, z: x.cross(along) };
    let axis = Line { origin: Vec3::ZERO, direction: along };
    revolve(shapes, &Revolve { place, borders: &[profile.border(false)?], axis, start: 0.0, end: TAU, solid: true })
}

/// A hexagonal prism around an axis; `reach` is half of the size of its wrench.
pub fn hexagon(shapes: &mut Shapes, centre: Vec3, along: Vec3, reach: f64, from: f64, to: f64) -> Result<Body> {
    let x = beside(along);
    let y = along.cross(x);
    let corner = |i: usize, w: f64| {
        let angle = i as f64 * TAU / 6.0;
        centre + (x * angle.cos() + y * angle.sin()) * (reach / (PI / 6.0).cos()) + along * w
    };
    let points: Vec<Vec3> = (0..6).map(|i| corner(i, from)).chain((0..6).map(|i| corner(i, to))).collect();
    flat(shapes, &points, &walls(6))
}

/// A pipe along straight pieces with round bends. With a wall it is hollow.
pub fn bent_pipe(shapes: &mut Shapes, path: &[Vec3], size: f64, bend: f64, wall: Option<f64>) -> Result<Body> {
    let mut pieces = Vec::new();
    let mut last = path[0];
    for i in 1..path.len() {
        let here = path[i];
        let Some(after) = path.get(i + 1).copied() else {
            pieces.push(line(last, here)?);
            break;
        };
        let none = || Error::argument("two places of a path are the same");
        let (come, go) = ((path[i - 1] - here).unit().ok_or_else(none)?, (after - here).unit().ok_or_else(none)?);
        let half = come.dot(go).clamp(-1.0, 1.0).acos() / 2.0;
        if half > 1.565 {
            continue;
        }
        let room = 0.48 * (path[i - 1] - here).length().min((after - here).length());
        let reach = (bend / half.tan()).min(room);
        let radius = reach * half.tan();
        let (from, to) = (here + come * reach, here + go * reach);
        pieces.push(line(last, from)?);
        let centre = here + (come + go).unit().ok_or_else(none)? * (radius / half.sin());
        let x = (from - centre).unit().ok_or_else(none)?;
        let z = come.cross(go).unit().ok_or_else(none)? * -1.0;
        let frame = Frame { origin: centre, x, y: z.cross(x), z };
        pieces.push(Segment { curve: Curve::Circle { frame, radius }, start: 0.0, end: PI - 2.0 * half });
        last = to;
    }
    let corners = PathCorners::Cut;
    pipe(shapes, &Pipe { path: &pieces, section: PipeSection::Round, size, wall, corners, part: 1.0 })
}

/// A round bar between two points.
pub fn bar(shapes: &mut Shapes, from: Vec3, to: Vec3, radius: f64) -> Result<Body> {
    cone(shapes, End { centre: from, radius }, End { centre: to, radius })
}

/// A box by its corners.
pub fn cube(shapes: &mut Shapes, low: (f64, f64, f64), high: (f64, f64, f64)) -> Result<Body> {
    push(shapes, Axis::Z, &[Drawing::rectangle((low.0, low.1), (high.0, high.1), 0.0)], low.2, high.2)
}

/// Bodies made one.
pub fn one(shapes: &Shapes, bodies: &[Body]) -> Result<Body> {
    join(shapes, &bodies.iter().collect::<Vec<_>>())
}

/// A body turned about an axis through a point.
pub fn turned(shapes: &mut Shapes, body: &Body, origin: Vec3, direction: Vec3, angle: f64) -> Result<Body> {
    let matrix = turn(&Line { origin, direction }, angle)?;
    moved(shapes, body, &matrix)
}

/// A body moved by so much.
pub fn shifted(shapes: &mut Shapes, body: &Body, by: Vec3) -> Result<Body> {
    moved(shapes, body, &Matrix { origin: by, ..Matrix::IDENTITY })
}

/// A body without what others take away.
pub fn less(shapes: &Shapes, body: &Body, knives: &[Body]) -> Result<Body> {
    cut(shapes, body, &knives.iter().collect::<Vec<_>>())
}

/// The largest piece of a body, for a cut that leaves crumbs behind the part that it ends at. They fall away; when all of
/// them together are more than a hundredth of the body, that is an error.
pub fn without_crumbs(shapes: &Shapes, body: &Body) -> Result<Body> {
    let mut all = pieces(body)?.into_iter();
    let kept = all.next().ok_or_else(|| Error::refused("a body without a piece"))?;
    let volume = measure(shapes, &kept)?.volume;
    let mut lost = 0.0;
    for crumb in all {
        lost += measure(shapes, &crumb)?.volume;
    }
    if lost > 0.01 * volume {
        return Err(Error::refused(format!("pieces of {lost:.0} mm3 beside one of {volume:.0} mm3 are no crumbs")));
    }
    Ok(kept)
}

/// A body with round holes, each from one point to another.
pub fn drilled(shapes: &mut Shapes, body: &Body, holes: &[(Vec3, Vec3)], radius: f64) -> Result<Body> {
    let knives = holes.iter().map(|(from, to)| bar(shapes, *from, *to, radius)).collect::<Result<Vec<_>>>()?;
    less(shapes, body, &knives)
}

/// What two bodies share.
pub fn shared(shapes: &Shapes, one: &Body, two: &Body) -> Result<Body> {
    common(shapes, &[one, two])
}

/// The faces of a prism with so many corners below and as many above.
pub fn walls(count: usize) -> Vec<Vec<usize>> {
    let mut faces = vec![(0..count).rev().collect::<Vec<_>>(), (count..2 * count).collect()];
    faces.extend((0..count).map(|i| {
        let next = (i + 1) % count;
        vec![i, next, count + next, count + i]
    }));
    faces
}

/// The body of convex flat faces, turned the right way out.
pub fn flat(shapes: &mut Shapes, points: &[Vec3], faces: &[Vec<usize>]) -> Result<Body> {
    let volume = |corners: &[usize]| {
        let first = points[corners[0]];
        corners[1..].windows(2).map(|w| first.dot(points[w[0]].cross(points[w[1]]))).sum::<f64>()
    };
    let inside_out = faces.iter().map(|face| volume(face)).sum::<f64>() < 0.0;
    let mut mesh = Mesh { points: points.to_vec(), ..Mesh::default() };
    for face in faces {
        let mut corners = face.clone();
        if inside_out {
            corners.reverse();
        }
        let first = points[corners[0]];
        let mut normal = Vec3::ZERO;
        for w in corners[1..].windows(2) {
            normal = normal + (points[w[0]] - first).cross(points[w[1]] - first);
        }
        let frame = Frame::new(first, normal, points[corners[1]] - first)
            .ok_or_else(|| Error::argument("a face without an area"))?;
        let number = shapes.number(Surface::Plane { frame });
        for w in corners[1..].windows(2) {
            mesh.triangles.push([corners[0] as u32, w[0] as u32, w[1] as u32]);
            mesh.surfaces.push(number);
        }
    }
    mesh.check().map_err(Error::refused)?;
    Ok(Body { mesh, solid: true })
}

/// The low corner and the high one of a box around points.
pub fn bounds(points: &[Vec3]) -> (Vec3, Vec3) {
    let mut low = Vec3::new(f64::MAX, f64::MAX, f64::MAX);
    let mut high = -low;
    for p in points {
        low = Vec3::new(low.x.min(p.x), low.y.min(p.y), low.z.min(p.z));
        high = Vec3::new(high.x.max(p.x), high.y.max(p.y), high.z.max(p.z));
    }
    (low, high)
}

/// The body with those edges rounded whose middle is chosen.
pub fn round(shapes: &mut Shapes, body: &Body, radius: f64, choose: impl Fn(Vec3) -> bool) -> Result<Body> {
    let faces = topology(shapes, body)?;
    let middle = |curve: &Segment| curve.curve.point((curve.start + curve.end) / 2.0);
    let edges = (0..).zip(&faces.edges).filter(|(_, edge)| choose(middle(&edge.curve)));
    let edges = edges.map(|(number, _)| number).collect();
    fillet(shapes, body, &faces, &[Rounding { edges, radius: Radius::Constant(radius), smooth: false }], true)
}

/// Numbers that look like chance and are the same in every run.
#[derive(Clone, Debug)]
pub struct Chance(pub u64);

impl Chance {
    /// A number between two others.
    pub fn between(&mut self, low: f64, high: f64) -> f64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        low + (high - low) * ((self.0 >> 40) as f64 / (1u64 << 24) as f64)
    }
}
