// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Snap hooks: a beam that bends and a catch at its end, with the strain and the forces of the bent beam.
//!
//! The beam is one of Euler and Bernoulli, clamped at its root and bent at its end, with a thickness and a width that
//! change evenly along it. For equal thickness that gives the known strain 3/2 · thickness · way / length². With half
//! the thickness at the end the way is 1.09 strain · length² / thickness, with a quarter of the width 0.86, as in the
//! tables of the makers of plastics (Bayer MaterialScience, Snap-Fit Joints for Plastics). Large deflections, and
//! a wall that gives way at the root, are not in it: both make the true strain smaller.

use super::fill::{least, raised, removed, size, solid};
use crate::extrude::straight;
use body::measure::bounds;
use body::{Body, Shapes, intersect};
use geom::{Curve, Frame, Segment};
use num::{Error, Result, Vec3};
use sketch::Border;
use std::f64::consts::{FRAC_PI_2, PI};

/// Even steps for an integral along the beam. Simpson's rule is then right to about 12 digits.
const STEPS: usize = 2000;

/// A beam that is clamped at one end. Lengths are in millimetres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Beam {
    /// From the root to the catch.
    pub length: f64,
    /// At the root and at the catch, in the direction in which it bends.
    pub thickness: [f64; 2],
    /// At the root and at the catch, across.
    pub width: [f64; 2],
}

/// A hook that holds behind an edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hook {
    /// The part that bends.
    pub beam: Beam,
    /// How far the catch stands out, in millimetres: the way that it has to bend.
    pub undercut: f64,
    /// Between the holding face of the catch and the beam, in radians: a quarter turn holds for good, less lets the hook
    /// slide out again.
    pub hold: f64,
    /// Between the sloping face at the end and the beam, in radians, below a quarter turn. The smaller, the easier it
    /// goes in.
    pub lead: f64,
    /// How long the catch keeps its full height, in millimetres; may be 0.
    pub land: f64,
    /// How thick the end is, in millimetres, less than the beam with its catch.
    pub tip: f64,
    /// The radius of the roundings between the beam and the wall, before and behind it; may be 0.
    pub foot: f64,
}

impl Beam {
    /// The beam, with all its sizes above 0.
    fn checked(&self) -> Result<Beam> {
        size("the length of a hook", self.length)?;
        for value in self.thickness {
            size("the thickness of a hook", value)?;
        }
        for value in self.width {
            size("the width of a hook", value)?;
        }
        Ok(*self)
    }

    /// Thickness and width as parts of those at the root, at a part of the way from the catch to the root.
    fn at(&self, u: f64) -> [f64; 2] {
        [self.thickness, self.width].map(|[root, end]| end / root + (1.0 - end / root) * u)
    }

    /// The way of the end for a strain of 1 at the root, as a part of 2 length² / thickness.
    fn way(&self) -> f64 {
        let bend = |i: usize| {
            let u = i as f64 / STEPS as f64;
            let [thick, wide] = self.at(u);
            u * u / (wide * thick * thick * thick)
        };
        let inner = (1..STEPS).map(|i| bend(i) * if i % 2 == 1 { 4.0 } else { 2.0 }).sum::<f64>();
        (bend(0) + inner + bend(STEPS)) / (3.0 * STEPS as f64)
    }

    /// The largest strain along the beam as a part of that at the root. It is above 1 where the beam becomes so thin that
    /// it bends most on the way.
    fn highest(&self) -> f64 {
        // The derivative falls on the way from the catch to the root.
        let [thick, wide] = self.at(0.0);
        let rises = |u: f64| {
            let [t, w] = self.at(u);
            1.0 - u * (1.0 - wide) / w - 2.0 * u * (1.0 - thick) / t > 0.0
        };
        let (mut low, mut high) = (0.0, 1.0);
        if rises(1.0) {
            low = 1.0;
        } else {
            for _ in 0..60 {
                let middle = (low + high) / 2.0;
                if rises(middle) { low = middle } else { high = middle }
            }
        }
        let [t, w] = self.at(low);
        low / (w * t * t)
    }

    /// The largest strain in the beam, as a part of 1, when its end is bent aside by so many millimetres.
    pub fn strain(&self, way: f64) -> Result<f64> {
        let beam = self.checked()?;
        let way = least("the way of a hook", way)?;
        Ok(way * beam.thickness[0] / (2.0 * beam.length * beam.length * beam.way()) * beam.highest())
    }

