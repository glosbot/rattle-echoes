// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Outlines in a plane, and the axis along which one is pushed.

use echoes_kernel::{
    Error, Frame, Result, Vec3,
    curve::{Curve, Segment},
    sketch::Border,
};
use std::f64::consts::{PI, TAU};

/// The direction in which an outline is pushed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    /// Along x; the outline holds (y, z).
    X,
    /// Along y; the outline holds (x, z).
    Y,
    /// Upward; the outline holds (x, y).
    Z,
}

/// A point of a drawing.
pub type Flat = (f64, f64);

/// A short way to write a point.
pub fn at(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

/// An outline of straight pieces, each corner with its radius, or a circle.
#[derive(Clone, Debug)]
pub enum Drawing {
    /// Corners with their radii.
    Corners(Vec<(f64, f64, f64)>),
    /// Middle and radius.
    Circle(f64, f64, f64),
}

impl Drawing {
    /// Straight pieces between these corners.
    pub fn sharp(corners: &[Flat]) -> Drawing {
        Drawing::soft(corners, 0.0)
    }

    /// The same with all corners rounded.
    pub fn soft(corners: &[Flat], radius: f64) -> Drawing {
        Drawing::Corners(corners.iter().map(|(u, v)| (*u, *v, radius)).collect())
    }

    /// A rectangle from its low corner to its high one.
    pub fn rectangle(low: Flat, high: Flat, radius: f64) -> Drawing {
        Drawing::soft(&[low, (high.0, low.1), high, (low.0, high.1)], radius)
    }

    /// A circle.
    pub fn circle((u, v): Flat, radius: f64) -> Drawing {
        Drawing::Circle(u, v, radius)
    }

    /// The box around it.
    pub fn bounds(&self) -> (Flat, Flat) {
        match self {
            Drawing::Circle(u, v, r) => ((u - r, v - r), (u + r, v + r)),
            Drawing::Corners(corners) => {
                let pick = |of: fn(&(f64, f64, f64)) -> f64, better: fn(f64, f64) -> f64, from: f64| {
                    corners.iter().map(of).fold(from, better)
                };
                let low = (pick(|c| c.0, f64::min, f64::MAX), pick(|c| c.1, f64::min, f64::MAX));
                (low, (pick(|c| c.0, f64::max, f64::MIN), pick(|c| c.1, f64::max, f64::MIN)))
            }
        }
    }

    /// The same at another place.
    pub fn shifted(&self, by_u: f64, by_v: f64) -> Drawing {
        match self {
            Drawing::Circle(u, v, r) => Drawing::Circle(u + by_u, v + by_v, *r),
            Drawing::Corners(corners) => {
                Drawing::Corners(corners.iter().map(|(u, v, r)| (u + by_u, v + by_v, *r)).collect())
            }
        }
    }

    /// Its border: counter-clockwise, or clockwise as a hole.
    pub fn border(&self, hole: bool) -> Result<Border> {
        let corners = match self {
            Drawing::Circle(u, v, r) => return Ok(circle((*u, *v), *r, hole)),
            Drawing::Corners(corners) => corners,
        };
        let turned = |list: &[(f64, f64, f64)]| {
            let sides = list.iter().zip(list.iter().cycle().skip(1));
            sides.map(|(p, q)| p.0 * q.1 - q.0 * p.1).sum::<f64>() / 2.0
        };
        let mut corners = corners.clone();
        if (turned(&corners) < 0.0) != hole {
            corners.reverse();
        }
        let count = corners.len();
        let flat = |c: (f64, f64, f64)| Vec3::new(c.0, c.1, 0.0);
        // How much of its two sides each corner wants for its bend. A side that is too short for both is shared
        let mut wants = Vec::with_capacity(count);
        for i in 0..count {
            let (before, here, after) =
                (flat(corners[(i + count - 1) % count]), flat(corners[i]), flat(corners[(i + 1) % count]));
            let (come, go) = ((before - here).length(), (after - here).length());
            let half = ((before - here).dot(after - here) / (come * go).max(1e-12)).clamp(-1.0, 1.0).acos() / 2.0;
            wants.push((corners[i].2 / half.tan().max(1e-9), go));
        }
        let room =
            |i: usize, other: usize, side: f64| (0.48 * side).max(0.96 * side - wants[other % count].0).min(wants[i].0);
        let mut pieces = Vec::new();
        let mut last: Option<Vec3> = None;
        let mut first = Vec3::ZERO;
        for i in 0..count {
            let (before, here, after) =
                (flat(corners[(i + count - 1) % count]), flat(corners[i]), flat(corners[(i + 1) % count]));
            let none = || Error::argument("two corners of an outline in one place");
            let (come, go) = ((before - here).unit().ok_or_else(none)?, (after - here).unit().ok_or_else(none)?);
            let half = (come.dot(go).clamp(-1.0, 1.0)).acos() / 2.0;
            let reach = room(i, i + count - 1, wants[(i + count - 1) % count].1).min(room(i, i + 1, wants[i].1));
            let radius = reach * half.tan();
            let (from, to) =
                if radius > 0.05 && half < 1.565 { (here + come * reach, here + go * reach) } else { (here, here) };
            match last {
                Some(point) => pieces.push(line(point, from)?),
                None => first = from,
            }
            if (to - from).length() > 1e-6 {
                let centre = here + (come + go).unit().ok_or_else(none)? * (radius / half.sin());
                let angle = |p: Vec3| (p.y - centre.y).atan2(p.x - centre.x);
                let (start, mut end) = (angle(from), angle(to));
                if end - start > PI {
                    end -= TAU;
                }
                if start - end > PI {
                    end += TAU;
                }
                let frame = Frame { origin: centre, ..Frame::WORLD };
                pieces.push(Segment { curve: Curve::Circle { frame, radius }, start, end });
            }
            last = Some(to);
        }
        pieces.push(line(last.unwrap_or(first), first)?);
        Ok((0..).zip(pieces).collect())
    }
}

/// The straight piece between two points.
pub fn line(from: Vec3, to: Vec3) -> Result<Segment> {
    let way = to - from;
    let direction = way.unit().ok_or_else(|| Error::argument("a line without a length"))?;
    Ok(Segment { curve: Curve::Line { origin: from, direction }, start: 0.0, end: way.length() })
}

/// A whole circle, counter-clockwise, or clockwise as a hole.
pub fn circle((x, y): (f64, f64), radius: f64, hole: bool) -> Border {
    let frame = Frame { origin: Vec3::new(x, y, 0.0), ..Frame::WORLD };
    let (start, end) = if hole { (TAU, 0.0) } else { (0.0, TAU) };
    [(0, Segment { curve: Curve::Circle { frame, radius }, start, end })].into_iter().collect()
}
