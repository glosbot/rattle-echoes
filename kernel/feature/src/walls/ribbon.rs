// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The surface of straight lines that start side by side on an edge.

use super::{LOOKS, SAME, at, missing};
use body::Edge;
use geom::{Curve, Ends, Frame, Segment, SplineSurface, Surface, Way};
use num::{Error, Result, Vec3};
use std::sync::Arc;

/// How far a ribbon made of splines may lie beside its lines, in millimetres.
const CLOSE: f64 = 1e-7;
/// The first and the largest number of parts into which an edge is divided for that.
const FIRST: usize = 8;
const MOST: usize = 2048;

/// Lines across an edge.
pub(super) struct Ribbon<'a> {
    pub edge: &'a Edge,
    /// The direction of the line that starts at a place of the edge, with the length 1.
    pub way: &'a dyn Fn(Vec3) -> Result<Vec3>,
    /// The part of the lines that is needed, in millimetres from the edge.
    pub low: f64,
    pub high: f64,
}

impl Ribbon<'_> {
    /// The place on the edge and the direction there, at a share of its length.
    fn at(&self, share: f64) -> Result<(Vec3, Vec3)> {
        let Segment { curve, start, end } = &self.edge.curve;
        let place = curve.point(start + (end - start) * share);
        Ok((place, (self.way)(place)?))
    }

    /// The surface: a plane, a cylinder or a cone where it is one. All `curves` have to lie on it.
    pub fn surface(&self, curves: &[&Segment]) -> Result<Surface> {
        for simple in [self.plane()?, self.round()?].into_iter().flatten() {
            if holds(&simple, curves) {
                return Ok(simple);
            }
        }
        let ruled = self.ruled()?;
        if holds(&ruled, curves) {
            return Ok(ruled);
        }
        Err(missing(&format!(
            "straight lines across an edge that is not smooth at its end, near {}",
            at(self.at(0.5)?.0)
        )))
    }

    fn plane(&self) -> Result<Option<Surface>> {
        let (from, line) = self.at(0.0)?;
        let [_, way, _] = self.edge.curve.curve.derivatives(self.edge.curve.start);
        Ok(Frame::new(from, line.cross(way), way).map(|frame| Surface::Plane { frame }))
    }

    /// Around the axis of an edge that is a circle.
    fn round(&self) -> Result<Option<Surface>> {
        let Curve::Circle { frame, radius } = &self.edge.curve.curve else { return Ok(None) };
        let (place, line) = self.at(0.0)?;
        let outwards = (place - frame.origin).unit().unwrap_or(frame.x);
        let (out, up) = (line.dot(outwards), line.dot(frame.z));
        if up.abs() < CLOSE {
            return Ok(None);
        }
        let slope = out / up;
        if slope.abs() < CLOSE {
            return Ok(Some(Surface::Cylinder { frame: *frame, radius: *radius }));
        }
        Ok(Some(Surface::Cone { frame: *frame, radius: *radius, half_angle: slope.atan() }))
    }

    /// Straight along the lines, a spline across them.
    fn ruled(&self) -> Result<Surface> {
        let Segment { curve, start, end } = &self.edge.curve;
        let closed = (curve.point(*start) - curve.point(*end)).length() < SAME;
        let mut parts = FIRST;
        while parts <= MOST {
            let mut points = Vec::with_capacity(2 * parts + 2);
            for i in 0..parts + usize::from(!closed) {
                let (place, line) = self.at(i as f64 / parts as f64)?;
                points.extend([place + line * self.low, place + line * self.high]);
            }
            let ends = if closed { Ends::Ring } else { Ends::Open };
            let across = Way::even(points.len() / 2, 0.0, 1.0, ends);
            let along = Way::even(2, 0.0, 1.0, Ends::Open);
            let surface = SplineSurface::through_grid(&points, &across, &along)
                .map_err(|why| Error::broken(format!("the straight lines across an edge: {why}")))?;
            let mut far = 0.0f64;
            for i in 0..parts {
                let share = (i as f64 + 0.5) / parts as f64;
                let (place, line) = self.at(share)?;
                for (side, v) in [(self.low, 0.0), (self.high, 1.0)] {
                    let place = place + line * side;
                    far = far.max((surface.point(surface.nearest_from(place, share, v).u, v) - place).length());
                }
            }
            if far < CLOSE {
                return Ok(Surface::Spline(Arc::new(surface)));
            }
            parts *= 2;
        }
        Err(missing(&format!("straight lines across an edge that is not smooth, near {}", at(self.at(0.5)?.0))))
    }

    /// Does the normal of the surface point away from the direction in which `outwards` leads at a place of the edge?
    pub fn is_flipped(&self, surface: &Surface, outwards: &dyn Fn(Vec3) -> Result<Vec3>) -> Result<bool> {
        let (place, _) = self.at(0.5)?;
        let foot = surface.nearest(place);
        let own = surface.normal(foot.u, foot.v);
        let own = own.ok_or_else(|| Error::broken("straight lines across an edge without a normal"))?;
        Ok(own.dot(outwards(place)?) < 0.0)
    }
}

/// Do all these curves lie on a surface?
pub(super) fn holds(surface: &Surface, curves: &[&Segment]) -> bool {
    let on = |curve: &&Segment| {
        let Segment { curve, start, end } = curve;
        let place = |i: usize| curve.point(start + (end - start) * i as f64 / LOOKS as f64);
        (0..=LOOKS).all(|i| surface.nearest(place(i)).distance.abs() < SAME)
    };
    curves.iter().all(on)
}
