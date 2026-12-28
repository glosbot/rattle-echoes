// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What the outline does on each piece of the path, as a ride of the module `skin`: straight ahead, around an axis, or
//! freely.

use super::fit::{Pose, followed};
use super::frames::{Frames, Hold};
use super::road::{Road, Spot};
use crate::outline::SAME;
use crate::skin::motion::{Kind, Ride, plane, turned_by};
use geom::{Curve, Frame, Spline};
use num::{Error, Matrix, Result, Vec3};
use std::f64::consts::TAU;

/// Two motions are one when no point of the outline is farther apart than this, in millimetres.
const ONE: f64 = 1e-9;

#[derive(Clone)]
pub(super) struct Leg {
    pub ride: Ride,
    /// How x and y grow because of a taper. They have the knots of the ride.
    pub lean: Option<[Spline; 2]>,
    /// The size of the outline never changes, and it is not turned around the path.
    pub rigid: bool,
}

pub(super) struct Motion<'a> {
    pub road: &'a Road,
    pub frames: Frames<'a>,
    /// The origin, x and y of the plane of the outline along the axes.
    arms: [Vec3; 3],
    twist: f64,
    /// What a closed path turns the outline too far is turned back evenly on the way.
    settle: f64,
    growth: f64,
    lean: f64,
}

fn along(hold: &Hold, arm: Vec3) -> Vec3 {
    hold.axes[0] * arm.x + hold.axes[1] * arm.y + hold.axes[2] * arm.z
}

/// Coordinates along axes at right angles that can have any length.
fn coordinates(hold: &Hold, v: Vec3) -> Vec3 {
    let part = |axis: Vec3| v.dot(axis) / axis.dot(axis);
    Vec3::new(part(hold.axes[0]), part(hold.axes[1]), part(hold.axes[2]))
}

