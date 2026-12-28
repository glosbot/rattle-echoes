// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What all changes of a curve have in common: how it runs, where it ends, and how it becomes shorter or longer.

use crate::plane::{TOUCH, is_level};
use crate::solver::Entity;
use crate::{CurveKind, Drawing};
use geom::{Curve, Segment, angle_near};
use num::{Error, Result, Vec3};
use std::f64::consts::TAU;

/// A drawn curve, walked with a rising parameter.
#[derive(Clone)]
pub(crate) struct Run {
    pub number: u32,
    pub segment: Segment,
    /// The points where it begins and ends. None for a whole circle, a whole ellipse and a spline that goes around. An
    /// arc that is a whole circle and an exact curve that comes back to its start have the same point twice.
    pub ends: Option<[u32; 2]>,
    /// It comes back to where it begins.
    pub closed: bool,
}

/// An end of a curve.
pub(crate) struct End {
    pub point: u32,
    pub place: Vec3,
    /// The direction in which the curve would go on, with length 1.
    pub outwards: Vec3,
}

pub(crate) struct Ends([End; 2]);

impl Ends {
    /// The end that is nearer to a place, the last one when both are equally near.
    pub fn near(self, place: Vec3) -> End {
        let [first, last] = self.0;
        if (first.place - place).length() < (last.place - place).length() { first } else { last }
    }
}

/// Both ends of a curve. Refused for a curve that goes around.
pub(crate) fn ends_of(drawing: &Drawing, curve: u32) -> Result<Ends> {
    let run = Run::of(drawing, curve)?;
    let Some(points) = run.ends.filter(|_| !run.closed) else {
        return Err(Error::refused("a curve that goes around has no end"));
    };
    let end = |last: bool| -> Result<End> {
        let t = if last { run.segment.end } else { run.segment.start };
        let way = run.segment.curve.tangent(t).ok_or_else(|| Error::refused("a curve has no direction at its end"))?;
        let outwards = if last { way } else { -way };
        Ok(End { point: points[usize::from(last)], place: run.segment.curve.point(t), outwards })
    };
    Ok(Ends([end(false)?, end(true)?]))
}

impl Run {
    pub fn of(drawing: &Drawing, curve: u32) -> Result<Run> {
        let mut segment = drawing.segment(curve)?;
        let mut ends = match &drawing.curves[curve as usize].kind {
            CurveKind::Line { start, end }
            | CurveKind::Exact { start, end, .. }
            | CurveKind::Arc { start, end, .. } => Some([*start, *end]),
            CurveKind::Ellipse { ends, .. } => *ends,
            CurveKind::Fitted { points, closed: false, .. } | CurveKind::Control { points, closed: false, .. } => {
                points.first().zip(points.last()).map(|(&start, &end)| [start, end])
            }
            _ => None,
        };
        if segment.end < segment.start {
            segment = segment.reversed();
            ends = ends.map(|[start, end]| [end, start]);
        }
        let closed = (segment.end_point() - segment.start_point()).length() <= TOUCH
            && segment.curve.period().is_none_or(|period| segment.end - segment.start > period / 2.0)
            && !matches!(segment.curve, Curve::Line { .. });
        Ok(Run { number: curve, segment, ends, closed })
    }

    /// The same for a curve that is to be changed: a reference follows its body, and only flat curves can be cut.
    pub fn to_change(drawing: &Drawing, curve: u32) -> Result<Run> {
        let run = Run::of(drawing, curve)?;
        if drawing.curves[curve as usize].reference {
            return Err(Error::refused("a curve that follows a body cannot be trimmed"));
        }
        if !is_level(&run.segment) && !matches!(run.segment.curve, Curve::Line { .. }) {
            return Err(Error::missing("changing a curve that leaves the plane of the sketch", "sketch"));
        }
        Ok(run)
    }

    pub fn point(&self, t: f64) -> Vec3 {
        self.segment.curve.point(t)
    }

    /// The length between two parameters, in millimetres.
    pub fn between(&self, from: f64, to: f64) -> f64 {
        Segment { curve: self.segment.curve.clone(), start: from, end: to }.length()
    }

    /// How far beyond its end, or before its start, the curve goes on by itself without coming back.
    pub fn room(&self) -> f64 {
        self.segment.curve.period().map_or(f64::INFINITY, |period| period - (self.segment.end - self.segment.start))
    }
}

