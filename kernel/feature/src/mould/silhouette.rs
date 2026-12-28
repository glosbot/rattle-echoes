// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The lines on a surface that somebody sees as its outline, who looks along a direction: there the normal stands across it.

use super::trace::traced;
use crate::checks::missing;
use geom::{Curve, Frame, Segment, Spline, Surface};
use num::{Error, Result, Vec3};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

/// The sine of an angle this small is none.
const NONE: f64 = 1e-10;

/// A fitted line lies this close to the true one, in millimetres.
const CLOSE: f64 = 1e-7;

/// Straight lines go this far, in millimetres; whoever divides a face cuts them at its borders.
const FAR: f64 = 1e9;

/// All of them, on the whole surface. A surface whose normal is across the direction everywhere has none, and one that only
/// touches it somewhere has none there. `pull` has length 1.
pub(super) fn silhouettes(surface: &Surface, pull: Vec3) -> Result<Vec<Segment>> {
    match surface {
        Surface::Plane { .. } => Ok(Vec::new()),
        Surface::Cylinder { frame, radius } => Ok(straight(frame, pull, 0.0, |out| frame.origin + out * *radius)),
        Surface::Cone { frame, radius, half_angle } => {
            let slope = half_angle.tan();
            let tip = frame.origin - frame.z * (radius / slope);
            Ok(straight(frame, pull, slope, |_| tip))
        }
        Surface::Sphere { frame, radius } => {
            let frame = Frame::around(frame.origin, pull).ok_or_else(|| Error::broken("a pull without a length"))?;
            Ok(vec![ring(frame, *radius)])
        }
        Surface::Torus { frame, major, minor } => {
            if minor >= major {
                return Err(missing("the silhouette of a ring that crosses itself"));
            }
            tube(frame, *major, *minor, pull)
        }
        Surface::Spline(spline) => traced(spline, pull),
    }
}

fn ring(frame: Frame, radius: f64) -> Segment {
    Segment { curve: Curve::Circle { frame, radius }, start: 0.0, end: TAU }
}

/// The straight lines of a cylinder or a cone with this slope: where cos(u - u0) · level = slope · height, for the pull
/// split into a part across the axis and one along it.
fn straight(frame: &Frame, pull: Vec3, slope: f64, through: impl Fn(Vec3) -> Vec3) -> Vec<Segment> {
    let local = [pull.dot(frame.x), pull.dot(frame.y), pull.dot(frame.z)];
    let level = local[0].hypot(local[1]);
    let share = slope * local[2];
    if level < NONE || share.abs() >= level * (1.0 - 1e-12) {
        return Vec::new();
    }
    let (first, off) = (local[1].atan2(local[0]), (share / level).acos());
    let line = |u: f64| {
        let out = frame.x * u.cos() + frame.y * u.sin();
        let way = out * slope + frame.z;
        let direction = way.unit()?;
        let origin = through(out);
        Some(Segment { curve: Curve::Line { origin, direction }, start: -FAR, end: FAR })
    };
    [first - off, first + off].into_iter().filter_map(line).collect()
}

/// On a ring: cos v · level · cos(u - u0) + sin v · height = 0.
fn tube(frame: &Frame, major: f64, minor: f64, pull: Vec3) -> Result<Vec<Segment>> {
    let (x, y, height) = (pull.dot(frame.x), pull.dot(frame.y), pull.dot(frame.z));
    let level = x.hypot(y);
    if level < NONE {
        return Ok([major + minor, major - minor].map(|radius| ring(*frame, radius)).to_vec());
    }
    let first = y.atan2(x);
    if height.abs() < NONE {
        // Seen from the side: the highest and the lowest circle, and two across the tube
        let levels = [minor, -minor].map(|up| ring(Frame { origin: frame.origin + frame.z * up, ..*frame }, major));
        let mut result = levels.to_vec();
        for u in [first + FRAC_PI_2, first - FRAC_PI_2] {
            let out = frame.x * u.cos() + frame.y * u.sin();
            let across = Frame::new(frame.origin + out * major, frame.z.cross(out), out);
            result.push(ring(across.ok_or_else(|| Error::broken("a ring without a frame"))?, minor));
        }
        return Ok(result);
    }
    let surface = Surface::Torus { frame: *frame, major, minor };
    let line = |other: f64| {
        fitted(true, |t| {
            let u = t * TAU;
            let v = (-level * (u - first).cos()).atan2(height) + other;
            Ok(surface.point(u, v))
        })
    };
    Ok(vec![line(0.0)?, line(PI)?])
}

/// The curve through places that a function gives for numbers from 0 to 1.
pub(super) fn fitted(closed: bool, place: impl Fn(f64) -> Result<Vec3>) -> Result<Segment> {
    let mut count = 32;
    while count <= 8192 {
        let ends = if closed { count } else { count + 1 };
        let places = (0..ends).map(|i| place(i as f64 / count as f64)).collect::<Result<Vec<Vec3>>>()?;
        if !closed && let Some(line) = line(&places) {
            return Ok(line);
        }
        let curve = if closed { Spline::through_closed(&places) } else { Spline::through(&places, None, None) };
        let curve = curve.map_err(Error::broken)?;
        let (start, end) = curve.domain();
        let mut near = true;
        for i in 0..count {
            let p = place((i as f64 + 0.5) / count as f64)?;
            // The parameter is the length of the way between the places
            if (curve.point(curve.nearest(p)) - p).length() > CLOSE {
                near = false;
                break;
            }
        }
        if near {
            return Ok(Segment { curve: Curve::Spline(curve.into()), start, end });
        }
        count *= 2;
    }
    Err(missing("a silhouette with a sharp bend"))
}

/// The straight line through places, if they lie on one.
fn line(places: &[Vec3]) -> Option<Segment> {
    let (first, last) = (*places.first()?, *places.last()?);
    let direction = (last - first).unit()?;
    let beside = |p: &Vec3| (*p - first).cross(direction).length() < CLOSE / 10.0;
    let segment = Segment { curve: Curve::Line { origin: first, direction }, start: 0.0, end: (last - first).length() };
    places.iter().all(beside).then_some(segment)
}
