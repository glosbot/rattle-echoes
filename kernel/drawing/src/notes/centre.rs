// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Centre lines and centre marks (ISO 128-2): long dashes with dots that cross in a centre as dashes.

use super::arrow::{angle_of, left, unit};
use super::measure::{round_of, straight_of};
use super::{Style, TINY, places};
use crate::ink::{Ink, Pen};
use geom::{Curve, Segment};
use num::{Error, Result, Vec2};
use std::f64::consts::TAU;

/// Half the length of the dash that crosses in a centre, in millimetres.
const DASH: f64 = 2.0;
/// The gap between that dash and the arms.
const GAP: f64 = 1.0;

/// The cross of a centre mark: a short dash each way through the centre and the arms after a gap, each a stroke of its
/// own, so that dashes cross there. A small mark is two whole strokes.
fn cross(centre: Vec2, angle: f64, reach: f64) -> Ink {
    let mut ink = Ink::default();
    for way in [unit(angle), left(unit(angle))] {
        if reach < DASH + GAP + 2.0 {
            ink.line(centre - way * reach, centre + way * reach, Pen::Centre);
        } else {
            ink.line(centre - way * DASH, centre + way * DASH, Pen::Centre);
            for sign in [-1.0, 1.0] {
                ink.line(centre + way * (sign * (DASH + GAP)), centre + way * (sign * reach), Pen::Centre);
            }
        }
    }
    ink
}

/// The centre mark of a circle of this radius on paper: a cross at `angle` that goes a little past the circle.
pub fn centre_mark(centre: Vec2, radius: f64, angle: f64, style: &Style) -> Result<Ink> {
    style.check()?;
    places(&[centre])?;
    if !(radius > TINY && radius < 1e9 && angle.is_finite()) {
        return Err(Error::argument("a centre mark needs a radius above 0 and an angle"));
    }
    Ok(cross(centre, angle, radius + style.overshoot))
}

/// A centre line from one point to another that goes a little past both.
pub fn centre_line(from: Vec2, to: Vec2, style: &Style) -> Result<Ink> {
    style.check()?;
    places(&[from, to])?;
    let way = (to - from).unit().ok_or_else(|| Error::argument("a centre line needs two different points"))?;
    let mut ink = Ink::default();
    ink.line(from - way * style.overshoot, to + way * style.overshoot, Pen::Centre);
    Ok(ink)
}

/// The centre line along the middle of two straight lines: halfway between parallel ones, else in the half angle
/// between them. It is as long as the two reach along it.
pub fn centre_between(one: &Segment, two: &Segment, style: &Style) -> Result<Ink> {
    let [a, b] = straight_of(one)?;
    let [c, d] = straight_of(two)?;
    let (Some(u), Some(mut v)) = ((b - a).unit(), (d - c).unit()) else {
        return Err(Error::argument("a centre line needs two lines that have a length"));
    };
    if u.dot(v) < 0.0 {
        v = -v;
    }
    let (start, way) = if u.cross(v).abs() < 1e-9 {
        let across = (c - a).dot(left(u));
        if across.abs() < TINY {
            return Err(Error::argument("two lines on top of each other have no middle"));
        }
        (a + left(u) * (across / 2.0), u)
    } else {
        let vertex = a + u * ((c - a).cross(v) / u.cross(v));
        (vertex, unit(angle_of(u + v)))
    };
    let along = [a, b, c, d].map(|p| (p - start).dot(way));
    let low = along.into_iter().fold(f64::INFINITY, f64::min);
    let high = along.into_iter().fold(f64::NEG_INFINITY, f64::max);
    centre_line(start + way * low, start + way * high, style)
}

/// The circle on which the holes of a pattern stand, with a short line across it at each hole, and a mark in its middle.
/// Holes that are not on the circle are refused. All sizes are those on paper.
pub fn pitch_circle(centre: Vec2, radius: f64, holes: &[Vec2], hole_radius: f64, style: &Style) -> Result<Ink> {
    style.check()?;
    places(&[centre])?;
    places(holes)?;
    if !(radius > TINY && radius < 1e9 && hole_radius > TINY && hole_radius < 1e9) {
        return Err(Error::argument("a pitch circle and its holes have radii above 0"));
    }
    if holes.is_empty() {
        return Err(Error::argument("a pitch circle needs holes"));
    }
    let mut ink = cross(centre, 0.0, DASH + GAP);
    ink.circle(centre, radius, Pen::Centre);
    for &hole in holes {
        let out = hole - centre;
        if (out.length() - radius).abs() > 1e-6 * radius.max(1.0) {
            return Err(Error::refused("a hole of a pitch circle does not lie on it"));
        }
        let way = out / out.length();
        let reach = way * (hole_radius + style.overshoot);
        ink.line(hole - reach, hole + reach, Pen::Centre);
    }
    Ok(ink)
}

/// One mark for each place around which the visible arcs of the ink close a whole circle, as large as the largest one
/// there.
pub fn centre_marks_of(ink: &Ink, style: &Style) -> Result<Ink> {
    style.check()?;
    // Centre, radius and the covered pieces of each circle
    let mut circles: Vec<(Vec2, f64, Vec<[f64; 2]>)> = Vec::new();
    for stroke in &ink.strokes {
        if stroke.pen != Pen::Visible || !matches!(stroke.curve.curve, Curve::Circle { .. }) {
            continue;
        }
        let round = round_of(&stroke.curve)?;
        let from = round.from.rem_euclid(TAU);
        let pieces = [[from, from + round.sweep], [from - TAU, from + round.sweep - TAU]];
        let same = |c: &&mut (Vec2, f64, Vec<[f64; 2]>)| {
            (c.0 - round.centre).length() < 1e-4 && (c.1 - round.radius).abs() < 1e-4
        };
        match circles.iter_mut().find(same) {
            Some(found) => found.2.extend(pieces),
            None => circles.push((round.centre, round.radius, pieces.to_vec())),
        }
    }
    let mut marks: Vec<(Vec2, f64)> = Vec::new();
    for (centre, radius, mut pieces) in circles {
        pieces.sort_by(|a, b| a[0].total_cmp(&b[0]));
        // Covered from 0 to a full turn
        let mut end = 0.0;
        for [from, to] in pieces {
            if from <= end + 1e-4 {
                end = f64::max(end, to);
            }
        }
        if end < TAU - 1e-4 {
            continue;
        }
        match marks.iter_mut().find(|m| (m.0 - centre).length() < 1e-4) {
            Some(mark) => mark.1 = mark.1.max(radius),
            None => marks.push((centre, radius)),
        }
    }
    super::joined(marks.into_iter().map(|(centre, radius)| centre_mark(centre, radius, 0.0, style)))
}

/// The sign of symmetry on an axis (ISO 129-1): two short strokes across it, at one end of a half view.
pub fn symmetry_mark(at: Vec2, axis: f64, style: &Style) -> Result<Ink> {
    style.check()?;
    places(&[at])?;
    if !axis.is_finite() {
        return Err(Error::argument("the axis of a sign is an angle"));
    }
    let (along, across) = (unit(axis), left(unit(axis)));
    let mut ink = Ink::default();
    for sign in [-0.5, 0.5] {
        let middle = at + along * sign;
        ink.line(middle - across * 2.0, middle + across * 2.0, Pen::Thin);
    }
    Ok(ink)
}
