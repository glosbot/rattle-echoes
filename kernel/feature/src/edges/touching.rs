// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Puts a corner of the body where an arc touches a line or another arc.
//!
//! Where two curves touch, a corner that is right to 1e-11 mm on both can lie 1e-5 mm away along them. A rounding ends
//! there square to its edge, so two roundings would end in planes with an angle between them, and a thin blade would
//! stay between their tools. The line through both centres, or the one from the centre square to the line, says exactly
//! where the corner has to be.

use super::corner::{Corners, Stop};
use super::path::Path;
use super::site::Site;
use body::{Body, Shapes, Topology, topology};
use geom::Curve;
use num::Vec3;

/// A corner that would move farther than this, in millimetres, belongs to curves that do not touch.
const FAR: f64 = 5e-5;
/// One that would move less stays, and so does the body.
const NEAR: f64 = 1e-8;
/// So near to the edge between two walls its points lie.
const BESIDE: f64 = 1e-7;

/// The body with all such corners moved, and its topology with the same numbers. `None` if no corner has to move.
///
/// The whole edge moves along which the walls beside both curves go on into each other; it has to be straight and square
/// to the curves. Its points stay on both walls, because these touch there.
pub(super) fn settled(
    shapes: &Shapes,
    body: &Body,
    parts: &Topology,
    sites: &[Site],
    corners: &Corners,
) -> Option<(Body, Topology)> {
    let mut moved = body.clone();
    let mut wanted = Vec::new();
    for joint in corners.joints.iter().filter(|joint| joint.stop == Stop::Square) {
        let [one, other] = joint.ends.map(|(number, end)| (&sites[number], end));
        let Some(corner) = one.0.corners.map(|pair| pair[one.1]) else { continue };
        let old = one.0.path.point(one.0.ends[one.1], one.0.at);
        let Some((by, axis)) = touching(old, [&one.0.path, &other.0.path]) else { continue };
        if !(NEAR..FAR).contains(&by.length()) {
            continue;
        }
        let upright = parts.edges.iter().find(|edge| {
            let straight = matches!(edge.curve.curve, Curve::Line { direction, .. }
                if direction.cross(axis).length() < 1e-9);
            straight && edge.corners.is_some_and(|pair| pair.contains(&corner))
        });
        let Some(edge) = upright else { continue };
        let ends = [edge.curve.start_point(), edge.curve.end_point()].map(|p| (p - old).dot(axis));
        wanted.push((corner, old + by));
        let range = ends[0].min(ends[1]) - BESIDE..ends[0].max(ends[1]) + BESIDE;
        for (point, first) in moved.mesh.points.iter_mut().zip(&body.mesh.points) {
            let off = *first - old;
            let high = off.dot(axis);
            if range.contains(&high) && (off - axis * high).length() < BESIDE {
                *point = *first + by;
            }
        }
    }
    if wanted.is_empty() {
        return None;
    }
    let found = topology(shapes, &moved).ok()?;
    let same = found.edges.len() == parts.edges.len()
        && found.edges.iter().zip(&parts.edges).all(|(new, old)| new.faces == old.faces && new.corners == old.corners);
    // The new corners have to be there, or this step would find them wrong once more, without end
    let settled = |(corner, place): &(u32, Vec3)| {
        found.edges.iter().all(|edge| {
            let places = [edge.curve.start_point(), edge.curve.end_point()];
            let off = |k: usize| (places[k] - *place).length();
            edge.corners.is_none_or(|pair| (0..2).all(|k| pair[k] != *corner || off(k) < NEAR / 10.0))
        })
    };
    (same && wanted.iter().all(settled)).then_some((moved, found))
}

/// How far a place has to move to lie where two paths touch, and the direction square to both. `None` for paths that
/// have no such place of their own.
fn touching(old: Vec3, paths: [&Path; 2]) -> Option<(Vec3, Vec3)> {
    let flat = |v: Vec3, axis: Vec3| v - axis * v.dot(axis);
    match paths {
        [Path::Line(line), Path::Circle(ring)] | [Path::Circle(ring), Path::Line(line)] => {
            // Square to the line from the centre
            let off = (ring.origin - old).dot(line.z);
            Some((line.z * off, ring.z))
        }
        [Path::Circle(one), Path::Circle(other)] if one.z.cross(other.z).length() < 1e-9 => {
            let way = flat(other.origin - one.origin, one.z).unit()?;
            let from = flat(old - one.origin, one.z);
            let side = if from.dot(way) < 0.0 { -way } else { way };
            Some((side * from.length() - from, one.z))
        }
        _ => None,
    }
}