    /// How far the end may be bent aside, in millimetres, until the largest strain is reached.
    pub fn deflection(&self, strain: f64) -> Result<f64> {
        if !(strain > 0.0 && strain < 1.0) {
            return Err(Error::refused(format!("a hook cannot have a strain of {strain}")));
        }
        Ok(strain / self.strain(1.0)?)
    }

    /// The force across the end, in newtons, that bends it aside by so many millimetres. `modulus` is the secant modulus
    /// of the material at that strain, in newtons per square millimetre.
    pub fn force(&self, way: f64, modulus: f64) -> Result<f64> {
        let beam = self.checked()?;
        let (way, modulus) = (least("the way of a hook", way)?, size("a modulus", modulus)?);
        let [thick, wide] = [beam.thickness[0], beam.width[0]];
        Ok(modulus * wide * thick.powi(3) * way / (12.0 * beam.length.powi(3) * beam.way()))
    }
}

impl Hook {
    /// The force along the beam, in newtons, that pushes the hook in: the force across it on the sloping face, with a
    /// coefficient of friction. Refused where friction alone holds the hook.
    pub fn push(&self, modulus: f64, friction: f64) -> Result<f64> {
        slide(self.beam.force(self.undercut, modulus)?, self.lead, friction)
    }

    /// The same for pulling it out over its holding face. Refused where it does not slide, as at a quarter turn.
    pub fn pull(&self, modulus: f64, friction: f64) -> Result<f64> {
        slide(self.beam.force(self.undercut, modulus)?, self.hold, friction)
    }

    /// The end of the hook above its root.
    fn end(&self) -> f64 {
        self.full() + self.land + (self.undercut + self.beam.thickness[1] - self.tip) / self.lead.tan()
    }

    /// Where the catch has its full height.
    fn full(&self) -> f64 {
        self.beam.length + if self.hold < FRAC_PI_2 { self.undercut / self.hold.tan() } else { 0.0 }
    }

    fn checked(&self) -> Result<Hook> {
        let beam = self.beam.checked()?;
        size("the undercut of a hook", self.undercut)?;
        least("the land of a hook", self.land)?;
        least("the foot of a hook", self.foot)?;
        size("the end of a hook", self.tip)?;
        if beam.thickness[1] > beam.thickness[0] || beam.width[1] > beam.width[0] {
            return Err(Error::refused("a hook that is thicker or wider at its end than at its root"));
        }
        if !(self.hold > 1e-6 && self.hold <= FRAC_PI_2) || !(self.lead > 1e-6 && self.lead < FRAC_PI_2 - 1e-6) {
            return Err(Error::refused("the faces of a catch lean by less than a quarter turn from the beam"));
        }
        if self.tip >= beam.thickness[1] + self.undercut - crate::outline::SAME {
            return Err(Error::refused("the end of a hook is as thick as its catch, so nothing leads it in"));
        }
        Ok(*self)
    }
}

/// A force across a slope, turned into one along the way.
fn slide(across: f64, slope: f64, friction: f64) -> Result<f64> {
    let friction = least("a coefficient of friction", friction)?;
    let left = 1.0 - friction * slope.tan();
    if !(slope > 0.0 && slope < FRAC_PI_2 && left > 0.0) {
        return Err(Error::refused("at this slope and friction the hook does not slide"));
    }
    Ok(across * (friction + slope.tan()) / left)
}

/// The rounding in a corner between two directions of length 1: from a point along `one` to a point along `other`.
fn round(corner: Vec3, one: Vec3, other: Vec3, radius: f64) -> Result<Segment> {
    let angle = one.cross(other).length().atan2(one.dot(other));
    let reach = radius / (angle / 2.0).tan();
    let ends = [corner + one * reach, corner + other * reach];
    let middle = (one + other).unit().ok_or_else(|| Error::broken("a corner without an angle"))?;
    let centre = corner + middle * (radius / (angle / 2.0).sin());
    let [start, end] = ends.map(|p| (p - centre).y.atan2((p - centre).x));
    // The short way around
    let end = start + (end - start + PI).rem_euclid(2.0 * PI) - PI;
    let frame = Frame { origin: centre, ..Frame::WORLD };
    Ok(Segment { curve: Curve::Circle { frame, radius }, start, end })
}

