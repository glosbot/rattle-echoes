// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Splits a solid along an open mesh.
//!
//! The solid keeps its whole surface and gets both sides of every part of the sheet that lies inside of it. Where the
//! sheet goes through the skin, the skin gets an edge. So the parts hang together only along those edges, and `part`
//! takes them apart there.

use super::check::{Fault, Size};
use super::decide::distance_to_triangle;
use super::meet::Meeting;
use super::part::{pieces, separate};
use super::patch::{BEHIND, FRONT, Keep, assemble};
use super::shape::{NONE, normal};
use super::{TOLERANCE, add};
use crate::Mesh;
use geom::Surface;
use num::Vec3;

/// What a sheet does to a solid.
pub enum Split {
    /// The sheet ends inside of the solid, here for example.
    Ends(Vec3),
    /// The parts behind the sheet and the parts in front of it, each as one mesh. The sheet looks to the front.
    Sides([Mesh; 2]),
}

/// Splits a solid. The border of the sheet has to be outside of the solid or in its surface.
///
/// A part that touches both sides of the sheet counts for the side of which it has more, and one that does not touch it
/// for the side of the nearest triangle. A sheet that only touches the solid leaves it whole, on one side.
pub fn split(surfaces: &[Surface], body: &Mesh, sheet: &Mesh) -> Result<Split, Fault> {
    let fault = |reason: String| Fault { operation: "split", reason, bodies: vec![body.clone(), sheet.clone()] };
    // The solid shrinks where the two only touch, so that a sheet in its surface or along an edge changes nothing.
    let meeting = Meeting::new(body, sheet, -1.0, TOLERANCE).map_err(fault)?;
    if let Some(edge) = meeting.shapes[0].edges.border() {
        return Err(fault(format!("the body is open between point {} and point {}", edge.ends[0], edge.ends[1])));
    }
    if let Some(end) = end_inside(&meeting) {
        return Ok(Split::Ends(end));
    }
    let whole = Keep { base: 1, per_depth: 0, doubled: false };
    let wall = Keep { base: 0, per_depth: 1, doubled: true };
    let result = separate(assemble(&meeting, [whole, wall], surfaces, TOLERANCE), None).map_err(fault)?;
    result.check().map_err(fault)?;
    let mut sides = [Mesh::default(), Mesh::default()];
    let mut volume = 0.0;
    for mut part in pieces(&result).map_err(|error| fault(error.text))? {
        let own = Size::of(&part).volume;
        if own <= 0.0 {
            return Err(fault(format!("a part has the volume {own}")));
        }
        volume += own;
        let front = in_front(&part, sheet);
        for surface in &mut part.surfaces {
            *surface &= !(BEHIND | FRONT);
        }
        add(&mut sides[front as usize], &part);
    }
    let (size, area) = (Size::of(body), Size::of(sheet).area);
    let slack = 8.0 * TOLERANCE * (size.area + area) + 1e-12 * size.volume.abs();
    if (volume - size.volume).abs() > slack {
        return Err(fault(format!("the parts have the volume {volume} together, not {}", size.volume)));
    }
    Ok(Split::Sides(sides))
}

/// A point of the sheet's border that lies inside of the first body.
fn end_inside(meeting: &Meeting) -> Option<Vec3> {
    let (sheet, hits) = (&meeting.shapes[1], &meeting.hits[1]);
    for (i, edge) in sheet.edges.edges.iter().enumerate().filter(|(_, edge)| edge.triangles[1] == NONE) {
        let mut from = sheet.mesh.points[edge.ends[0] as usize];
        let mut depth = meeting.inside[1][edge.ends[0] as usize];
        let first = hits.partition_point(|hit| (hit.edge as usize) < i);
        for hit in hits[first..].iter().take_while(|hit| hit.edge as usize == i) {
            let to = meeting.point(hit.point);
            if depth != 0 && (to - from).length() > 2.0 * TOLERANCE {
                return Some((from + to) / 2.0);
            }
            (from, depth) = (to, depth + hit.count);
        }
        let to = sheet.mesh.points[edge.ends[1] as usize];
        if depth != 0 && (to - from).length() > 2.0 * TOLERANCE {
            return Some((from + to) / 2.0);
        }
    }
    None
}

fn in_front(part: &Mesh, sheet: &Mesh) -> bool {
    let corners = |mesh: &Mesh, t: usize| mesh.triangles[t].map(|i| mesh.points[i as usize]);
    let mut area = [0.0; 2];
    for (i, &surface) in part.surfaces.iter().enumerate() {
        let [a, b, c] = corners(part, i);
        let own = (b - a).cross(c - a).length();
        area[0] += if surface & BEHIND != 0 { own } else { 0.0 };
        area[1] += if surface & FRONT != 0 { own } else { 0.0 };
    }
    if area != [0.0; 2] {
        return area[1] > area[0];
    }
    // The point of the part that is farthest from the sheet says most clearly on which side it lies.
    let mut far = (-1.0, false);
    for &p in &part.points {
        let mut near = (f64::INFINITY, 0.0);
        for i in 0..sheet.triangles.len() {
            let t = corners(sheet, i);
            let distance = distance_to_triangle(p, &t);
            // At an edge of the sheet, the triangle that sees the point under the steeper angle knows the side.
            let height = normal(&t).dot(p - t[0]);
            if distance < near.0 - TOLERANCE || distance < near.0 + TOLERANCE && height.abs() > f64::abs(near.1) {
                near = (distance.min(near.0), height);
            }
        }
        if near.0 > far.0 && near.0.is_finite() {
            far = (near.0, near.1 > 0.0);
        }
    }
    far.1
}
