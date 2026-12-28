// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Chamfers and fillets that Fusion refuses, whatever our kernel can do.

use crate::{Error, Result};
use ::body::{Loop, Shapes, Topology};
use design::Session;
use feature::{Bevel, BevelSize, Radius, Rounding};
use geom::{Curve, DISTANCE, Finder, Segment, Surface};
use num::Vec3;
use std::collections::BTreeMap;

/// Refuses bevels that need more of a flat face than there is between two of its borders, such as a hole and the outer edge
/// beside it: one bevel that is wider than the face there, or two that are together wider. Between two round holes the second
/// is allowed, and the report says so.
///
/// From files and pictures of Fusion, not measured. A mesh shows that a bevel of 0.6 mm was not made on a ring 0.4 mm wide, and
/// two older ones that it was made when the ring was wider. Pictures show two chamfers of 46 edges each that were not made; there
/// two bevels need 0.8 mm of 0.6 mm: README, "What is not certain". Between round holes Fusion made two bevels that need 3 mm of
/// 2.5 mm, if it chose the edges of the holes at all. Chosen, without a file of Fusion: a bevel that just reaches the other
/// border is made, one that reaches over it in one place only is refused, and only equal distances are looked at.
pub(crate) fn check(session: &mut Session, topology: &Topology, bevels: &[Bevel]) -> Result<()> {
    let mut sizes: BTreeMap<u32, f64> = BTreeMap::new();
    for bevel in bevels {
        if let BevelSize::Equal(size) = bevel.size {
            sizes.extend(bevel.edges.iter().map(|edge| (*edge, size)));
        }
    }
    let mut between_round_holes = false;
    for face in &topology.faces {
        let Surface::Plane { frame } = &session.shapes.surfaces[face.surface as usize] else { continue };
        let is_bevelled = |border: &Loop| border.edges.iter().any(|(edge, _)| sizes.contains_key(edge));
        if face.loops.len() < 2 || !face.loops.iter().any(is_bevelled) {
            continue;
        }
        let outwards = if face.reversed { -frame.z } else { frame.z };
        let mut borders = Vec::new();
        for border in &face.loops {
            borders.push(Border::new(border, topology, outwards, &sizes)?);
        }
        for (at, border) in borders.iter().enumerate() {
            for other in &borders[at + 1..] {
                if meet(&border.bevels, &other.bare) || meet(&border.bare, &other.bevels) {
                    return Err(too_wide());
                }
                if meet(&border.bevels, &other.bevels) {
                    if !(border.is_round_hole && other.is_round_hole) {
                        return Err(too_wide());
                    }
                    between_round_holes = true;
                }
            }
        }
    }
    if between_round_holes {
        session.report.assume("two bevels that are together wider than the face between two round holes are made");
    }
    Ok(())
}

fn too_wide() -> Error {
    Error::refused("the bevels on a flat face are wider than the face between two of its borders")
}

/// Refuses roundings where that of an outer edge of a flat face reaches an inner edge on another border of the face, and both
/// are rounded in this step. An example is a post that stands closer to the edge of a block than the radius.
///
/// Assumed, from one log of Fusion and not measured: README, "What is not certain". Chosen, without a file of Fusion: a rounding
/// that just reaches the inner edge is made, one that reaches it in one place only is refused, and two roundings that only meet
/// each other are left to the kernel. The face beside an edge is looked at in the middle of each straight piece.
pub(crate) fn check_roundings(session: &mut Session, topology: &Topology, roundings: &[Rounding]) -> Result<()> {
    let mut sizes: BTreeMap<u32, f64> = BTreeMap::new();
    for rounding in roundings {
        if let Radius::Constant(radius) = rounding.radius {
            sizes.extend(rounding.edges.iter().map(|edge| (*edge, radius)));
        }
    }
    let mut slopes = Slopes { shapes: &session.shapes, topology, finders: BTreeMap::new() };
    for (number, face) in (0..).zip(&topology.faces) {
        let Surface::Plane { frame } = &session.shapes.surfaces[face.surface as usize] else { continue };
        if face.loops.len() < 2 {
            continue;
        }
        let outwards = if face.reversed { -frame.z } else { frame.z };
        let mut borders = Vec::new();
        for border in &face.loops {
            let (mut taken, mut inner) = (Vec::new(), Vec::new());
            for (edge, backwards) in &border.edges {
                let Some(radius) = sizes.get(edge) else { continue };
                let known = &topology.edges[*edge as usize];
                let Some(beside) = known.faces.iter().find(|face| **face != number) else { continue };
                let curve = if *backwards { known.curve.reversed() } else { known.curve.clone() };
                for ends in points(&curve)?.windows(2) {
                    let reach = radius * slopes.at(*beside, outwards, ends)?;
                    let (strips, size) = if reach > 0.0 { (&mut taken, reach) } else { (&mut inner, 0.0) };
                    strips.extend(Strip::new(ends, outwards, size));
                }
            }
            borders.push((taken, inner));
        }
        for (at, (taken, _)) in borders.iter().enumerate() {
            if borders.iter().enumerate().any(|(other, (_, inner))| other != at && meet(taken, inner)) {
                session.report.assume(
                    "a step that rounds an outer and an inner edge of a flat face is refused where the first rounding \
                     reaches the inner edge; from one log of Fusion",
                );
                return Err(Error::refused(
                    "the rounding of an outer edge of a flat face reaches an inner edge that is rounded in the same step",
                ));
            }
        }
    }
    Ok(())
}

