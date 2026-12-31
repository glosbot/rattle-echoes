// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! An area pushed along its normal while it turns and changes its size: OpenSCAD's `linear_extrude` with `twist`,
//! `scale` and `slices`, with exact faces.
//!
//! The place of a point `p` of the area at the share `t` of the height is `diag(a(t), b(t)) Rot(twist t) p`, with `a` and
//! `b` going evenly from 1 to the two scales. So the area is **first turned and then scaled**, along the fixed axes of
//! the plane. That is what OpenSCAD 2021.01 does (tried with the finished program: with scale [0.5, 1.3] and a twist the
//! point (3, 1) goes where this order puts it), where its twist counts clockwise and in degrees.

mod grid;
mod motion;
mod rings;
mod walls;

use crate::outline::SAME;
use body::{Body, Shapes};
use geom::Frame;
use num::{Error, Result, Vec2, Vec3};
use sketch::Border;
use std::f64::consts::PI;

/// The most twist over the whole height, in radians: a hundred turns.
const MOST_TWIST: f64 = 200.0 * PI;
/// The most layers times pieces of the outline, for a body in layers.
const MOST_WALLS: usize = 20_000;

/// An area pushed along its normal while it turns and changes its size.
#[derive(Clone, Debug, PartialEq)]
pub struct Twisted<'a> {
    /// The plane of the area: its borders are in the x and y of this frame, the body grows along its z, and it turns
    /// about its z axis through the origin.
    pub place: Frame,
    /// The borders of one or several areas, holes included, in any direction. They must not cross or touch.
    pub borders: &'a [Border],
    /// In millimetres, above 0.
    pub height: f64,
    /// By which angle the end is turned against the start, in radians, right-handed around z (OpenSCAD's `twist` is this
    /// angle in degrees with the other sign).
    pub twist: f64,
    /// The size of the end along x and y, 1 = unchanged. 0 in both makes a tip, 0 in one a ridge.
    pub scale: [f64; 2],
    /// `None`: a smooth body. `Some(n)`: `n` straight layers between turned outlines, as OpenSCAD's `slices` makes them.
    /// Walls of straight pieces that are not flat are then two flat triangles, along the shorter diagonal as OpenSCAD
    /// does; walls of curved pieces are ruled strips.
    pub steps: Option<u32>,
}

/// The body of a `Twisted`. Its walls are exact planes, cylinders, cones and rational splines where they are exact (no
/// twist, or a circle about the axis); otherwise, with a smooth twist, splines that are exact across the outline and
/// follow the helix along the height within 1e-7 mm.
///
/// Refused: a height that is not above 0, a scale below 0, numbers that are not finite, borders that cross or touch, a
/// tip from more than one border (their walls would meet in a point), a ridge that more than two walls would share, and
/// layers whose walls run through each other. A limit: more than a hundred turns, or more than 20 000 walls.
pub fn twisted(shapes: &mut Shapes, step: &Twisted) -> Result<Body> {
    let Twisted { place, borders, height, twist, scale: [a, b], steps } = *step;
    let finite = |v: Vec3| v.x.is_finite() && v.y.is_finite() && v.z.is_finite();
    if ![height, twist, a, b].iter().all(|x| x.is_finite()) || !finite(place.origin) {
        return Err(Error::refused("a twisted extrusion needs finite numbers"));
    }
    if height <= SAME {
        return Err(Error::refused("a twisted extrusion needs a height above 0"));
    }
    if a < 0.0 || b < 0.0 {
        return Err(Error::refused("a twisted extrusion needs a scale of at least 0"));
    }
    if twist.abs() > MOST_TWIST {
        return Err(Error::limit("more than a hundred turns"));
    }
    if steps == Some(0) {
        return Err(Error::refused("a body in layers needs at least one layer"));
    }
    let rings = rings::rings(borders)?;
    let scale = [a, b].map(|s| if s < 1e-9 { 0.0 } else { s });
    let reach = rings.iter().flat_map(|r| &r.pieces).flat_map(|p| p.to_spline().points).map(|p| p.length());
    let reach = reach.fold(0.0, f64::max);
    if scale.iter().any(|&s| s > 0.0 && s * reach < 1e-3) {
        return Err(Error::refused("so small a scale makes edges that vanish: give 0 for a tip or a ridge"));
    }
    if scale == [0.0; 2] && rings.len() > 1 {
        return Err(Error::refused("a tip takes one border: the walls of several would meet in one point"));
    }
    if let Some(n) = steps
        && rings.iter().map(|r| r.pieces.len()).sum::<usize>().saturating_mul(n as usize) > MOST_WALLS
    {
        return Err(Error::limit("too many layers for this outline"));
    }
    let grows = motion::Motion { height, twist, scale, reach };
    let body = walls::body(shapes, &grows, rings, steps)?;
    let body = if place == Frame::WORLD {
        body
    } else {
        let to = num::Matrix { x: place.x, y: place.y, z: place.z, origin: place.origin };
        crate::moved::moved(shapes, &body, &to)?
    };
    // A smooth body cannot cross itself: every cross-section is the area turned and scaled. Layers can.
    if steps.is_some() && twist != 0.0 {
        crate::sweep::crossing::apart(shapes, &body, false)?;
    }
    Ok(body)
}

/// Whether a point of the plane lies nearer the axis than `SAME`.
fn on_axis(p: Vec2) -> bool {
    p.length() <= SAME
}
