// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What lies behind a body as one looks along a direction. An extrusion that ends at bodies does not go on there, also
//! where it could get around them.

use crate::checks::missing;
use crate::extrude::{Extrude, extrude, straight};
use crate::outline::SAME;
use crate::split::{Knife, split};
use body::{Body, Shapes, Topology, topology};
use geom::{Curve, Frame, Segment, Surface};
use num::{Error, Result, Vec3};
use sketch::Border;
use std::sync::Arc;

/// Faces that turn away from the direction by less than this, as a sine, count as parallel to it.
const FLAT: f64 = 1e-6;

/// How a triangle of a body looks along a direction: 1 where it looks the same way.
pub(crate) fn facing(body: &Body, triangle: usize, way: Vec3) -> f64 {
    let [a, b, c] = body.mesh.triangles[triangle].map(|i| body.mesh.points[i as usize]);
    (b - a).cross(c - a).unit().map_or(0.0, |normal| normal.dot(way))
}

/// Straight bodies between the heights `from` and `to` along the direction. Together they hold every line along it that
/// leaves the tool. In each of them the tool lies right across, so what is behind it hangs together with nothing before.
pub(crate) fn columns(shapes: &mut Shapes, tool: &Body, way: Vec3, [from, to]: [f64; 2]) -> Result<Vec<Body>> {
    let place = Frame::new(Vec3::ZERO, way, if way.x.abs() < 0.9 { Vec3::X } else { Vec3::Y })
        .ok_or_else(|| Error::broken("a direction without a length"))?;
    let mut result = Vec::new();
    let mut waiting = vec![(tool.clone(), 0)];
    while let Some((body, depth)) = waiting.pop() {
        let parts = topology(shapes, &body)?;
        let looks: Vec<[bool; 2]> = parts
            .faces
            .iter()
            .map(|face| {
                let looks = face.triangles.iter().map(|t| facing(&body, *t as usize, way));
                looks.fold([false; 2], |[back, front], x| [back || x > FLAT, front || x < -FLAT])
            })
            .collect();
        // A face that looks to both sides is cut where it turns
        if let Some(face) = looks.iter().position(|looks| *looks == [true; 2]) {
            let surface = &shapes.surfaces[parts.faces[face].surface as usize];
            let plane = turning(surface, way).ok_or_else(|| missing("an extrusion around a body with such a face"))?;
            let halves = split(shapes, &body, Knife::Plane(&plane))?;
            if halves.len() < 2 || depth > 8 {
                return Err(missing("an extrusion around a body whose face turns away so little"));
            }
            waiting.extend(halves.into_iter().map(|half| (half, depth + 1)));
            continue;
        }
        for (face, _) in looks.iter().enumerate().filter(|(_, looks)| looks[0]) {
            let borders = borders(&parts, face, &place)?;
            let step = Extrude { place, borders: &borders, start: from, end: to, taper: [0.0; 2], solid: true };
            result.push(extrude(shapes, &step)?);
        }
    }
    Ok(result)
}

/// The plane through the places where a round surface looks neither along the direction nor against it.
fn turning(surface: &Surface, way: Vec3) -> Option<Frame> {
    let aside = |axis: Vec3| (way - axis * way.dot(axis)).unit();
    let (origin, normal) = match surface {
        Surface::Sphere { frame, .. } => (frame.origin, way),
        Surface::Cylinder { frame, .. } => (frame.origin, aside(frame.z)?),
        Surface::Cone { frame, radius, half_angle } => {
            // Through the tip and the two lines on the cone whose normals are square to the direction
            let (out, slope) = (aside(frame.z)?, half_angle.tan());
            let turned = slope * way.dot(frame.z) / way.dot(out);
            let line = frame.z + out * (slope * turned);
            (frame.origin - frame.z * (radius / slope), frame.z.cross(out).cross(line))
        }
        _ => return None,
    };
    Frame::new(origin, normal, if normal.x.abs() < 0.9 * normal.length() { Vec3::X } else { Vec3::Y })
}

/// The borders of a face, as they look from behind.
fn borders(parts: &Topology, face: usize, place: &Frame) -> Result<Vec<Border>> {
    let flat = |p: Vec3| {
        let p = place.local(p);
        Vec3::new(p.x, p.y, 0.0)
    };
    let edge = |(number, reversed): &(u32, bool)| -> Result<(u32, Segment)> {
        let curve = &parts.edges[*number as usize].curve;
        let piece = match &curve.curve {
            Curve::Line { .. } => straight([flat(curve.start_point()), flat(curve.end_point())])?,
            Curve::Circle { frame, radius } if frame.z.cross(place.z).length() < 1e-9 => {
                let [x, y] = [frame.x, frame.y].map(|axis| flat(place.origin + axis));
                let frame = Frame { origin: flat(frame.origin), x, y, z: x.cross(y) };
                Segment { curve: Curve::Circle { frame, radius: *radius }, ..curve.clone() }
            }
            _ => {
                let mut spline = curve.to_spline();
                spline.points.iter_mut().for_each(|p| *p = flat(*p));
                let (start, end) = spline.domain();
                Segment { curve: Curve::Spline(Arc::new(spline)), start, end }
            }
        };
        Ok((*number, if *reversed { piece.reversed() } else { piece }))
    };
    let is_short = |(number, _): &&(u32, bool)| {
        let curve = &parts.edges[*number as usize].curve;
        matches!(curve.curve, Curve::Line { .. })
            && (flat(curve.end_point()) - flat(curve.start_point())).length() < SAME
    };
    let loops = parts.faces[face].loops.iter();
    loops.map(|border| border.edges.iter().filter(|e| !is_short(e)).map(edge).collect()).collect()
}
