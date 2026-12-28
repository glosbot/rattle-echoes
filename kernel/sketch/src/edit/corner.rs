// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Rounded corners between any two curves.

use super::piece::{Run, WHOLE, turned_after};
use crate::plane::TOUCH;
use crate::shapes::add;
use crate::shapes::touch::{Demand, Round, circles};
use crate::{CurveKind, Drawing};
use geom::Segment;
use geom::crossing::curve_and_curve;
use num::{Error, Result, Vec3};
use std::f64::consts::PI;

/// A line goes on over so many times the size of the figure to meet the other curve.
const FAR: f64 = 100.0;

/// One of the two curves, with what it could be if it were longer.
struct Side {
    run: Run,
    near: Vec3,
    /// The curve with what lies beyond both ends; the curve itself when nothing may be added.
    long: Segment,
}

/// A rounding that is possible.
struct Fit {
    round: Round,
    /// For each side the piece that stays, and whether its last end was moved. None for a closed curve, which stays whole.
    kept: [Option<(Segment, bool)>; 2],
    /// Counter-clockwise from the first side to the second.
    left: bool,
    /// How far the places that the caller named lie from what stays, and from where the arc begins.
    apart: [f64; 2],
}

/// `round_corner` for curves of all kinds: see there.
pub(crate) fn round(drawing: &mut Drawing, first: (u32, Vec3), second: (u32, Vec3), radius: f64) -> Result<u32> {
    let (sides, corner) = sides(drawing, first, second)?;
    let demands = [Demand::Touches(&sides[0].long), Demand::Touches(&sides[1].long), Demand::Radius(radius)];
    let mut fits: Vec<Fit> = circles(&demands)?.into_iter().filter_map(|round| fit(&sides, round)).collect();
    // The arc cuts the corner off. One that leaves it on a curve rounds another corner of the same two curves.
    if let Some(corner) = corner {
        let has = |piece: &Segment| (piece.curve.point(piece.nearest(corner)) - corner).length() <= TOUCH;
        fits.retain(|fit| !fit.kept.iter().flatten().any(|(piece, _)| has(piece)));
    }
    fits.sort_by(|a, b| a.apart[0].total_cmp(&b.apart[0]));
    let Some(least) = fits.first().map(|fit| fit.apart[0]) else {
        return Err(Error::refused(format!(
            "no arc with a radius of {radius} mm fits into the corner and leaves something of both curves"
        )));
    };
    fits.retain(|fit| fit.apart[0] <= least + TOUCH);
    fits.sort_by(|a, b| a.apart[1].total_cmp(&b.apart[1]));
    if let [a, b, ..] = &fits[..]
        && b.apart[1] - a.apart[1] <= TOUCH
    {
        return Err(Error::refused("two arcs fit equally well, and the places do not say which one is meant"));
    }
    let Fit { round, kept, left, .. } = fits.swap_remove(0);
    let mut ends = [0; 2];
    for ((side, kept), (end, touch)) in sides.iter().zip(&kept).zip(ends.iter_mut().zip(&round.touches)) {
        *end = match kept {
            Some((segment, last)) => drawing.move_end(&side.run, segment, *last, &mut Vec::new())?,
            None => drawing.point(touch.point),
        };
    }
    let centre = drawing.point(round.centre);
    let [start, end] = if left { ends } else { [ends[1], ends[0]] };
    Ok(add(drawing, CurveKind::Arc { centre, start, end }))
}

/// Both curves, as long as they may become: only curves that do not meet yet go on beyond their ends. And the place where
/// they meet already; of several the one nearest to both named places.
fn sides(drawing: &Drawing, first: (u32, Vec3), second: (u32, Vec3)) -> Result<([Side; 2], Option<Vec3>)> {
    let runs = [Run::to_change(drawing, first.0)?, Run::to_change(drawing, second.0)?];
    let near = [first.1, second.1];
    let meet = places(&runs[0].segment, &runs[1].segment)?;
    for (run, near) in runs.iter().zip(near) {
        let inside = |p: Vec3| {
            run.closed
                || [run.segment.start_point(), run.segment.end_point()].iter().all(|end| (*end - p).length() > TOUCH)
        };
        if meet.iter().any(|&(_, _, p)| (p - near).length() <= TOUCH && inside(p)) {
            return Err(Error::refused(
                "the curves cross, and the point on their crossing does not say which part stays",
            ));
        }
    }
    let longer = meet.is_empty();
    let far = |p: &Vec3| (*p - near[0]).length() + (*p - near[1]).length();
    let corner = meet.iter().map(|&(_, _, p)| p).min_by(|a, b| far(a).total_cmp(&far(b)));
    let [one, two] = runs;
    let long = [longest(&one, &two, longer)?, longest(&two, &one, longer)?];
    let [a, b] = long;
    Ok(([Side { run: one, near: near[0], long: a }, Side { run: two, near: near[1], long: b }], corner))
}

