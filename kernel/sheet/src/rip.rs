// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Rips: narrow gaps that open a thin-walled solid or a sheet, so that it can be unfolded.

use crate::flat::{Axes, NEAR, left, up};
use crate::part::{Sheet, way_of};
use body::{Body, Shapes, Topology, cut, topology};
use feature::{Extrude, extrude, sew};
use geom::{Curve, Frame, Surface};
use num::{Error, Result, Vec2, Vec3};

/// The plane of a flat face: its normal looks out of the body.
fn plane(shapes: &Shapes, topology: &Topology, face: u32) -> Result<Frame> {
    let own =
        topology.faces.get(face as usize).ok_or_else(|| Error::refused(format!("the body has no face {face}")))?;
    let Some(Surface::Plane { frame }) = shapes.surfaces.get(own.surface as usize) else {
        return Err(Error::refused("a rip needs flat walls"));
    };
    Ok(if own.reversed { Frame { y: -frame.y, z: -frame.z, ..*frame } } else { *frame })
}

fn sizes(thickness: f64, gap: f64) -> Result<()> {
    if thickness > NEAR && gap > NEAR && thickness.is_finite() && gap.is_finite() {
        Ok(())
    } else {
        Err(Error::refused("a rip needs a wall with a thickness, and a gap"))
    }
}

/// Opens a solid with walls of this thickness along a straight edge between two flat outer faces. The wall behind the face
/// `whole` stays as it is and goes on to the corner; the other wall ends `gap` before it.
///
/// `edge` is a place in the edges of [`body::topology`], `whole` the number of one of its two faces. Refused: an edge that is
/// curved, that points inwards, or whose faces are not flat.
pub fn rip_edge(shapes: &mut Shapes, body: &Body, edge: u32, whole: u32, thickness: f64, gap: f64) -> Result<Body> {
    sizes(thickness, gap)?;
    let own = topology(shapes, body)?;
    let Some(edge) = own.edges.get(edge as usize) else { return Err(Error::refused("the body has no such edge")) };
    let Curve::Line { .. } = edge.curve.curve else {
        return Err(Error::refused("a rip along an edge that is not straight"));
    };
    let other = match edge.faces[..] {
        [a, b] if a == whole => b,
        [a, b] if b == whole => a,
        _ => return Err(Error::refused("the face that stays whole does not border the edge")),
    };
    let (one, two) = (plane(shapes, &own, whole)?.z, plane(shapes, &own, other)?.z);
    let (from, to) = (edge.curve.start_point(), edge.curve.end_point());
    let along = (to - from).unit().ok_or_else(|| Error::broken("an edge without a length"))?;
    // From the edge into the face of the wall that is cut
    let into = (two * one.dot(two) - one).unit().ok_or_else(|| Error::refused("the two walls lie in one plane"))?;
    let sine = -one.dot(into);
    // Walls that meet at an edge that points outwards lie behind both faces
    let middle = own.faces[other as usize].centre;
    if (middle - from).dot(one) > -NEAR || sine < 1e-6 {
        return Err(Error::refused("a rip follows an edge that points outwards"));
    }
    let place = |deep: f64, below: f64| into * ((deep - below * one.dot(two)) / sine) - two * below;
    // A little beyond the outer face, and exactly to the inner one
    let high = -thickness;
    let corners = [(thickness, high), (thickness, thickness), (thickness + gap, thickness), (thickness + gap, high)]
        .map(|(deep, below)| place(deep, below));
    let tool = prism(shapes, corners.map(|p| from + p), to - from, along)?;
    changed(shapes, body, &tool)
}

