// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Three axes that go along the path with the outline, for each way in which it can stand.
//!
//! The outline is fixed to these axes at the place where it stands and keeps its coordinates along them. They need not
//! have the length 1: when they grow, the outline does.

use super::rail::Rail;
use super::road::{Road, Spot, Stretch};
use super::ways::{Fit, PathCorners, Stand, Ways};
use crate::skin::motion::{STRAIGHT, angle, corner, turned_by};
use crate::skin::ring::SMOOTH;
use crate::skin::turned;
use geom::{Curve, Surface};
use num::{Error, Result, Vec3};
use std::f64::consts::PI;

pub(super) type Axes = [Vec3; 3];

/// How exactly axes of length 1 are known that are carried along a bent path.
const EXACT: f64 = 1e-13;

/// Places of a path this close together, for each millimetre from the origin, are one but for the rounding.
const ONE_PLACE: f64 = 1e-10;

/// Between two knots of a path the axes are kept at so many places, and carried on from the nearest one.
const MARKS: usize = 16;

/// The axes and the point from which the outline is measured, as seen from the point of the path.
#[derive(Clone, Copy)]
pub(super) struct Hold {
    pub axes: Axes,
    pub middle: Vec3,
}

enum Kind<'a> {
    /// The axes at places of each piece.
    Across(Vec<Vec<(f64, Axes)>>),
    Parallel,
    Upright(Vec3),
    Bent,
    Guide(Rail, Fit),
    Guides(Box<[Rail; 2]>, Fit),
    Face(&'a Surface),
}

pub(super) struct Frames<'a> {
    road: &'a Road,
    kind: Kind<'a>,
}

impl<'a> Frames<'a> {
    pub fn new(road: &'a Road, ways: &Ways<'a>, keeps_direction: bool) -> Result<Frames<'a>> {
        if keeps_direction && ways.stand != Stand::Across {
            return Err(Error::refused("an outline that keeps its direction cannot follow anything else"));
        }
        let kind = match ways.stand {
            Stand::Across if keeps_direction => Kind::Parallel,
            Stand::Across => Kind::Across(across(road, ways.corners)?),
            Stand::Upright(up) => {
                Kind::Upright(up.unit().ok_or_else(|| Error::argument("the upright direction has no length"))?)
            }
            Stand::Bent => Kind::Bent,
            Stand::Guide { curve, fit, even } => Kind::Guide(Rail::new(curve, road, even, "the guide")?, fit),
            Stand::Guides { fit: Fit::Turn, .. } => {
                return Err(Error::refused("between two guides the outline has to be stretched or to grow"));
            }
            Stand::Guides { curves: [one, two], fit } => {
                let rails =
                    [Rail::new(one, road, false, "the first guide")?, Rail::new(two, road, false, "the second guide")?];
                Kind::Guides(Box::new(rails), fit)
            }
            Stand::Face(surface) => Kind::Face(surface),
        };
        Ok(Frames { road, kind })
    }

    /// Do the axes depend on what lies behind them, and not only on the place?
    pub fn is_carried(&self) -> bool {
        matches!(self.kind, Kind::Across(_))
    }

    pub fn at(&self, k: usize, v: f64) -> Result<Hold> {
        let stretch = &self.road.stretches[k];
        let spot = stretch.spot(v)?;
        let middle = Vec3::ZERO;
        let beside = |out: Vec3, what: &str| {
            let out = out - spot.way * out.dot(spot.way);
            out.unit().filter(|_| out.length() > 1e-9).ok_or_else(|| Error::refused(what.to_string()))
        };
        let axes = match &self.kind {
            Kind::Across(marks) => {
                let marks = &marks[k];
                let (from, axes) = marks[marks.partition_point(|mark| mark.0 <= v).max(1) - 1];
                carried(stretch, axes, from, v)?
            }
            Kind::Parallel => [Vec3::X, Vec3::Y, Vec3::Z],
            Kind::Upright(up) => {
                let ahead = spot.way - *up * spot.way.dot(*up);
                let ahead = ahead.unit().filter(|_| ahead.length() > 1e-6);
                let text = "the path runs along the direction around which the outline should turn";
                let ahead = ahead.ok_or_else(|| Error::refused(text))?;
                [ahead, up.cross(ahead), *up]
            }
            Kind::Bent => {
                let sharp = spot.bend.length() / spot.speed;
                let out = spot.bend.unit().filter(|_| sharp * self.road.length > 1e-6);
                let out = out.ok_or_else(|| Error::refused("the path is straight, so there is no bend to follow"))?;
                [spot.way, out, spot.way.cross(out)]
            }
            Kind::Guide(rail, fit) => {
                let gap = rail.meet(self.road, k, v)? - spot.point;
                let out = beside(gap, "the guide touches the path, so it gives no direction")?;
                held(&spot, out, gap.dot(out), *fit)
            }
            Kind::Guides(rails, fit) => {
                let [one, two] = [rails[0].meet(self.road, k, v)?, rails[1].meet(self.road, k, v)?];
                let gap = two - one;
                let out = beside(gap, "the two guides touch each other")?;
                return Ok(Hold { axes: held(&spot, out, gap.dot(out), *fit), middle: (one + two) / 2.0 - spot.point });
            }
            Kind::Face(surface) => {
                let foot = surface.nearest(spot.point);
                let normal = surface.normal(foot.u, foot.v);
                let normal =
                    normal.ok_or_else(|| Error::refused("the guiding surface has no normal beside the path"))?;
                let out = beside(normal, "the path runs straight out of the guiding surface")?;
                [spot.way, out, spot.way.cross(out)]
            }
        };
        Ok(Hold { axes, middle })
    }

    /// The axes behind the corner before piece k as the ones at the end of the piece before would be there.
    pub fn passed(&self, k: usize, before: Hold, corners: PathCorners) -> Result<Hold> {
        let turns = self.is_carried() && corners != PathCorners::Carried;
        let Some((one, two)) = self.road.corner(k)?.filter(|_| turns) else { return Ok(before) };
        Ok(Hold { axes: before.axes.map(|axis| turned(one, two, axis)), ..before })
    }
}

