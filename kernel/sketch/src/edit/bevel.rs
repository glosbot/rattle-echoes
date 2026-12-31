// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Bevelled corners.

use super::corner::{longest, places};
use super::piece::{Run, at_length, turned_after};
use crate::plane::{REACH, TOUCH, given};
use crate::shapes::add;
use crate::{CurveKind, Drawing};
use geom::{Curve, Segment, angle_near};
use num::{Error, Result, Vec3};
use std::f64::consts::PI;

/// How large a bevel is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Bevel {
    /// So far from the corner it begins on the first curve and ends on the second one, measured along the curves.
    Distances(f64, f64),
    /// So far from the corner it begins on the first curve, measured along it, and there it has this angle, in radians,
    /// with the way back to the corner.
    Angle(f64, f64),
}

/// The part of a curve that stays, seen from the corner.
struct Leg {
    run: Run,
    curve: Curve,
    /// The parameter of the corner, and that of the end that stays.
    corner: f64,
    far: f64,
}

/// Cuts the corner of two curves off with a straight line and trims both back to it. Returns the number of the line,
/// which leads from the first curve to the second and shares its ends with them.
///
/// Each curve comes with a place near the part that stays. The place counts only where the curves cross; where they meet
/// in their ends, it can be the corner itself. Of several places where they meet the one nearest to both counts. Curves
/// that end before they meet go on as [`extend`](super::extend) says.
///
/// Refused: a size that leaves nothing of a curve, curves that run along each other at the corner, a closed curve, a
/// reference, and a crossing whose place lies on it.
pub fn bevel_corner(drawing: &mut Drawing, first: (u32, Vec3), second: (u32, Vec3), size: Bevel) -> Result<u32> {
    let (Bevel::Distances(a, b) | Bevel::Angle(a, b)) = size;
    if !(a > TOUCH && b > 0.0 && a <= REACH && b <= REACH) {
        return Err(Error::refused(format!("a corner cannot be bevelled by {size:?}")));
    }
    if first.0 == second.0 {
        return Err(Error::refused("a corner needs two different curves"));
    }
    given(first.1)?;
    given(second.1)?;
    let [one, two] = legs(drawing, first, second)?;
    let start = one.at(a)?;
    let end = match size {
        Bevel::Distances(_, b) => two.at(b)?,
        Bevel::Angle(_, angle) => aimed(&one, &two, start, angle)?,
    };
    if (one.curve.point(start) - two.curve.point(end)).length() <= TOUCH {
        return Err(Error::refused("a bevel would have no length"));
    }
    let start = one.cut(drawing, start)?;
    let end = two.cut(drawing, end)?;
    Ok(add(drawing, CurveKind::Line { start, end }))
}

fn legs(drawing: &Drawing, first: (u32, Vec3), second: (u32, Vec3)) -> Result<[Leg; 2]> {
    let runs = [Run::to_change(drawing, first.0)?, Run::to_change(drawing, second.0)?];
    if runs.iter().any(|run| run.closed || run.ends.is_none()) {
        return Err(Error::refused("a curve that goes around cannot be cut back by a bevel"));
    }
    let near = [first.1, second.1];
    let mut long = [runs[0].segment.clone(), runs[1].segment.clone()];
    let mut meet = places(&long[0], &long[1])?;
    let grown = meet.is_empty();
    if grown {
        long = [longest(&runs[0], &runs[1], true)?, longest(&runs[1], &runs[0], true)?];
        meet = places(&long[0], &long[1])?;
    }
    // Where a curve had to grow, the corner is the one that needs least of it.
    let away = |p: Vec3| {
        let far = |i: usize| (if grown { runs[i].point(runs[i].segment.nearest(p)) } else { near[i] } - p).length();
        far(0) + far(1)
    };
    let corner = meet.into_iter().min_by(|a, b| away(a.2).total_cmp(&away(b.2)));
    let (a, b, _) = corner.ok_or_else(|| Error::refused("the two curves have no corner, also when they go on"))?;
    let [one, two] = runs;
    let [c, d] = long;
    let legs = [Leg::of(one, c.curve, a, near[0])?, Leg::of(two, d.curve, b, near[1])?];
    let [u, v] = [&legs[0], &legs[1]].map(|leg| leg.away(leg.corner));
    if u.cross(v).length() <= 1e-7 {
        return Err(Error::refused("the two curves run along each other where they meet"));
    }
    Ok(legs)
}

