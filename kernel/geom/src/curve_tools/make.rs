// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Circles and ellipses through given points.

use crate::{Curve, Frame, Segment};
use num::{Error, Result, Vec3};
use std::f64::consts::TAU;

/// The plane through three points: the first is the origin, the second lies on x.
fn plane(points: [Vec3; 3]) -> Result<Frame> {
    if !points.iter().all(|p| p.is_finite()) {
        return Err(Error::refused("a point is infinite or not a number"));
    }
    let (one, two) = (points[1] - points[0], points[2] - points[0]);
    let across = one.cross(two);
    let wide = one.length() * two.length();
    let frame = if across.length() > 1e-10 * wide { Frame::new(points[0], across, one) } else { None };
    frame.ok_or_else(|| Error::refused("the three points lie on one line, or two of them on one another"))
}

impl Curve {
    /// The circle through three points, starting in the first and running to the second and the third.
    pub fn circle_through(points: [Vec3; 3]) -> Result<Curve> {
        let frame = plane(points)?;
        let (b, c) = (frame.local(points[1]), frame.local(points[2]));
        let x = b.x * 0.5;
        let y = (c.x * (c.x - b.x) + c.y * c.y) / (2.0 * c.y);
        let origin = frame.point(Vec3::new(x, y, 0.0));
        let start = Frame::new(origin, frame.z, points[0] - origin);
        let frame = start.ok_or_else(|| Error::refused("the circle through the points is too large"))?;
        Ok(Curve::Circle { frame, radius: x.hypot(y) })
    }

    /// The ellipse around a centre with the end of the larger axis and another point of it.
    pub fn ellipse_through(centre: Vec3, tip: Vec3, point: Vec3) -> Result<Curve> {
        let frame = plane([centre, tip, point])?;
        let (major, local) = ((tip - centre).length(), frame.local(point));
        let part = local.x / major;
        let left = (1.0 - part) * (1.0 + part);
        if left <= 0.0 {
            return Err(Error::refused("no ellipse with this axis goes through the point"));
        }
        let minor = local.y / left.sqrt();
        if minor > major * (1.0 + 1e-12) {
            return Err(Error::refused("the axis to the given end would be the smaller one"));
        }
        Ok(Curve::Ellipse { frame, major, minor: minor.min(major) })
    }
}

impl Segment {
    /// The arc from the first point through the second one to the third.
    pub fn arc_through(points: [Vec3; 3]) -> Result<Segment> {
        let curve = Curve::circle_through(points)?;
        let end = curve.nearest(points[2]).rem_euclid(TAU);
        Ok(Segment { curve, start: 0.0, end })
    }

    /// The arc that leaves its first point in a direction and ends in another point. When that lies straight ahead it is a
    /// line.
    pub fn arc_from(start: Vec3, direction: Vec3, end: Vec3) -> Result<Segment> {
        if !(start.is_finite() && end.is_finite()) {
            return Err(Error::refused("an end of the arc is infinite or not a number"));
        }
        let ahead = direction.unit().ok_or_else(|| Error::refused("the direction of the arc has no length"))?;
        let way = end - start;
        let across = way - ahead * way.dot(ahead);
        let long = way.length();
        if long <= 1e-9 {
            return Err(Error::refused("the arc ends where it starts"));
        }
        let Some(inwards) = across.unit().filter(|_| across.length() > 1e-10 * long) else {
            if way.dot(ahead) < 0.0 {
                return Err(Error::refused("the arc would have to run straight back"));
            }
            return Ok(Segment { curve: Curve::Line { origin: start, direction: ahead }, start: 0.0, end: long });
        };
        let radius = long * long / (2.0 * across.length());
        let frame = Frame { origin: start + inwards * radius, x: -inwards, y: ahead, z: ahead.cross(inwards) };
        if !(radius.is_finite() && frame.origin.is_finite()) {
            return Err(Error::refused("the circle of the arc is too large"));
        }
        let curve = Curve::Circle { frame, radius };
        let end = curve.nearest(end).rem_euclid(TAU);
        Ok(Segment { curve, start: 0.0, end })
    }
}