/// The slopes of the faces beside a flat one. An edge can have thousands of straight pieces, so the search on a spline surface
/// is prepared once.
struct Slopes<'a> {
    shapes: &'a Shapes,
    topology: &'a Topology,
    finders: BTreeMap<u32, Finder<'a>>,
}

impl Slopes<'_> {
    /// How far a rounding of radius 1 reaches into the flat face, at the middle of a straight piece of its edge. Less than 0
    /// at an inner edge.
    fn at(&mut self, beside: u32, outwards: Vec3, ends: &[Vec3]) -> Result<f64> {
        let Some(along) = (ends[1] - ends[0]).unit() else { return Ok(0.0) };
        let face = &self.topology.faces[beside as usize];
        let surface = &self.shapes.surfaces[face.surface as usize];
        let middle = (ends[0] + ends[1]) * 0.5;
        let foot = match surface {
            Surface::Spline(net) => self.finders.entry(face.surface).or_insert_with(|| net.finder()).nearest(middle),
            _ => surface.nearest(middle),
        };
        let normal = surface.normal(foot.u, foot.v).ok_or_else(|| Error::broken("a face has no direction"))?;
        let out = if face.reversed { -normal } else { normal };
        // The tangent of half the angle by which the body turns at the edge.
        Ok(along.dot(outwards.cross(out)) / (1.0 + outwards.dot(out)))
    }
}

/// One border of a flat face, cut into straight pieces.
struct Border {
    /// What the bevels take of the face; nothing for the edges without a bevel.
    bevels: Vec<Strip>,
    /// The edges themselves.
    bare: Vec<Strip>,
    is_round_hole: bool,
}

impl Border {
    fn new(border: &Loop, topology: &Topology, outwards: Vec3, sizes: &BTreeMap<u32, f64>) -> Result<Border> {
        let (mut bevels, mut bare) = (Vec::new(), Vec::new());
        for (edge, backwards) in &border.edges {
            let curve = &topology.edges[*edge as usize].curve;
            let curve = if *backwards { curve.reversed() } else { curve.clone() };
            if let Some(size) = sizes.get(edge) {
                bevels.extend(along(&curve, outwards, *size)?);
            }
            bare.extend(along(&curve, outwards, 0.0)?);
        }
        let is_circle = |edge: &u32| matches!(topology.edges[*edge as usize].curve.curve, Curve::Circle { .. });
        let is_round_hole = !border.outer && matches!(&border.edges[..], [(edge, _)] if is_circle(edge));
        Ok(Border { bevels, bare, is_round_hole })
    }
}

fn meet(strips: &[Strip], others: &[Strip]) -> bool {
    strips.iter().any(|strip| others.iter().any(|other| strip.overlaps(other)))
}

/// What a bevel takes of a flat face along one straight piece of its edge: a rectangle. With a size of 0, the piece alone.
struct Strip {
    corners: [Vec3; 4],
    /// Along the edge, and from the edge into the face.
    sides: [Vec3; 2],
}

fn points(edge: &Segment) -> Result<Vec<Vec3>> {
    Ok(edge.facets(DISTANCE, &[])?.iter().map(|at| edge.curve.point(*at)).collect())
}

fn along(edge: &Segment, outwards: Vec3, size: f64) -> Result<Vec<Strip>> {
    Ok(points(edge)?.windows(2).filter_map(|ends| Strip::new(ends, outwards, size)).collect())
}

impl Strip {
    /// The face lies on the left of the edge, seen from outside.
    fn new(ends: &[Vec3], outwards: Vec3, size: f64) -> Option<Strip> {
        let along = (ends[1] - ends[0]).unit()?;
        let inwards = outwards.cross(along);
        let depth = inwards * size;
        Some(Strip { corners: [ends[0], ends[1], ends[1] + depth, ends[0] + depth], sides: [along, inwards] })
    }

    /// Two rectangles in one plane are apart when they are apart along a side of one of them. Both can lie beside a round edge
    /// by the accuracy of its straight pieces, so an overlap as small as that does not count.
    fn overlaps(&self, other: &Strip) -> bool {
        self.sides.iter().chain(&other.sides).all(|side| {
            let reach = |strip: &Strip| {
                let places = strip.corners.map(|corner| corner.dot(*side));
                (places.into_iter().fold(f64::MAX, f64::min), places.into_iter().fold(f64::MIN, f64::max))
            };
            let ((low, high), (other_low, other_high)) = (reach(self), reach(other));
            high - other_low > 2.0 * DISTANCE && other_high - low > 2.0 * DISTANCE
        })
    }
}