impl<'a> Motion<'a> {
    pub fn new(
        road: &'a Road,
        frames: Frames<'a>,
        place: &Frame,
        [twist, scale, taper]: [f64; 3],
    ) -> Result<Motion<'a>> {
        let (k, v) = road.from;
        let hold = frames.at(k, v)?;
        let point = road.stretches[k].spot(v)?.point;
        let arms = [place.origin - point - hold.middle, place.x, place.y].map(|arm| coordinates(&hold, arm));
        Ok(Motion { road, frames, arms, twist, settle: 0.0, growth: scale - 1.0, lean: taper.tan() })
    }

    pub fn is_even(&self) -> bool {
        self.twist == 0.0 && self.settle == 0.0 && self.growth == 0.0 && self.lean == 0.0
    }

    /// By which angle a closed path brings the outline back turned, seen along the path.
    pub fn off(&self, reach: f64) -> Result<f64> {
        let last = self.road.stretches.len() - 1;
        let end = self.pose(last, 1.0)?;
        let corner = self.road.stretches[0].spot(0.0)?;
        let hold = Hold { axes: [end[0] - corner.point, end[1], end[2]], middle: Vec3::ZERO };
        let end = self.frames.passed(0, hold, super::PathCorners::Cut)?.axes;
        let start = self.pose(0, 0.0)?;
        let far = (end[0] + corner.point - start[0]).length()
            + reach * ((end[1] - start[1]).length() + (end[2] - start[2]).length());
        if far <= SAME {
            return Ok(0.0);
        }
        let across = |v: Vec3| v - corner.way * v.dot(corner.way);
        let axis = |pose: [Vec3; 2]| {
            let [x, y] = pose.map(across);
            if x.length() > y.length() { (x, 0) } else { (y, 1) }
        };
        let (one, which) = axis([start[1], start[2]]);
        let two = across(end[1 + which]);
        let angle = one.cross(two).dot(corner.way).atan2(one.dot(two));
        let back = [end[0], end[1], end[2]].map(|v| turned_by(corner.way, -angle, v));
        let rest = (back[0] + corner.point - start[0]).length()
            + reach * ((back[1] - start[1]).length() + (back[2] - start[2]).length());
        if rest > 10.0 * SAME {
            return Err(Error::refused(format!(
                "the closed path does not bring the outline back to its start: {rest:.6} mm are between them"
            )));
        }
        Ok(angle)
    }

    pub fn settled(&mut self, angle: f64) {
        self.settle = angle;
    }

    /// The origin, x and y of the plane behind a place of the path, and with a taper how much x and y grow.
    pub fn pose(&self, k: usize, v: f64) -> Result<Pose> {
        let stretch = &self.road.stretches[k];
        let length = if self.is_even() { 0.0 } else { stretch.length(v) };
        Ok(self.posed(&self.frames.at(k, v)?, &stretch.spot(v)?, length))
    }

    /// By how many millimetres a taper has offset the outline at a place of the path.
    pub fn offset(&self, k: usize, v: f64) -> f64 {
        self.lean * (self.road.stretches[k].length(v) - self.road.stands())
    }

    /// Does the outline turn around the path?
    pub fn is_turning(&self) -> bool {
        self.twist != 0.0 || self.settle != 0.0
    }

    /// By how much a taper offsets the outline for each millimetre.
    pub fn slope(&self) -> f64 {
        self.lean
    }

    fn posed(&self, hold: &Hold, spot: &Spot, length: f64) -> Pose {
        let mut arms = self.arms.map(|arm| along(hold, arm));
        let mut gone = 0.0;
        if !self.is_even() {
            let stands = self.road.stands();
            gone = length - stands;
            let share = gone / (self.road.length - stands);
            let angle = self.twist * share + self.settle * length / self.road.length;
            let size = 1.0 + self.growth * share;
            arms = arms.map(|arm| if angle == 0.0 { arm } else { turned_by(spot.way, angle, arm) } * size);
        }
        let mut pose = vec![spot.point + hold.middle + arms[0], arms[1], arms[2]];
        if self.lean != 0.0 {
            pose.extend([arms[1] * (self.lean * gone), arms[2] * (self.lean * gone)]);
        }
        pose
    }

    /// Straight on behind the end of a piece by so many millimetres, or straight ahead to its start: the outline goes on
    /// turning and growing. None when it would become a point there.
    pub fn beyond(&self, k: usize, end: bool, far: f64, reach: f64) -> Result<Option<Leg>> {
        let range = if end { [0.0, far] } else { [-far, 0.0] };
        self.straight_on(k, if end { 1.0 } else { 0.0 }, range, reach)
    }

    /// A straight piece that is longer by so many millimetres before its start and behind its end.
    pub fn longer(&self, k: usize, more: [f64; 2], reach: f64) -> Result<Option<Leg>> {
        self.straight_on(k, 0.0, [-more[0], self.road.stretches[k].piece.length + more[1]], reach)
    }

    /// Along the direction that the path has at a place, over a range of millimetres from there.
    fn straight_on(&self, k: usize, v: f64, [from, to]: [f64; 2], reach: f64) -> Result<Option<Leg>> {
        let stretch = &self.road.stretches[k];
        let (hold, spot, length) = (self.frames.at(k, v)?, stretch.spot(v)?, stretch.length(v));
        let stands = self.road.stands();
        if 1.0 + self.growth * (length + from - stands) / (self.road.length - stands) <= SAME {
            return Ok(None);
        }
        let pose = |v: f64| -> Result<Pose> {
            let along = from + (to - from) * v;
            Ok(self.posed(&hold, &Spot { point: spot.point + spot.way * along, ..spot }, length + along))
        };
        Ok(Some(match self.straight(&pose, reach)? {
            Some(leg) => leg,
            None => leg(Kind::Free, first_plane(&pose(0.0)?), followed(&pose, &[0.0, 1.0], reach)?, false),
        }))
    }

    /// The leg of a motion whose points all run straight and evenly.
    fn straight(&self, pose: &impl Fn(f64) -> Result<Pose>, reach: f64) -> Result<Option<Leg>> {
        let (first, end) = (pose(0.0)?, pose(1.0)?);
        let even = |v: f64| -> Pose { first.iter().zip(&end).map(|(a, b)| *a + (*b - *a) * v).collect() };
        if !agrees(pose, &even, reach)? {
            return Ok(None);
        }
        let lines: Vec<Spline> = first.iter().zip(&end).map(|(a, b)| line(*a, *b)).collect();
        let (sizes, by) = ([first[1].length(), end[1].length()], end[0] - first[0]);
        let even = |pose: &Pose| {
            let (x, y) = (pose[1], pose[2]);
            (x.length() - y.length()).abs() * reach <= ONE && x.dot(y).abs() * reach <= ONE * x.length()
        };
        let turned = (first[1] / sizes[0] - end[1] / sizes[1]).length() * reach > ONE;
        let kind = if even(&first) && even(&end) && !turned && self.lean == 0.0 {
            // Radii are counted from the outline itself
            Kind::Push { by, sizes: if (sizes[0] - sizes[1]).abs() * reach <= ONE { [sizes[0]; 2] } else { sizes } }
        } else {
            Kind::Free
        };
        let rigid = matches!(kind, Kind::Push { sizes, .. } if sizes[0] == sizes[1]);
        Ok(Some(leg(kind, first_plane(&first), lines, rigid)))
    }

    /// The ride on a piece of the path. `reach` is the greatest distance of the outline from the origin of its plane.
    pub fn leg(&self, k: usize, reach: f64) -> Result<Leg> {
        let stretch = &self.road.stretches[k];
        let pose = |v: f64| self.pose(k, v);
        if stretch.is_line()
            && let Some(leg) = self.straight(&pose, reach)?
        {
            return Ok(leg);
        }
        let first = pose(0.0)?;
        let start = first_plane(&first);
        if let (Curve::Circle { frame, .. }, 3) = (&stretch.piece.segment.curve, first.len()) {
            let segment = &stretch.piece.segment;
            let angle = segment.end - segment.start;
            let round = |v: f64| -> Pose {
                let turn = |p: Vec3| turned_by(frame.z, angle * v, p);
                vec![frame.origin + turn(first[0] - frame.origin), turn(first[1]), turn(first[2])]
            };
            if agrees(&pose, &round, reach)? {
                let curves = crate::skin::motion::turning(frame, angle, &start);
                return Ok(leg(Kind::Turn(*frame, angle), start, curves.to_vec(), true));
            }
            let from = segment.start_point();
            let aside = |v: f64| -> Pose {
                let to = segment.curve.point(segment.start + angle * v);
                vec![first[0] + (to - from), first[1], first[2]]
            };
            if agrees(&pose, &aside, reach)? {
                let curves = crate::skin::motion::shifted(&crate::skin::curves::evened(&segment.to_spline()), &start);
                return Ok(leg(Kind::Shift(segment.clone()), start, curves.to_vec(), true));
            }
        }
        let curves = followed(&pose, &stretch.stops, reach)?;
        Ok(leg(Kind::Free, start, curves, self.is_even() && self.is_stiff(k)?))
    }

    /// Do the axes keep their lengths on a piece?
    fn is_stiff(&self, k: usize) -> Result<bool> {
        let size = |v: f64| -> Result<[f64; 3]> { Ok(self.frames.at(k, v)?.axes.map(Vec3::length)) };
        let first = size(0.0)?;
        for v in [0.3, 0.7, 1.0] {
            let other = size(v)?;
            if (0..3).any(|i| (first[i] - other[i]).abs() > 1e-9 * first[i]) {
                return Ok(false);
            }
        }
        Ok(true)
    }
}