/// The axes of an outline that points along `out` to something this far away.
fn held(spot: &Spot, out: Vec3, far: f64, fit: Fit) -> Axes {
    let side = spot.way.cross(out);
    match fit {
        Fit::Turn => [spot.way, out, side],
        Fit::Stretch => [spot.way, out * far, side],
        Fit::Scale => [spot.way * far, out * far, side * far],
    }
}

/// The axes that never turn around the path more than it asks for, at places of each piece.
fn across(road: &Road, corners: PathCorners) -> Result<Vec<Vec<(f64, Axes)>>> {
    let mut axes = [Vec3::X, Vec3::Y, Vec3::Z];
    let mut all = Vec::new();
    for (k, stretch) in road.stretches.iter().enumerate() {
        if k > 0
            && let Some((one, two)) = road.corner(k)?
        {
            let sharp = angle(one, two);
            if sharp > PI - SMOOTH {
                return Err(Error::refused("the path goes back the way it came"));
            }
            if sharp > 0.0 && (corners != PathCorners::Carried || sharp < STRAIGHT) {
                axes = axes.map(|axis| turned(one, two, axis));
            }
        }
        let mut marks = vec![(0.0, axes)];
        for ends in stretch.stops.windows(2) {
            let count = if let Curve::Spline(_) = stretch.piece.segment.curve { MARKS } else { 1 };
            for i in 1..=count {
                let (from, axes) = marks[marks.len() - 1];
                let to = if i == count { ends[1] } else { ends[0] + (ends[1] - ends[0]) * i as f64 / count as f64 };
                marks.push((to, carried(stretch, axes, from, to)?));
            }
        }
        axes = marks[marks.len() - 1].1;
        all.push(marks);
    }
    Ok(all)
}

/// The axes at another place of a piece. They follow its direction, but never turn around it.
fn carried(stretch: &Stretch, axes: Axes, from: f64, to: f64) -> Result<Axes> {
    let segment = &stretch.piece.segment;
    match &segment.curve {
        _ if from == to => return Ok(axes),
        Curve::Line { .. } => return Ok(axes),
        Curve::Circle { frame, .. } => {
            let angle = (segment.end - segment.start) * (to - from);
            return Ok(axes.map(|axis| turned_by(frame.z, angle, axis)));
        }
        _ => {}
    }
    let mut last: Option<Axes> = None;
    let mut steps = 1;
    while steps <= 4096 {
        let mut next = axes;
        let mut here = stretch.spot(from)?;
        for i in 1..=steps {
            let there = stretch.spot(if i == steps { to } else { from + (to - from) * i as f64 / steps as f64 })?;
            next = reflected(next, &here, &there);
            here = there;
        }
        // The error falls with the fourth power of the step
        let better = last.map(|last| [0, 1, 2].map(|i| next[i] + (next[i] - last[i]) / 15.0));
        if let Some(last) = last
            && (0..3).all(|i| (next[i] - last[i]).length() <= 15.0 * EXACT * steps as f64)
        {
            return Ok(better.unwrap_or(next));
        }
        last = Some(next);
        steps *= 2;
    }
    Err(Error::refused("the path is too rough to be followed"))
}

/// Two mirrors take one place of a path into the next one, and all directions with it. On a path in a plane that is
/// exact. After Wang, Jüttler, Zheng and Liu, "Computation of Rotation Minimizing Frames", 2008.
fn reflected(axes: Axes, from: &Spot, to: &Spot) -> Axes {
    let mirror = |v: Vec3, normal: Vec3| {
        let square = normal.dot(normal);
        if square > 0.0 { v - normal * (2.0 * normal.dot(v) / square) } else { v }
    };
    let first = to.point - from.point;
    if first.length() <= ONE_PLACE * (1.0 + to.point.length()) {
        // Between two places as close together as this only the rounding gives a direction
        return axes.map(|axis| turned(from.way, to.way, axis));
    }
    let second = to.way - mirror(from.way, first);
    axes.map(|axis| mirror(mirror(axis, first), second))
}

/// The corner before a piece, when it is more than a smooth joint.
pub(super) fn sharp(road: &Road, k: usize) -> Result<Option<(Vec3, Vec3, f64)>> {
    let Some((one, two)) = road.corner(k)? else { return Ok(None) };
    let turn = angle(one, two);
    if turn > PI - SMOOTH {
        return Err(Error::refused("the path goes back the way it came"));
    }
    if !turn.is_finite() {
        return Err(corner(turn));
    }
    Ok(Some((one, two, turn)))
}
