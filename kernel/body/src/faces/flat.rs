// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Flat faces of a sewn solid that almost fit: planes and lines are laid through common corners.
//!
//! Faces that only end a little beside their corners lie in the right planes, and these meet in one point. Six loose
//! triangles around a corner, each a little beside its place, have six planes without a common point. A file of such a body
//! would have edges beside their faces.

use crate::exact::{Body, Face, Loop};
use geom::{Curve, Frame, Segment, Surface};
use num::Vec3;

/// Corners and planes this close fit already, in millimetres.
const FITS: f64 = 1e-9;
/// So often a corner moves from plane to plane.
const ROUNDS: usize = 2000;

/// Moves each corner to the point in which the planes of all its faces meet. Where there is none within `limit`, only the
/// planes of the faces with more than three edges count, and the triangles between straight edges get the plane of their
/// corners. The edges are laid from corner to corner. Faces and edges at a curved face or a bent edge stay as they are.
pub fn settle(body: &mut Body, limit: f64) {
    let straight = |edge: u32| matches!(body.edges[edge as usize].curve.curve, Curve::Line { .. });
    let sides = |face: &Face| -> Vec<u32> {
        let edges = |border: &Loop| match border {
            Loop::Edges(sides) => sides.iter().map(|side| side.edge).collect(),
            Loop::Corner(_) => Vec::new(),
        };
        face.loops.iter().flat_map(edges).collect()
    };
    // The edges of each face that has a plane and only straight edges
    let flat: Vec<Option<Vec<u32>>> = body
        .faces
        .iter()
        .map(|face| {
            let edges = sides(face);
            (matches!(face.surface, Surface::Plane { .. }) && edges.iter().all(|edge| straight(*edge))).then_some(edges)
        })
        .collect();
    let mut is_free = vec![true; body.corners.len()];
    // The planes at each corner, and whether their faces have more than three edges
    let mut planes: Vec<Vec<(Frame, bool)>> = vec![Vec::new(); body.corners.len()];
    for (face, flat) in body.faces.iter().zip(&flat) {
        for edge in sides(face) {
            let edge = &body.edges[edge as usize];
            for corner in [edge.start, edge.end].map(|corner| corner as usize) {
                match (flat, &face.surface) {
                    (Some(edges), Surface::Plane { frame }) => planes[corner].push((*frame, edges.len() > 3)),
                    (Some(_), _) => {}
                    (None, _) => is_free[corner] = false,
                }
            }
        }
    }
    let off = |frame: &Frame, p: Vec3| frame.local(p).z;
    // The point closest to a place in which planes meet
    let common = |planes: &[Frame], from: Vec3| {
        let mut p = from;
        for _ in 0..ROUNDS {
            if planes.iter().all(|plane| off(plane, p).abs() < FITS) {
                return Some(p);
            }
            p = planes.iter().fold(p, |p, plane| p - plane.z * off(plane, p));
        }
        None
    };
    for (corner, planes) in planes.iter().enumerate().filter(|(corner, _)| is_free[*corner]) {
        let from = body.corners[corner];
        let all: Vec<Frame> = planes.iter().map(|(plane, _)| *plane).collect();
        let large: Vec<Frame> = planes.iter().filter(|(_, is_large)| *is_large).map(|(plane, _)| *plane).collect();
        let found = common(&all, from).filter(|p| (*p - from).length() <= limit).or_else(|| common(&large, from));
        body.corners[corner] = found.unwrap_or(from);
    }
    let corners = &body.corners;
    for (face, flat) in body.faces.iter_mut().zip(&flat) {
        let (Some(edges), Surface::Plane { frame }) = (flat, &face.surface) else { continue };
        let mut own: Vec<usize> = edges
            .iter()
            .flat_map(|edge| [body.edges[*edge as usize].start as usize, body.edges[*edge as usize].end as usize])
            .collect();
        own.sort_unstable();
        own.dedup();
        let [a, b, c] = own[..] else { continue };
        let ends = [a, b, c].map(|corner| corners[corner]);
        if [a, b, c].iter().any(|corner| !is_free[*corner]) || ends.iter().all(|p| off(frame, *p).abs() < FITS) {
            continue;
        }
        let normal = (ends[1] - ends[0]).cross(ends[2] - ends[0]);
        let normal = if normal.dot(frame.z) < 0.0 { -normal } else { normal };
        if let Some(frame) = Frame::around(ends[0], normal) {
            face.surface = Surface::Plane { frame };
        }
    }
    for edge in &mut body.edges {
        let ends = [edge.start as usize, edge.end as usize];
        let [from, to] = ends.map(|corner| corners[corner]);
        let far = (edge.curve.start_point() - from).length().max((edge.curve.end_point() - to).length());
        if far < FITS || ends.iter().any(|corner| !is_free[*corner]) || !matches!(edge.curve.curve, Curve::Line { .. })
        {
            continue;
        }
        if let Some(direction) = (to - from).unit() {
            edge.curve =
                Segment { curve: Curve::Line { origin: from, direction }, start: 0.0, end: (to - from).length() };
        }
    }
    let far = |corner: u32, p: Vec3| (corners[corner as usize] - p).length();
    let gaps = body
        .edges
        .iter()
        .map(|edge| far(edge.start, edge.curve.start_point()).max(far(edge.end, edge.curve.end_point())));
    body.gap = gaps.fold(0.0, f64::max);
}
