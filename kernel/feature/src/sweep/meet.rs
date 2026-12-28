// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Where the walls before a corner of the path meet those behind it.
//!
//! Every point of the outline goes on straight ahead behind the end of its piece, and comes straight from behind before
//! the start of the next one. When both ways cross, the walls meet along the crossings: exactly, without a cut. They
//! cross for an outline that keeps its size and is not turned, as long as the path stays in the plane of the corner
//! where it is as near to it as the outline is wide.

use super::legs::Leg;
use super::thread::Dot;
use crate::skin::motion::Kind;
use num::{Error, Result, Vec3};

/// Ways that pass each other at this distance, in millimetres, still cross.
const CROSS: f64 = 1e-7;

pub(super) struct Meet {
    /// The corner of the path, and the directions before and behind it.
    pub corner: Vec3,
    pub ways: [Vec3; 2],
    /// The axis around which the path turns, and by how much.
    pub axis: Vec3,
    pub angle: f64,
    /// How many millimetres of the path a unit of v is at the corner, on both pieces.
    pub speeds: [f64; 2],
}

/// How far a point goes past the corner before it meets itself, and how far before the corner it comes from there, in
/// millimetres. Negative on the inner side.
#[derive(Clone, Copy, Debug)]
pub(super) struct Pass {
    pub past: f64,
    pub before: f64,
}

impl Leg {
    /// A point of the outline behind a share of the way, and how fast it goes there.
    pub fn flow(&self, v: f64, dot: Dot) -> (Vec3, Vec3) {
        if let Kind::Turn(axis, angle) = &self.ride.kind {
            let point = self.ride.at(v).point(dot.at);
            return (point, axis.z.cross(point - axis.origin) * *angle);
        }
        if let Kind::Push { by, sizes } = &self.ride.kind
            && sizes[0] == sizes[1]
        {
            return (self.ride.start.point(dot.at) + *by * v, *by);
        }
        let (plane, speed) = self.ride.moving(v);
        let place = |m: &num::Matrix| m.origin + m.x * dot.at.x + m.y * dot.at.y;
        let (mut point, mut way) = (place(&plane), place(&speed));
        if let Some([x, y]) = &self.lean {
            let ([x, dx, _], [y, dy, _]) = (x.derivatives(v), y.derivatives(v));
            point = point + x * dot.lean.x + y * dot.lean.y;
            way = way + dx * dot.lean.x + dy * dot.lean.y;
        }
        (point, way)
    }

    /// The same past the end, or before the start, going straight on. `along` counts millimetres of the path from that
    /// end, in the direction of the path.
    fn beyond(&self, end: bool, along: f64, way: Vec3, speed: f64, dot: Dot) -> (Vec3, Vec3) {
        let (from, inside) = if end { (1.0, along < 0.0) } else { (0.0, along > 0.0) };
        if inside && !matches!(self.ride.kind, Kind::Push { .. }) {
            let (point, flow) = self.flow((from + along / speed).clamp(0.0, 1.0), dot);
            return (point, flow / speed);
        }
        (self.flow(from, dot).0 + way * along, way)
    }
}

impl Meet {
    /// How a point of the outline passes the corner. None when its two ways do not cross.
    pub fn pass(&self, legs: [&Leg; 2], dot: Dot) -> Result<Option<Pass>> {
        let [one, two] = self.ways;
        let out = one.cross(self.axis);
        let (from, to) = (legs[0].flow(1.0, dot).0 - self.corner, legs[1].flow(0.0, dot).0 - self.corner);
        let far = from.dot(out) * (self.angle / 2.0).tan();
        let mut pass = Pass { past: far - from.dot(one), before: far + to.dot(two) };
        let straight = |k: usize| matches!(legs[k].ride.kind, Kind::Push { .. });
        let gap = |pass: Pass| {
            let (a, along) = legs[0].beyond(true, pass.past, one, self.speeds[0], dot);
            let (b, back) = legs[1].beyond(false, -pass.before, two, self.speeds[1], dot);
            (a - b, along, back)
        };
        let first = gap(pass).0;
        if (pass.past >= 0.0 || straight(0)) && (pass.before >= 0.0 || straight(1)) {
            return Ok((first.length() <= CROSS).then_some(pass));
        }
        // Off the plane of the corner nothing can be done about a gap
        if first.dot(self.axis).abs() > CROSS {
            return Ok(None);
        }
        for _ in 0..50 {
            let (off, along, back) = gap(pass);
            if off.length() <= 1e-11 * (1.0 + self.corner.length()) {
                break;
            }
            // off + along * x + back * y = 0 in the plane of the corner
            let size = along.cross(back).dot(self.axis);
            if size.abs() < 1e-9 {
                return Ok(None);
            }
            let x = back.cross(off).dot(self.axis) / size;
            let y = off.cross(along).dot(self.axis) / size;
            pass = Pass { past: pass.past + x, before: pass.before + y };
        }
        Ok((gap(pass).0.length() <= CROSS).then_some(pass))
    }

    /// The error for a point that runs past the other end of a piece.
    pub fn too_short() -> Error {
        Error::refused("a piece of the path is too short for the outline between its corners")
    }
}