fn first_plane(pose: &Pose) -> Matrix {
    plane(pose[0], pose[1], pose[2])
}

/// Is a motion the same as another one?
fn agrees(pose: &impl Fn(f64) -> Result<Pose>, other: &impl Fn(f64) -> Pose, reach: f64) -> Result<bool> {
    for v in [0.0, 0.21, 0.5, 0.83, 1.0] {
        let (own, other) = (pose(v)?, other(v));
        let off = |i: usize| (own[i] - other[i]).length() * if i == 0 { 1.0 } else { reach };
        if (0..own.len()).map(off).sum::<f64>() > ONE {
            return Ok(false);
        }
    }
    Ok(true)
}

/// The plane goes on straight ahead by a vector.
pub(super) fn ahead(from: &Matrix, by: Vec3) -> Leg {
    let to = from.origin + by;
    let curves = vec![line(from.origin, to), line(from.x, from.x), line(from.y, from.y)];
    leg(Kind::Push { by, sizes: [from.x.length(); 2] }, *from, curves, true)
}

/// The plane turns around an axis.
pub(super) fn around(from: &Matrix, axis: &Frame, angle: f64) -> Leg {
    let curves = crate::skin::motion::turning(axis, angle.clamp(-TAU, TAU), from);
    leg(Kind::Turn(*axis, angle), *from, curves.to_vec(), true)
}

fn leg(kind: Kind, start: Matrix, curves: Vec<Spline>, rigid: bool) -> Leg {
    let mut curves = curves.into_iter();
    let mut next = || curves.next().unwrap_or_else(|| line(Vec3::ZERO, Vec3::ZERO));
    let ride = Ride { kind, start, curves: [next(), next(), next()], smooth: false };
    let lean = if curves.len() == 2 { curves.next().zip(curves.next()).map(|(x, y)| [x, y]) } else { None };
    Leg { ride, lean, rigid }
}

fn line(from: Vec3, to: Vec3) -> Spline {
    Spline { degree: 1, knots: vec![0.0, 0.0, 1.0, 1.0], points: vec![from, to], weights: Vec::new() }
}