/// A solid with walls of this thickness without the wall behind one of its flat outer faces. The walls beside it stay whole,
/// with their corners.
///
/// Refused: a face behind which no inner face lies at this distance.
pub fn rip_face(shapes: &mut Shapes, body: &Body, face: u32, thickness: f64) -> Result<Body> {
    sizes(thickness, thickness)?;
    let own = topology(shapes, body)?;
    let outer = plane(shapes, &own, face)?;
    let mut tools = Vec::new();
    for (number, other) in (0..).zip(&own.faces) {
        let Some(Surface::Plane { .. }) = shapes.surfaces.get(other.surface as usize) else { continue };
        let inner = plane(shapes, &own, number)?;
        let p = outer.local(inner.origin);
        if inner.z.dot(outer.z) > -1.0 + 1e-9 || (p.z + thickness).abs() > 1e-4 {
            continue;
        }
        // Only what lies behind this face and not behind another one in its plane
        let (place, area) = sketch::area_of_face(shapes, &own, number)?;
        let borders = to_rims(shapes, &own, number, &place, &area.borders, face, thickness)?;
        let tool = Extrude { place, borders: &borders, start: 0.0, end: -thickness, taper: [0.0; 2], solid: true };
        let tool = extrude(shapes, &tool)?;
        let (own_place, behind) = sketch::area_of_face(shapes, &own, face)?;
        let whole = Extrude {
            place: own_place,
            borders: &behind.borders,
            start: 0.0,
            end: -thickness,
            taper: [0.0; 2],
            solid: true,
        };
        let whole = extrude(shapes, &whole)?;
        let shared = body::intersect(shapes, &tool, &whole)?;
        if !shared.mesh.triangles.is_empty() {
            tools.push(tool);
        }
    }
    if tools.is_empty() {
        return Err(Error::refused(format!("no inner face lies {thickness} mm behind the face")));
    }
    let left = cut(shapes, body, &tools.iter().collect::<Vec<_>>())?;
    if left.mesh.triangles.is_empty() {
        return Err(Error::refused("nothing would be left of the body"));
    }
    Ok(left)
}

/// The borders of an inner face, moved on where a rim that is not square to the wall leads from there to the outer face: the
/// wall ends in a wedge there, which has to go, too.
fn to_rims(
    shapes: &Shapes,
    own: &Topology,
    inner: u32,
    place: &Frame,
    borders: &[area2d::Border],
    outer: u32,
    thickness: f64,
) -> Result<Vec<area2d::Border>> {
    let borders_outer = |face: u32| {
        let edges = own.faces[face as usize].loops.iter().flat_map(|ring| &ring.edges);
        edges.into_iter().any(|(edge, _)| own.edges[*edge as usize].faces.contains(&outer))
    };
    let mut bands = Vec::new();
    for border in borders {
        let count = border.len();
        for (i, (edge, piece)) in border.iter().enumerate() {
            let Some(rim) = own.edges[*edge as usize].faces.iter().copied().find(|face| *face != inner) else {
                continue;
            };
            let Some(Surface::Plane { .. }) = shapes.surfaces.get(own.faces[rim as usize].surface as usize) else {
                continue;
            };
            let leaning = plane(shapes, own, rim)?.z.dot(place.z);
            let Some((way, _)) = way_of(piece) else { continue };
            if leaning.abs() < 1e-9 || leaning.abs() > 1.0 - 1e-9 || !borders_outer(rim) {
                continue;
            }
            // The neighbours are followed past the rim, so that the walls beside stay whole
            let past = thickness * (leaning.abs() / (1.0 - leaning * leaning).sqrt() + 0.1);
            let out = -left(way);
            let on = |near: &geom::Segment, sign: f64| {
                let along = way_of(near).map_or(out, |(way, _)| way * sign);
                let speed = along.dot(out);
                if speed > 0.1 { along * (past / speed) } else { out * past }
            };
            let (before, after) = (&border[(i + count - 1) % count].1, &border[(i + 1) % count].1);
            let (a, b) = (crate::flat::down(piece.start_point()), crate::flat::down(piece.end_point()));
            bands.push(crate::flat::polygon(&[a, a + on(before, 1.0), b + on(after, -1.0), b])?);
        }
    }
    if bands.is_empty() {
        return Ok(borders.to_vec());
    }
    Ok(crate::flat::more(&[borders.to_vec()], &bands)?.into_iter().flatten().collect())
}

