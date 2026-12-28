// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The surface between the two halves of a mould, outside of the part and in its holes.

use super::parting::{Parting, edge_points, walked};
use crate::checks::missing;
use area2d::triangulate_within;
use body::{Body, Mesh, Shapes, measure::bounds};
use geom::{Curve, Frame, Surface};
use num::{Error, Result, Vec2, Vec3};
use std::f64::consts::{PI, TAU};

/// How far a line can lie from its plane, in millimetres.
const FLAT: f64 = 1e-6;

/// The surface that divides a mould outside of the part and in its holes. It begins at the parting lines, reaches beyond
/// `block` on all sides and looks along the pull.
///
/// A line that lies in a plane is continued in that plane, and a hole is closed in the plane of its line. Around a part whose line
/// goes up and down, every edge is moved straight outwards, across the pull; between two edges that turn a corner lies a level
/// piece. That needs an outline without corners that go inwards, made of straight edges and of level arcs.
///
/// Missing: other lines, and parts with several outlines that do not lie in one plane. Give [`split_mould`](super::split_mould)
/// a surface of your own there.
pub fn parting_surface(shapes: &mut Shapes, parting: &Parting, block: &Body) -> Result<Body> {
    let sheet = sheet(shapes, parting, block)?;
    Ok(Body { mesh: compact(sheet), solid: false })
}

/// The same with the points of the part in front, which it shares.
pub(super) fn sheet(shapes: &mut Shapes, parting: &Parting, block: &Body) -> Result<Mesh> {
    let points = edge_points(shapes, parting)?;
    let mut mesh = Mesh { points: parting.body.mesh.points.clone(), triangles: Vec::new(), surfaces: Vec::new() };
    let mut outer: Vec<(usize, Option<Frame>)> = Vec::new();
    for (number, line) in parting.lines.iter().enumerate() {
        let plane = plane_of(parting, number);
        if !line.inner {
            outer.push((number, plane));
            continue;
        }
        let plane = plane.ok_or_else(|| missing("closing a hole of a mould whose line lies in no plane"))?;
        // The line leaves the front faces on its left, and here the other side is filled
        let mut ring = walked(&line.edges, &points);
        ring.reverse();
        flat(shapes, &mut mesh, &plane, &[ring])?;
    }
    let [(first, plane), others @ ..] = &outer[..] else {
        return Err(Error::broken("a part without an outline"));
    };
    let Some(plane) = plane else {
        if !others.is_empty() {
            return Err(missing("a parting surface around several outlines that lie in no plane"));
        }
        outwards(shapes, &mut mesh, parting, *first, &points, block)?;
        return Ok(mesh);
    };
    let same = |other: &Frame| other.z.cross(plane.z).length() < 1e-9 && plane.local(other.origin).z.abs() < FLAT;
    if !others.iter().all(|(_, other)| other.as_ref().is_some_and(same)) {
        return Err(missing("a parting surface around several outlines in different planes"));
    }
    let mut loops: Vec<Vec<u32>> = Vec::new();
    for (number, _) in &outer {
        let mut ring = walked(&parting.lines[*number].edges, &points);
        ring.reverse();
        loops.push(ring);
    }
    // Everything of the block, seen along the pull and straight onto the plane
    let (mut low, mut high) =
        (Vec2::new(f64::INFINITY, f64::INFINITY), Vec2::new(f64::NEG_INFINITY, f64::NEG_INFINITY));
    for p in block.mesh.points.iter().chain(&parting.body.mesh.points) {
        let along = *p - parting.pull * ((*p - plane.origin).dot(plane.z) / parting.pull.dot(plane.z));
        for q in [plane.local(*p), plane.local(along)] {
            low = Vec2::new(low.x.min(q.x), low.y.min(q.y));
            high = Vec2::new(high.x.max(q.x), high.y.max(q.y));
        }
    }
    let margin = 0.1 * (high - low).length();
    let (left, right, near, far) = (low.x - margin, high.x + margin, low.y - margin, high.y + margin);
    let first = mesh.points.len() as u32;
    let corners = [(left, near), (right, near), (right, far), (left, far)];
    mesh.points.extend(corners.map(|(x, y)| plane.point(Vec3::new(x, y, 0.0))));
    loops.push((first..first + 4).collect());
    flat(shapes, &mut mesh, plane, &loops)?;
    Ok(mesh)
}

