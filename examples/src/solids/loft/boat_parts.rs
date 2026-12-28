// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The parts of the model sailing boat that are lofts of their own.

use crate::draw::{at, border, polygon};
use echoes_kernel::{
    Body, Error, Frame, Result, Vec3,
    curve::{Curve, Segment, Spline},
    sketch::Border,
    solid::{Loft, LoftEnd, LoftWays, Section, loft, loft_with},
};

/// The plane across the boat at x: its own x is across, its y is up.
pub(super) fn station(x: f64) -> Result<Frame> {
    Frame::new(Vec3::new(x, 0.0, 0.0), Vec3::X, Vec3::Y).ok_or_else(|| Error::broken("a station"))
}

pub(super) fn spline(points: &[Vec3]) -> Result<Segment> {
    let curve = Spline::through_with(points, false, &vec![None; points.len()])?;
    let (start, end) = curve.domain();
    Ok(Segment { curve: Curve::Spline(curve.into()), start, end })
}

pub(super) fn through(shapes: &mut echoes_kernel::Shapes, places: &[(Frame, Vec<Border>)]) -> Result<Body> {
    let sections: Vec<Section> = places.iter().map(|(place, borders)| Section { place: *place, borders }).collect();
    loft(shapes, &Loft { sections: &sections, rails: &[], centre_line: None, closed: false, solid: true })
}

/// Two rectangles at two heights, each by its x from and to and its half width.
pub(super) fn frustum(shapes: &mut echoes_kernel::Shapes, low: [f64; 3], high: [f64; 3], z: [f64; 2]) -> Result<Body> {
    let ring = |[from, to, w]: [f64; 3], z: f64| -> Result<(Frame, Vec<Border>)> {
        Ok((crate::draw::level(z), vec![polygon(&[at(from, -w), at(to, -w), at(to, w), at(from, w)])?]))
    };
    through(shapes, &[ring(low, z[0])?, ring(high, z[1])?])
}

/// The fin: two flat six-corner outlines in the form of a wing, each by its x from, x to and height.
pub(super) fn foil(shapes: &mut echoes_kernel::Shapes, top: [f64; 3], bottom: [f64; 3]) -> Result<Body> {
    let ring = |[from, to, z]: [f64; 3], w: f64| -> Result<(Frame, Vec<Border>)> {
        let c = to - from;
        let outline = polygon(&[
            at(from, 0.0),
            at(from + 0.3 * c, -w),
            at(from + 0.7 * c, -w),
            at(to, 0.0),
            at(from + 0.7 * c, w),
            at(from + 0.3 * c, w),
        ])?;
        Ok((crate::draw::level(z), vec![outline]))
    };
    through(shapes, &[ring(bottom, 0.45)?, ring(top, 0.8)?])
}

/// A drop of lead: a point in front, three circles, a round end.
pub(super) fn bulb(shapes: &mut echoes_kernel::Shapes, z: f64) -> Result<Body> {
    let tip = |x: f64| -> Result<(Frame, Vec<Border>)> {
        Ok((Frame { origin: Vec3::new(x, 0.0, z), ..station(0.0)? }, vec![]))
    };
    let disc = |x: f64, r: f64| -> Result<(Frame, Vec<Border>)> {
        Ok((Frame { origin: Vec3::new(x, 0.0, z), ..station(0.0)? }, vec![crate::draw::circle(Vec3::ZERO, r)]))
    };
    let places = [tip(2.25)?, disc(-1.0, 1.35)?, disc(-5.0, 1.6)?, tip(-10.0)?];
    let sections: Vec<Section> = places.iter().map(|(place, borders)| Section { place: *place, borders }).collect();
    let ways = LoftWays { ends: [LoftEnd::Free, LoftEnd::Round { weight: 0.8 }], ..LoftWays::default() };
    loft_with(shapes, &Loft { sections: &sections, rails: &[], centre_line: None, closed: false, solid: true }, &ways)
}

/// A sail: curves at these heights from the front edge to the back edge, and the two edges as rails.
pub(super) fn sail(
    shapes: &mut echoes_kernel::Shapes,
    heights: &[f64],
    edges: impl Fn(f64) -> (f64, f64),
    belly: f64,
) -> Result<Body> {
    let mut places = Vec::new();
    let (mut front, mut back) = (Vec::new(), Vec::new());
    for &z in heights {
        let (luff, leech) = edges(z);
        let c = luff - leech;
        let out = belly * (c / 20.5).min(1.0);
        let curve = spline(&[at(luff, 0.0), at(luff - 0.4 * c, out), at(leech, 0.0)])?;
        places.push((crate::draw::level(z), vec![border([curve])]));
        front.push(Vec3::new(luff, 0.0, z));
        back.push(Vec3::new(leech, 0.0, z));
    }
    let rails = [vec![spline(&front)?], vec![spline(&back)?]];
    let sections: Vec<Section> = places.iter().map(|(place, borders)| Section { place: *place, borders }).collect();
    loft(shapes, &Loft { sections: &sections, rails: &rails, centre_line: None, closed: false, solid: false })
}

/// A piece of a frame in space, for the wires.
pub(super) fn placed(place: &Frame, piece: &Segment) -> Result<Segment> {
    let moved = echoes_kernel::Matrix { origin: place.origin, x: place.x, y: place.y, z: place.z };
    piece.moved(&moved).ok_or_else(|| Error::broken("a frame in space"))
}
