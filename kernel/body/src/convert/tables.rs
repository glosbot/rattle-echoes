// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! From the triangles of a body to the tables of its exact faces, and back.

use super::chart::Chart;
use super::grid::cut;
use crate::exact::{self, Edge, Face, Loop, Shell, Side};
use crate::faces;
use crate::{Body, Mesh, Shapes, topology};
use geom::Surface;
use num::{Result, Vec3};

/// The exact faces of a body: the same faces and edges in the same order as `topology` has them.
///
/// All pieces of the body are in one table, each with a shell of its own; the first shell is not always the outer one.
/// Lengths are right to 1e-6 mm wherever `topology` is.
pub fn exact(shapes: &Shapes, body: &Body) -> Result<exact::Body> {
    let topology = topology(shapes, body)?;
    let mut whole = exact::Body { solid: body.solid, corners: topology.corners, ..exact::Body::default() };
    for edge in topology.edges {
        let [start, end] = edge.corners.unwrap_or_else(|| {
            // A closed curve has a corner where it begins
            whole.corners.push(edge.curve.start_point());
            [whole.corners.len() as u32 - 1; 2]
        });
        for (corner, p) in [(start, edge.curve.start_point()), (end, edge.curve.end_point())] {
            whole.gap = whole.gap.max((whole.corners[corner as usize] - p).length());
        }
        whole.edges.push(Edge { curve: edge.curve, start, end });
    }
    for face in &topology.faces {
        let surface = shapes.surfaces[face.surface as usize].clone();
        let side = |&(edge, backwards): &(u32, bool)| Side { edge, forward: !backwards };
        let borders = face.loops.iter().map(|border| Loop::Edges(border.edges.iter().map(side).collect()));
        let mut loops: Vec<Loop> = borders.collect();
        if let Some(tip) = tip_inside(&surface, &face.triangles, &body.mesh, &loops, &whole) {
            whole.corners.push(tip);
            loops.push(Loop::Corner(whole.corners.len() as u32 - 1));
        }
        whole.faces.push(Face { name: String::new(), color: None, surface, flipped: face.reversed, loops });
    }
    whole.shells = shells(&whole);
    Ok(whole)
}

/// A body whose faces are those of the tables, one for one: neighbours on the same surface stay two faces, and a flat
/// spline surface stays a spline surface. `faces::body` would make one face and a plane of them.
///
/// Each face gets its own number in `shapes`, even where a surface is there already. For the rest it is `faces::body`.
pub fn body(shapes: &mut Shapes, exact: &exact::Body) -> Result<Body> {
    let is_wide = |face: &Face| !face.loops.is_empty() && between_tips(&face.surface).is_some();
    if !exact.faces.iter().any(is_wide) {
        return faces::body_in_groups(shapes, exact, &(0..exact.faces.len() as u32).collect::<Vec<_>>());
    }
    // A flat map shows no more than one of two tips. So such faces are cut into triangles in two halves, and as these have one
    // number, they are one face of the body.
    let cuts = exact.faces.iter().map(|face| {
        let mut cuts = [Vec::new(), Vec::new()];
        if let Some((axis, at)) = between_tips(&face.surface).filter(|_| is_wide(face)) {
            cuts[axis].push(at);
        }
        cuts
    });
    let (halves, from) = cut(exact, &cuts.collect(), &vec![Vec::new(); exact.edges.len()])?;
    faces::body_in_groups(shapes, &halves, &from)
}

/// The same body with as few faces and edges as it can have: neighbours on one surface become one face, spline surfaces that are
/// flat become planes, and edges that go on into each other between the same two faces become one. It is the way back from
/// `divided`; for faces on splines ask `recognised` first.
///
/// Surfaces are the same up to 1e-6 mm, see `geom::Surface::same`.
pub fn united(exact: &exact::Body) -> Result<exact::Body> {
    let mut shapes = Shapes::default();
    let body = faces::body(&mut shapes, exact)?;
    self::exact(&shapes, &body)
}

/// For a spline surface that shrinks to a point at both ends the parameter that leads from one to the other, and its middle.
fn between_tips(surface: &Surface) -> Option<(usize, f64)> {
    if !matches!(surface, Surface::Spline(_)) {
        return None;
    }
    let tips = Chart::new(surface).tips;
    let pair = tips.windows(2).find(|pair| pair[0].axis == pair[1].axis)?;
    Some((pair[0].axis, (pair[0].at + pair[1].at) * 0.5))
}

/// The tip of a cone when it lies inside of the face. The edges do not say so.
fn tip_inside(surface: &Surface, triangles: &[u32], mesh: &Mesh, loops: &[Loop], whole: &exact::Body) -> Option<Vec3> {
    let Surface::Cone { frame, radius, half_angle } = surface else { return None };
    let tip = frame.origin - frame.z * (radius / half_angle.tan());
    let near = |p: Vec3| (p - tip).length() < 1e-5;
    let mut corners = triangles.iter().flat_map(|&t| mesh.triangles[t as usize]);
    let inside = corners.any(|corner| near(mesh.points[corner as usize]));
    let mut sides = loops.iter().flat_map(|border| if let Loop::Edges(sides) = border { &sides[..] } else { &[] });
    let on_border = sides.any(|side| {
        let edge = &whole.edges[side.edge as usize];
        [edge.start, edge.end].iter().any(|&corner| near(whole.corners[corner as usize]))
    });
    (inside && !on_border).then_some(tip)
}

/// The faces that hang together by their edges.
fn shells(body: &exact::Body) -> Vec<Shell> {
    let mut group: Vec<u32> = (0..body.faces.len() as u32).collect();
    let root = |group: &[u32], mut face: u32| {
        while group[face as usize] != face {
            face = group[face as usize];
        }
        face
    };
    let mut first = vec![u32::MAX; body.edges.len()];
    let mut walks = vec![0i32; body.edges.len()];
    for (number, face) in body.faces.iter().enumerate() {
        for border in &face.loops {
            let Loop::Edges(sides) = border else { continue };
            for side in sides {
                walks[side.edge as usize] += if side.forward { 1 } else { -1 };
                let known = &mut first[side.edge as usize];
                if *known == u32::MAX {
                    *known = number as u32;
                }
                let (one, two) = (root(&group, *known), root(&group, number as u32));
                group[one.max(two) as usize] = one.min(two);
            }
        }
    }
    let mut shells: Vec<(u32, Shell)> = Vec::new();
    for face in 0..body.faces.len() as u32 {
        let own = root(&group, face);
        match shells.iter_mut().find(|(first, _)| *first == own) {
            Some((_, shell)) => shell.faces.push(face),
            None => shells.push((own, Shell { closed: true, faces: vec![face] })),
        }
    }
    for (own, shell) in &mut shells {
        let open = (0..walks.len()).any(|e| walks[e] != 0 && first[e] != u32::MAX && root(&group, first[e]) == *own);
        shell.closed = !open;
    }
    shells.into_iter().map(|(_, shell)| shell).collect()
}