/// The plane in which a parting line lies. It looks along the pull.
fn plane_of(parting: &Parting, line: usize) -> Option<Frame> {
    let mut places = Vec::new();
    for (edge, backwards) in &parting.lines[line].edges {
        let curve = &parting.topology.edges[*edge as usize].curve;
        let at =
            |i: u32| curve.start + (curve.end - curve.start) * f64::from(if *backwards { 32 - i } else { i }) / 32.0;
        places.extend((0..32).map(|i| curve.curve.point(at(i))));
    }
    let middle = places.iter().fold(Vec3::ZERO, |sum, p| sum + *p) / places.len() as f64;
    let next = |i: usize| places[(i + 1) % places.len()] - middle;
    let normal = (0..places.len()).fold(Vec3::ZERO, |sum, i| sum + (places[i] - middle).cross(next(i))).unit()?;
    let up = normal.dot(parting.pull);
    let normal = if up < 0.0 { -normal } else { normal };
    // Rounding does not make a level line lean
    let normal = if (normal - parting.pull).length() < 1e-9 { parting.pull } else { normal };
    let lies = places.iter().all(|p| (*p - middle).dot(normal).abs() < FLAT);
    if lies && up.abs() > 0.05 { Frame::around(middle, normal) } else { None }
}

/// Fills the area on the left of these loops in a plane.
fn flat(shapes: &mut Shapes, mesh: &mut Mesh, plane: &Frame, loops: &[Vec<u32>]) -> Result<()> {
    let mut numbers: Vec<u32> = Vec::new();
    let own: Vec<Vec<u32>> = loops
        .iter()
        .map(|ring| {
            let first = numbers.len() as u32;
            numbers.extend(ring);
            (first..numbers.len() as u32).collect()
        })
        .collect();
    let local = |point: &u32| {
        let p = plane.local(mesh.points[*point as usize]);
        Vec2::new(p.x, p.y)
    };
    let places: Vec<Vec2> = numbers.iter().map(local).collect();
    let filled = triangulate_within(&places, &own, FLAT)?;
    let filled = filled.ok_or_else(|| Error::broken("a parting line crosses itself"))?;
    let surface = shapes.number(Surface::Plane { frame: *plane });
    mesh.surfaces.extend(filled.iter().map(|_| surface));
    mesh.triangles.extend(filled.into_iter().map(|triangle| triangle.map(|i| numbers[i as usize])));
    Ok(())
}

