// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Curves written anew with another parameter, near the given one.

use crate::spline::basis::smooth_parts;
use crate::spline::curve::GAUSS;
use crate::spline::make::{through, through_around};
use crate::spline::net::{Rows, join, part};
use crate::{Curve, Segment, Spline};
use num::{Error, Result, Vec3};

/// A curve gets at most so many points between two kinks.
const MOST: usize = 1025;
/// A limit below this, in millimetres, is lost in the rounding of the points.
pub(super) const LEAST: f64 = 1e-9;

/// The error for what the splines refuse.
pub(super) fn refused(why: &'static str) -> Error {
    Error::refused(why)
}

/// Refuses a distance that nothing can keep.
pub(super) fn check_within(within: f64) -> Result<()> {
    if within.is_nan() || within < LEAST {
        return Err(Error::refused(format!("a largest distance of {within} mm; it has to be {LEAST} mm or more")));
    }
    Ok(())
}

/// The spline of degree 3 at most `within` millimetres beside the places of a function, at the same parameters. `parts`
/// holds both ends and the parameters of all kinks, rising. The knots are even between two kinks.
pub(super) fn near_curve(place: &dyn Fn(f64) -> Vec3, parts: &[f64], within: f64) -> Result<Spline> {
    check_within(within)?;
    let mut all: Option<Rows> = None;
    for pair in parts.windows(2) {
        let rows = refined(place, pair[0], pair[1], within, false)?;
        all = Some(match all {
            None => rows,
            Some(mut before) => {
                // The last point of one piece is the first of the next; there the knot counts three times
                before.knots.pop();
                before.knots.extend_from_slice(&rows.knots[4..]);
                before.net.extend_from_slice(&rows.net[1..]);
                before
            }
        });
    }
    let Some(rows) = all else { return Err(Error::refused("a curve without a length")) };
    Ok(Spline { degree: 3, knots: rows.knots, points: part(&rows.net, false).0, weights: Vec::new() })
}

/// The same for a closed curve without a kink: it is as smooth where it closes as everywhere.
pub(super) fn near_ring(place: &dyn Fn(f64) -> Vec3, from: f64, to: f64, within: f64) -> Result<Spline> {
    check_within(within)?;
    let rows = refined(place, from, to, within, true)?;
    Ok(Spline { degree: 3, knots: rows.knots, points: part(&rows.net, false).0, weights: Vec::new() })
}

fn refined(place: &dyn Fn(f64) -> Vec3, from: f64, to: f64, within: f64, ring: bool) -> Result<Rows> {
    if from.is_nan() || to.is_nan() || from >= to {
        return Err(Error::refused("a curve without a length"));
    }
    let mut steps = if ring { 8 } else { 4 };
    let mut reached = f64::INFINITY;
    while steps < MOST {
        let at = |i: usize, share: f64| from + (to - from) * ((i as f64 + share) / steps as f64);
        let places: Vec<f64> = (0..=steps).map(|i| if i == steps { to } else { at(i, 0.0) }).collect();
        let points: Vec<Vec3> = places.iter().map(|&t| place(t)).collect();
        let rows = if ring {
            through_around(&join(&points[..steps], &[]), 1, &places)
        } else {
            through(&join(&points, &[]), 1, &places, None, None)
        }
        .map_err(refused)?;
        reached = 0.0;
        for i in 0..steps {
            for share in [0.2, 0.5, 0.8] {
                let t = at(i, share);
                reached = reached.max((rows.at(t)[0][0].p - place(t)).length());
            }
        }
        // Between the places that are looked at it can be a little farther away
        if reached <= 0.8 * within {
            return Ok(rows);
        }
        steps *= 2;
    }
    Err(Error::refused(format!("a curve with {MOST} points is still {reached:.3e} mm beside the given one")))
}

/// The parameters between which a piece of a curve has no kink, from its lower end to its upper one.
pub(super) fn parts_of(segment: &Segment) -> Vec<f64> {
    let (low, high) = (segment.start.min(segment.end), segment.start.max(segment.end));
    let mut parts = vec![low];
    if let Curve::Spline(spline) = &segment.curve {
        parts.extend(smooth_parts(&spline.knots, spline.degree).into_iter().filter(|&t| low < t && t < high));
    }
    parts.push(high);
    parts
}

/// The curve from 0 to 1 whose parameter is the share of the length, at most `within` beside the piece.
pub(super) fn even_speed(segment: &Segment, within: f64) -> Result<Spline> {
    if matches!(segment.curve, Curve::Line { .. }) && segment.start != segment.end {
        let line = segment.to_spline();
        return Ok(Spline { knots: vec![0.0, 0.0, 1.0, 1.0], ..line });
    }
    let parts = parts_of(segment);
    let mut stops = vec![parts[0]];
    for pair in parts.windows(2) {
        let mut inner = vec![pair[0], pair[1]];
        if let Curve::Spline(spline) = &segment.curve {
            inner.extend(spline.knots.iter().filter(|&&t| pair[0] < t && t < pair[1]));
            inner.sort_by(f64::total_cmp);
            inner.dedup();
        }
        for step in inner.windows(2) {
            stops.extend(
                (1..=16).map(|i| if i == 16 { step[1] } else { step[0] + (step[1] - step[0]) * i as f64 / 16.0 }),
            );
        }
    }
    let speed = |t: f64| segment.curve.derivatives(t)[1].length();
    let long = |from: f64, to: f64| {
        let (middle, half) = ((from + to) * 0.5, (to - from) * 0.5);
        GAUSS.iter().map(|&(x, w)| w * (speed(middle - half * x) + speed(middle + half * x))).sum::<f64>() * half
    };
    let mut lengths = vec![0.0];
    for pair in stops.windows(2) {
        lengths.push(lengths[lengths.len() - 1] + long(pair[0], pair[1]));
    }
    let whole = lengths[lengths.len() - 1];
    if whole.is_nan() || whole <= 1e-9 {
        return Err(Error::refused("a curve without a length"));
    }
    let back = segment.start > segment.end;
    let place = |share: f64| {
        let wanted = whole * if back { 1.0 - share } else { share };
        let step = lengths.partition_point(|&length| length <= wanted).clamp(1, stops.len() - 1);
        let (mut low, mut high) = (stops[step - 1], stops[step]);
        let begin = low;
        let mut t = low + (high - low) * (wanted - lengths[step - 1]) / (lengths[step] - lengths[step - 1]).max(1e-300);
        for _ in 0..60 {
            let off = lengths[step - 1] + long(begin, t) - wanted;
            if off.abs() <= 1e-14 * whole {
                break;
            }
            if off > 0.0 {
                high = t
            } else {
                low = t
            }
            let next = t - off / speed(t);
            t = if low < next && next < high { next } else { (low + high) * 0.5 };
        }
        segment.curve.point(t.clamp(stops[0], stops[stops.len() - 1]))
    };
    let mut kinks: Vec<f64> = parts
        .iter()
        .map(|&part| {
            let share = lengths[stops.partition_point(|&stop| stop < part).min(lengths.len() - 1)] / whole;
            if back { 1.0 - share } else { share }
        })
        .collect();
    kinks.sort_by(f64::total_cmp);
    let last = kinks.len() - 1;
    (kinks[0], kinks[last]) = (0.0, 1.0);
    near_curve(&place, &kinks, within)
}