/// A hook that stands on the x-y plane of `place`, with its beam along z. It bends along x: the front of the beam lies in
/// the plane x = 0, the catch stands out towards x and the back leans where the beam becomes thinner. Its width lies
/// evenly on both sides of y = 0. It is a body of its own, to be joined to its wall.
pub fn snap_hook(shapes: &mut Shapes, place: &Frame, hook: &Hook) -> Result<Body> {
    let hook = hook.checked()?;
    let Beam { length, thickness: [thick, thin], width: [wide, narrow] } = hook.beam;
    let at = |x: f64, y: f64| Vec3::new(x, y, 0.0);
    let (full, end) = (hook.full(), hook.end());

    // From the front of the root over the catch to the back, counter-clockwise, with x across and y along the beam
    let front = at(0.0, 0.0);
    let back = at(-thick, 0.0);
    let back_way = at(thick - thin, length).unit().ok_or_else(|| Error::broken("a beam without a length"))?;
    let mut corners = vec![at(0.0, length), at(hook.undercut, full)];
    if hook.land > crate::outline::SAME {
        corners.push(at(hook.undercut, full + hook.land));
    }
    corners.extend([at(hook.tip - thin, end), at(-thin, end)]);
    if thin < thick {
        corners.push(at(-thin, length));
    }
    let mut pieces = Vec::new();
    if hook.foot > crate::outline::SAME {
        let (before, behind) =
            (round(front, Vec3::X, Vec3::Y, hook.foot)?, round(back, back_way, -Vec3::X, hook.foot)?);
        let last = if thin < thick { length } else { end };
        if before.end_point().y >= length || behind.start_point().y >= last {
            return Err(Error::refused("the rounding at the root is larger than the hook is long"));
        }
        corners.insert(0, before.end_point());
        corners.push(behind.start_point());
        let ends = [behind.end_point(), before.start_point()];
        pieces.push(before);
        for two in corners.windows(2) {
            pieces.push(straight([two[0], two[1]])?);
        }
        pieces.push(behind);
        pieces.push(straight(ends)?);
    } else {
        corners.insert(0, front);
        corners.push(back);
        for i in 0..corners.len() {
            pieces.push(straight([corners[i], corners[(i + 1) % corners.len()]])?);
        }
    }
    let border: Border = (0..).zip(pieces).collect();
    let side = Frame { origin: place.origin, x: place.x, y: place.z, z: -place.y };
    let body = raised(shapes, &side, &[border], [-wide / 2.0, wide / 2.0], [0.0; 2])?;
    if narrow == wide {
        return Ok(body);
    }
    let [a, b] = [wide / 2.0, narrow / 2.0];
    let plan = [at(-a, 0.0), at(a, 0.0), at(b, length), at(b, end + 1.0), at(-b, end + 1.0), at(-b, length)];
    let plan = super::bands::ring(&plan)?;
    let across = Frame { origin: place.origin, x: place.y, y: place.z, z: place.x };
    let far = thick + hook.undercut + 4.0 * hook.foot + 1.0;
    let far = far + hook.foot * thick / length;
    let plan = raised(shapes, &across, &[plan], [-far, far], [0.0; 2])?;
    intersect(shapes, &body, &plan)
}

/// The body with the window for the catch of a hook at the same place: a wall in front of the beam gets a square opening
/// behind whose edge the hook holds. `room` is what stays free beside the catch and behind it, in millimetres; none is
/// left at the edge that holds. `depth` counts along x from the beam; none goes through all.
pub fn snap_window(
    shapes: &mut Shapes,
    body: &Body,
    place: &Frame,
    hook: &Hook,
    room: f64,
    depth: Option<f64>,
) -> Result<Body> {
    solid("window", body)?;
    let (hook, room) = (hook.checked()?, least("the room around a catch", room)?);
    let across = Frame { origin: place.origin, x: place.y, y: place.z, z: place.x };
    let end = match depth {
        Some(depth) => size("the depth of a window", depth)?,
        None => bounds(&body.mesh, &across)?.max.z + 1.0,
    };
    if end <= 0.0 {
        return Err(Error::refused("the window lies behind the body"));
    }
    // The catch is as wide as the beam at its end.
    let half = hook.beam.width[1] / 2.0 + room;
    let (low, high) = (hook.beam.length, hook.end() + room);
    let corners = [(-half, low), (half, low), (half, high), (-half, high)].map(|(x, y)| Vec3::new(x, y, 0.0));
    let tool = raised(shapes, &across, &[super::bands::ring(&corners)?], [0.0, end], [0.0; 2])?;
    removed(shapes, body, "window", &[tool])
}