/// Where two pieces meet: the parameters of both and the place.
pub(super) fn places(one: &Segment, two: &Segment) -> Result<Vec<(f64, f64, Vec3)>> {
    let common = curve_and_curve(one, two).map_err(Error::refused)?;
    if !common.along.is_empty() {
        return Err(Error::refused("two curves that lie on each other have no corner"));
    }
    Ok(common.places.iter().map(|place| (place.t, place.other_t, place.point)).collect())
}

/// The run with what lies beyond its ends when it may become `longer`.
pub(super) fn longest(run: &Run, other: &Run, longer: bool) -> Result<Segment> {
    if !longer || run.closed || run.ends.is_none() {
        return Ok(run.segment.clone());
    }
    if run.segment.curve.period().is_some() {
        return Ok(Segment { end: run.segment.start + WHOLE, ..run.segment.clone() });
    }
    let (low, high) = other.segment.bounds();
    let from = run.segment.start_point();
    let size = [low, high, run.segment.end_point()].iter().fold(1.0, |size: f64, p| size.max((*p - from).length()));
    let (_, curve) = run.beyond(true, FAR * size)?;
    let ahead = Run { segment: Segment { curve, ..run.segment.clone() }, ..run.clone() };
    let far = |last: bool| ahead.beyond(last, FAR * size);
    // The second step keeps the parameters of the first, but its spline has to know the longer end.
    if let geom::Curve::Spline(spline) = &ahead.segment.curve {
        let whole = Run { segment: Segment { end: spline.domain().1, ..ahead.segment.clone() }, ..ahead.clone() };
        let (piece, curve) = whole.beyond(false, 0.0)?;
        return Ok(Segment { curve, start: piece.start, end: whole.segment.end });
    }
    let ((before, _), (behind, _)) = (far(false)?, far(true)?);
    Ok(Segment { curve: ahead.segment.curve, start: before.start, end: behind.end })
}

/// How a circle that touches both curves can round a corner, if it can: the arc turns by less than half a turn, and the
/// curves go on from its ends without a corner.
fn fit(sides: &[Side; 2], round: Round) -> Option<Fit> {
    let [one, two] = round.touches[..] else { return None };
    let away = one.point - round.centre;
    let other = two.point - round.centre;
    let turn = away.cross(other).z.atan2(away.dot(other));
    let left = turn > 0.0;
    if turn.abs() < 1e-9 || turn.abs() > PI - 1e-9 {
        return None;
    }
    // The direction in which the arc runs at a place on it.
    let along = |out: Vec3| Vec3::new(-out.y, out.x, 0.0) * if left { 1.0 } else { -1.0 };
    let (kept_one, a) = sides[0].keep(one.t, one.point, -along(away))?;
    let (kept_two, b) = sides[1].keep(two.t, two.point, along(other))?;
    Some(Fit { round, kept: [kept_one, kept_two], left, apart: [a[0] + b[0], a[1] + b[1]] })
}

type Kept = (Option<(Segment, bool)>, [f64; 2]);

impl Side {
    /// The piece of the curve that leads from a place on it into a direction, and how far the named place lies from the
    /// piece and from the place. None when nothing is left of the curve there, or when it would have to be longer than
    /// it may.
    fn keep(&self, t: f64, place: Vec3, way: Vec3) -> Option<Kept> {
        let Segment { start, end, .. } = self.run.segment;
        let curve = &self.long.curve;
        let forwards = curve.tangent(t)?.dot(way) > 0.0;
        let from = (self.near - place).length();
        if self.run.closed || self.run.ends.is_none() {
            let far = (self.run.point(self.run.segment.nearest(self.near)) - self.near).length();
            // A circle stays whole, but the arc shall go on into the part that was named.
            let ahead = (self.near - place).dot(way);
            return Some((None, [far + if ahead < 0.0 { from } else { 0.0 }, from]));
        }
        let segment = if forwards {
            let from = if curve.period().is_some() { end - (end - t).rem_euclid(WHOLE) } else { t };
            Segment { curve: curve.clone(), start: from, end }
        } else {
            Segment { curve: curve.clone(), start, end: turned_after(curve, t, start) }
        };
        if segment.end <= segment.start || segment.length() <= TOUCH {
            return None;
        }
        let meets = self.long.start == start && self.long.end == end;
        let longer = |from: f64, to: f64| Segment { curve: curve.clone(), start: from, end: to }.length() > TOUCH;
        if meets
            && (segment.start < start && longer(segment.start, start) || segment.end > end && longer(end, segment.end))
        {
            return None;
        }
        let far = (segment.curve.point(segment.nearest(self.near)) - self.near).length();
        Some((Some((segment, !forwards)), [far, from]))
    }
}