/// A round curve with an angle moved by whole turns so that it begins just after `low`.
pub(crate) fn turned_after(curve: &Curve, t: f64, low: f64) -> f64 {
    match curve.period() {
        Some(period) => low + (t - low).rem_euclid(period),
        None => t,
    }
}

impl Drawing {
    /// The shape of a piece of a drawn curve. `piece` runs with a rising parameter from the point `start` to the point
    /// `end`, on the curve of the drawn one or on what it goes on to.
    pub(crate) fn kind_of(&self, curve: u32, piece: Segment, [start, end]: [u32; 2]) -> CurveKind {
        match &self.curves[curve as usize].kind {
            CurveKind::Line { .. } => CurveKind::Line { start, end },
            CurveKind::Circle { centre, .. } | CurveKind::Arc { centre, .. } => {
                CurveKind::Arc { centre: *centre, start, end }
            }
            CurveKind::Ellipse { centre, major, minor, .. } => {
                CurveKind::Ellipse { centre: *centre, major: *major, minor: *minor, ends: Some([start, end]) }
            }
            _ => CurveKind::Exact { curve: piece, start, end },
        }
    }

    /// Moves one end of a run to another parameter of its curve, and gives the number of its point there.
    pub(crate) fn move_end(&mut self, run: &Run, segment: &Segment, last: bool, gone: &mut Vec<Entity>) -> Result<u32> {
        let Some(mut ends) = run.ends else {
            return Err(Error::broken(format!("curve {} has no ends", run.number)));
        };
        let place = if last { segment.end_point() } else { segment.start_point() };
        let old = ends[usize::from(last)];
        if self.uses(old) == 1 && ends[0] != ends[1] {
            self.points[old as usize] = place;
        } else {
            ends[usize::from(last)] = self.point(place);
        }
        self.reshape(run.number, segment.clone(), ends, gone);
        Ok(ends[usize::from(last)])
    }

    /// Gives a curve the shape of a piece between two points, and takes out the points that nothing needs any more.
    pub(crate) fn reshape(&mut self, curve: u32, piece: Segment, ends: [u32; 2], gone: &mut Vec<Entity>) {
        self.become_kind(curve, self.kind_of(curve, piece, ends), gone);
    }

    /// Gives a curve another shape, and takes out the points that nothing needs any more.
    pub(crate) fn become_kind(&mut self, curve: u32, kind: CurveKind, gone: &mut Vec<Entity>) {
        let mut before = self.curves[curve as usize].kind.points();
        self.curves[curve as usize].kind = kind;
        before.sort_unstable();
        before.dedup();
        before.retain(|&point| self.uses(point) == 0);
        self.gone.extend(&before);
        gone.extend(before.into_iter().map(|point| Entity::Point(point as usize)));
    }

    /// Draws a piece of a curve beside it, of the same sort.
    pub(crate) fn draw_piece(&mut self, curve: u32, piece: Segment, ends: [u32; 2]) -> u32 {
        let kind = self.kind_of(curve, piece, ends);
        self.curves.push(crate::Curve { kind, ..self.curves[curve as usize].clone() });
        self.curves.len() as u32 - 1
    }
}

/// The parameter at a length along a curve from another parameter, forwards or backwards. The length has to be on the
/// piece between `from` and `limit`; `None` when it is not.
pub(crate) fn at_length(curve: &Curve, from: f64, limit: f64, length: f64) -> Option<f64> {
    let way = limit - from;
    match curve {
        Curve::Line { .. } => (length < way.abs()).then(|| from + length * way.signum()),
        Curve::Circle { radius, .. } => (length < way.abs() * radius).then(|| from + length / radius * way.signum()),
        _ => {
            let gap = |t: f64| {
                let done = Segment { curve: curve.clone(), start: from, end: t }.length() - length;
                (done, curve.derivatives(t)[1].length() * way.signum())
            };
            if gap(limit).0 <= 0.0 { None } else { num::root(gap, from, limit) }
        }
    }
}

/// The parameter of the place on a piece that is nearest to a point, for a round curve within the piece.
pub(crate) fn nearest_on(segment: &Segment, p: Vec3) -> f64 {
    let t = segment.nearest(p);
    if segment.curve.period().is_some() {
        angle_near(t, (segment.start + segment.end) / 2.0).clamp(segment.start, segment.end)
    } else {
        t
    }
}

/// A whole turn of a round curve.
pub(crate) const WHOLE: f64 = TAU;