impl Leg {
    fn of(run: Run, curve: Curve, corner: f64, near: Vec3) -> Result<Leg> {
        let Segment { start, end, .. } = run.segment;
        let place = curve.point(corner);
        let inside = |t: f64| Segment { curve: curve.clone(), start: t, end: corner }.length() > TOUCH;
        // On a round curve that had to grow, the corner may count as before the start or as behind the end.
        let corner = if curve.period().is_some() && corner > end && inside(end) {
            let before = corner - super::piece::WHOLE;
            if start - before < corner - end { before } else { corner }
        } else {
            corner
        };
        let far = if corner > start && inside(start) && corner < end && inside(end) {
            if (place - near).length() <= TOUCH {
                return Err(Error::refused(
                    "the curves cross, and the point on their crossing does not say which part stays",
                ));
            }
            let own = turned_after(&curve, run.segment.nearest(near), start);
            if (run.point(own) - place).length() <= TOUCH {
                return Err(Error::refused("the place beside a crossing does not say which part stays"));
            }
            if own < corner { start } else { end }
        } else if (corner - start).abs() < (corner - end).abs() {
            end
        } else {
            start
        };
        Ok(Leg { run, curve, corner, far })
    }

    /// The direction away from the corner at a parameter, with length 1.
    fn away(&self, t: f64) -> Vec3 {
        self.curve.tangent(t).unwrap_or(Vec3::ZERO) * (self.far - self.corner).signum()
    }

    fn at(&self, length: f64) -> Result<f64> {
        let t = at_length(&self.curve, self.corner, self.far, length);
        t.filter(|&t| Segment { curve: self.curve.clone(), start: t, end: self.far }.length() > TOUCH).ok_or_else(
            || Error::refused(format!("a bevel that takes {length} mm leaves nothing of curve {}", self.run.number)),
        )
    }

    /// Trims the curve back, or lets it go on, to a parameter, and gives the point there.
    fn cut(&self, drawing: &mut Drawing, t: f64) -> Result<u32> {
        let last = self.far < self.corner;
        let (start, end) = if last { (self.far, t) } else { (t, self.far) };
        drawing.move_end(&self.run, &Segment { curve: self.curve.clone(), start, end }, last, &mut Vec::new())
    }
}

/// Where the line that leaves the first curve at an angle meets the second one.
fn aimed(one: &Leg, two: &Leg, start: f64, angle: f64) -> Result<f64> {
    if angle >= PI {
        return Err(Error::refused("a bevel has an angle below half a turn"));
    }
    let place = one.curve.point(start);
    let back = -one.away(start);
    let side = back.cross(two.away(two.corner)).z.signum();
    let (sin, cos) = (side * angle).sin_cos();
    let direction = back * cos + Vec3::new(-back.y, back.x, 0.0) * sin;
    let (from, to) = (two.corner.min(two.far), two.corner.max(two.far));
    let kept = Segment { curve: two.curve.clone(), start: from, end: to };
    let (low, high) = kept.bounds();
    let reach = 2.0 * (low - place).length().max((high - place).length()) + 1.0;
    let ray = Segment { curve: Curve::Line { origin: place, direction }, start: 0.0, end: reach };
    let hits = places(&ray, &kept)?.into_iter().filter(|hit| hit.0 > TOUCH);
    let hit = hits
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|hit| if two.curve.period().is_some() { angle_near(hit.1, (from + to) / 2.0) } else { hit.1 });
    let left = |t: &f64| Segment { curve: two.curve.clone(), start: *t, end: two.far }.length() > TOUCH;
    hit.filter(left)
        .ok_or_else(|| Error::refused(format!("a bevel with an angle of {angle} does not reach the second curve")))
}