/// A slit of the width `gap` in the wall behind a flat outer face, between two points of it. A slit that ends in a border of
/// the face goes right through it, also when it comes there aslant.
pub fn rip_between(
    shapes: &mut Shapes,
    body: &Body,
    face: u32,
    ends: [Vec3; 2],
    thickness: f64,
    gap: f64,
) -> Result<Body> {
    sizes(thickness, gap)?;
    let own = topology(shapes, body)?;
    let frame = plane(shapes, &own, face)?;
    if ends.iter().any(|p| !(frame.local(*p).z.abs() < 1e-3)) {
        return Err(Error::refused("a rip between two points needs points on the face"));
    }
    let [a, b] = ends.map(|p| {
        let q = frame.local(p);
        frame.point(Vec3::new(q.x, q.y, 0.0))
    });
    let along = (b - a).unit().filter(|_| (b - a).length() > NEAR);
    let along = along.ok_or_else(|| Error::refused("a rip between two points at one place"))?;
    let across = frame.z.cross(along);
    // Where the slit comes aslant to a border, one of its sides has further to go
    let more = |end: Vec3| {
        let mut by: f64 = 0.0;
        for (number, _) in own.faces[face as usize].loops.iter().flat_map(|ring| &ring.edges) {
            let curve = &own.edges[*number as usize].curve;
            let t = curve.nearest(end);
            if (curve.curve.point(t) - end).length() < 1e-4
                && let Some(way) = curve.curve.tangent(t)
            {
                let sine = way.dot(across).abs().max(1e-3);
                let sine = way.dot(across).abs().min(sine);
                by = by.max(if sine > 0.05 { gap / 2.0 * (1.0 - sine * sine).max(0.0).sqrt() / sine } else { 0.0 });
            }
        }
        by
    };
    let (a, b) = (a - along * more(a), b + along * more(b));
    let half = across * (gap / 2.0);
    let (high, deep) = (frame.z * thickness, frame.z * -thickness);
    let corners = [a - half + high, a - half + deep, a + half + deep, a + half + high];
    let tool = prism(shapes, corners, b - a, along)?;
    changed(shapes, body, &tool)
}

impl Sheet {
    /// A slit of this width in the flat pattern between two points, square through the sheet. One that ends in a straight side
    /// of the outline goes right through it. Refused when the sheet would fall into pieces.
    pub fn rip(&self, from: Vec2, to: Vec2, gap: f64) -> Result<Sheet> {
        sizes(self.rule.thickness, gap)?;
        let axes = Axes::new(from, to - from)?;
        let mut beyond = [0.0f64; 2];
        for (_, areas) in self.parts() {
            for (_, piece) in areas.iter().flatten().flatten() {
                let Some((way, _)) = way_of(piece) else { continue };
                for (by, end) in beyond.iter_mut().zip([from, to]) {
                    let at = piece.curve.point(piece.nearest(up(end)));
                    let sine = way.dot(left(axes.along)).abs();
                    if (at - up(end)).length() < 1e-4 && sine > 0.05 {
                        *by = by.max(gap / 2.0 * (1.0 - sine * sine).max(0.0).sqrt() / sine);
                    }
                }
            }
        }
        let length = (to - from).length();
        self.cut(&[axes.rectangle([-beyond[0], length + beyond[1]], [-gap / 2.0, gap / 2.0])?])
    }
}

/// A body with four sides between two ends.
fn prism(shapes: &mut Shapes, corners: [Vec3; 4], way: Vec3, along: Vec3) -> Result<Body> {
    let normal = (corners[1] - corners[0]).cross(corners[2] - corners[0]);
    let low = if normal.dot(along) > 0.0 { corners } else { [corners[3], corners[2], corners[1], corners[0]] };
    let high = low.map(|p| p + way);
    let mut faces = vec![vec![vec![low[3], low[2], low[1], low[0]]], vec![high.to_vec()]];
    for i in 0..4 {
        let j = (i + 1) % 4;
        faces.push(vec![vec![low[i], low[j], high[j], high[i]]]);
    }
    sew(shapes, &faces)
}

fn changed(shapes: &Shapes, body: &Body, tool: &Body) -> Result<Body> {
    if !body.solid {
        return Err(Error::refused("a rip needs a solid"));
    }
    let new = cut(shapes, body, &[tool])?;
    if new.mesh.triangles.is_empty() {
        return Err(Error::refused("nothing would be left of the body"));
    }
    Ok(new)
}