/// Moves every edge of an outline straight outwards.
fn outwards(
    shapes: &mut Shapes,
    mesh: &mut Mesh,
    parting: &Parting,
    line: usize,
    points: &[Vec<u32>],
    block: &Body,
) -> Result<()> {
    let pull = parting.pull;
    let level = |v: Vec3| (v - pull * v.dot(pull)).unit();
    let mut edges = parting.lines[line].edges.clone();
    let curve = |edge: &(u32, bool)| &parting.topology.edges[edge.0 as usize].curve;
    let along = |edge: &(u32, bool)| {
        let way = curve(edge).end_point() - curve(edge).start_point();
        if edge.1 { -way } else { way }
    };
    let stands = |edge: &(u32, bool)| {
        let straight = matches!(curve(edge).curve, Curve::Line { .. });
        straight && along(edge).cross(pull).length() < 1e-9 * along(edge).length()
    };
    let start =
        edges.iter().position(|edge| !stands(edge)).ok_or_else(|| Error::broken("an outline without a width"))?;
    edges.rotate_left(start);
    let own = [&block.mesh, &parting.body.mesh].map(|mesh| bounds(mesh, &Frame::WORLD));
    let mut reach = 1.0;
    for own in own {
        let own = own?;
        reach += 2.0 * (own.size().length() + own.middle().length());
    }
    // Pairs of a point on the line and one far outside, and the plane between a pair and the one before
    let mut pairs: Vec<(u32, Vec3)> = Vec::new();
    let mut planes: Vec<Option<Frame>> = Vec::new();
    let mut last: Option<Vec3> = None;
    let mut turned = 0.0;
    for edge in &edges {
        let mut own = walked(&[*edge], points);
        let ends = &points[edge.0 as usize];
        own.push(if edge.1 { ends[0] } else { ends[ends.len() - 1] });
        let ways: Vec<Vec3> = match &curve(edge).curve {
            _ if stands(edge) => vec![last.unwrap_or(Vec3::ZERO); own.len()],
            Curve::Line { .. } => {
                let way = level(along(edge)).ok_or_else(|| Error::broken("an edge without a length"))?;
                vec![way.cross(pull); own.len()]
            }
            Curve::Circle { frame, .. } if frame.z.cross(pull).length() < 1e-9 => {
                let (frame, whole) = (*frame, curve(edge));
                let with = (frame.z.dot(pull) > 0.0) == ((whole.end > whole.start) != edge.1);
                if !with {
                    return Err(missing("a parting surface around an outline that goes inwards"));
                }
                turned += (whole.end - whole.start).abs();
                let out = |point: &u32| level(mesh.points[*point as usize] - frame.origin).unwrap_or(Vec3::ZERO);
                own.iter().map(out).collect()
            }
            _ => return Err(missing("a parting surface around a line with a curve that is not level")),
        };
        let start = mesh.points[own[0] as usize];
        if let Some(last) = last {
            turned += corner(&mut pairs, &mut planes, own[0], start, [last, ways[0]], pull)?;
        }
        let plane = match &curve(edge).curve {
            Curve::Line { .. } => Frame::around(start, ways[0].cross(along(edge)).unit().unwrap_or(pull)),
            _ => Frame::around(start, pull),
        };
        let from = usize::from(!pairs.is_empty());
        for (point, way) in own.iter().zip(&ways).skip(from) {
            pairs.push((*point, *way));
            planes.push(plane);
        }
        last = ways.last().copied();
    }
    let (first, way) = pairs[0];
    let place = mesh.points[first as usize];
    turned += corner(&mut pairs, &mut planes, first, place, [last.unwrap_or(way), way], pull)?;
    if (turned - TAU).abs() > 1e-6 {
        return Err(missing("a parting surface around an outline that winds"));
    }
    // The last pair is the first one again
    let count = pairs.len() - 1;
    let far = mesh.points.len() as u32;
    let outer: Vec<Vec3> = pairs[..count].iter().map(|(p, way)| mesh.points[*p as usize] + *way * reach).collect();
    mesh.points.extend(outer);
    for i in 0..count {
        let next = (i + 1) % count;
        let plane = planes[i + 1].ok_or_else(|| Error::broken("an edge without a direction"))?;
        let surface = shapes.number(Surface::Plane { frame: plane });
        let (a, b, p, q) = (pairs[i].0, pairs[next].0, far + i as u32, far + next as u32);
        mesh.triangles.push([a, p, q]);
        mesh.surfaces.push(surface);
        if a != b {
            mesh.triangles.push([a, q, b]);
            mesh.surfaces.push(surface);
        }
    }
    Ok(())
}

/// The level piece between two directions at a corner of an outline. Gives the angle between them.
fn corner(
    pairs: &mut Vec<(u32, Vec3)>,
    planes: &mut Vec<Option<Frame>>,
    point: u32,
    place: Vec3,
    [from, to]: [Vec3; 2],
    pull: Vec3,
) -> Result<f64> {
    let angle = from.cross(to).dot(pull).atan2(from.dot(to));
    if angle.abs() < 1e-9 {
        return Ok(angle);
    }
    if angle < 0.0 || angle > PI - 1e-6 {
        return Err(missing("a parting surface around an outline that goes inwards"));
    }
    let steps = (angle / (PI / 6.0)).ceil();
    for i in 1..=steps as u32 {
        let t = angle * f64::from(i) / steps;
        let way = if f64::from(i) == steps { to } else { from * t.cos() + pull.cross(from) * t.sin() };
        pairs.push((point, way));
        planes.push(Frame::around(place, pull));
    }
    Ok(angle)
}

/// Without the points that no triangle needs.
pub(super) fn compact(mesh: Mesh) -> Mesh {
    let mut numbers = vec![u32::MAX; mesh.points.len()];
    let mut points = Vec::new();
    let mut triangles = mesh.triangles;
    for point in triangles.iter_mut().flatten() {
        let number = &mut numbers[*point as usize];
        if *number == u32::MAX {
            *number = points.len() as u32;
            points.push(mesh.points[*point as usize]);
        }
        *point = *number;
    }
    Mesh { points, triangles, surfaces: mesh.surfaces }
}
