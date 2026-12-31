// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Curves in the plane of a drawing: their boxes, and where they cross.

use geom::crossing::{Common, Meeting};
use geom::{Curve, Segment};
use num::{Error, Result, Vec2, Vec3, root};

/// So many places of each stretch of a spline are looked at to find where it turns back.
const LOOKS: usize = 8;

/// The lower left and the upper right corner of the box around a curve in the plane z = 0.
pub fn bounds(curve: &Segment) -> [Vec2; 2] {
    let high =
        |way: Vec3| turns(curve, way).into_iter().map(|t| curve.curve.point(t).dot(way)).fold(f64::MIN, f64::max);
    [Vec2::new(-high(-Vec3::X), -high(-Vec3::Y)), Vec2::new(high(Vec3::X), high(Vec3::Y))]
}

/// The parameters at which a curve can be farthest along a direction: both ends, and where it runs at right angles to it.
pub fn turns(curve: &Segment, way: Vec3) -> Vec<f64> {
    let (low, high) = (curve.start.min(curve.end), curve.start.max(curve.end));
    let mut found = vec![curve.start, curve.end];
    match &curve.curve {
        Curve::Line { .. } => {}
        Curve::Circle { frame, radius: major } | Curve::Ellipse { frame, major, .. } => {
            let minor = if let Curve::Ellipse { minor, .. } = &curve.curve { minor } else { major };
            let top = (frame.y.dot(way) * minor).atan2(frame.x.dot(way) * major);
            let half = std::f64::consts::PI;
            let first = ((low - top) / half).ceil();
            let more = (0..).map(|k| top + (first + f64::from(k)) * half).take_while(|t| *t <= high);
            // A piece may go around many times, and then all its turns are the same places
            found.extend(more.take(3));
        }
        Curve::Spline(spline) => {
            let speed = |t: f64| {
                let [_, first, second] = spline.derivatives(t);
                (first.dot(way), second.dot(way))
            };
            let mut knots = spline.knots.clone();
            knots.dedup();
            for two in knots.windows(2) {
                let (from, to) = (two[0].max(low), two[1].min(high));
                if from >= to {
                    continue;
                }
                let at = |i: usize| from + (to - from) * i as f64 / LOOKS as f64;
                found.extend((0..LOOKS).filter_map(|i| root(speed, at(i), at(i + 1))));
                found.extend([from, to]);
            }
        }
    }
    found
}

/// Where two curves cross or touch, and the pieces that they share, by the parameters of the first and the second one.
pub fn crossings(one: &Segment, two: &Segment) -> Result<Common<Meeting>> {
    geom::crossing::curve_and_curve(one, two).map_err(Error::limit)
}

/// The places on a curve where one of the others meets it, and the ends of those that run along it for a while. Rising
/// from `start` to `end`, each once, without its own ends.
pub fn stops<'a>(curve: &Segment, others: impl IntoIterator<Item = &'a Segment>) -> Result<Vec<f64>> {
    let [low, high] = bounds(curve);
    let mut found = Vec::new();
    for other in others {
        let [from, to] = bounds(other);
        let apart = |a: f64, b: f64| a > b + 1e-6;
        if apart(low.x, to.x) || apart(from.x, high.x) || apart(low.y, to.y) || apart(from.y, high.y) {
            continue;
        }
        let common = crossings(curve, other)?;
        found.extend(common.places.iter().map(|place| place.t));
        found.extend(common.along.iter().flat_map(|piece| [piece.0, piece.1]));
    }
    let (first, last) = (curve.start.min(curve.end), curve.start.max(curve.end));
    let room = 1e-12 * (1.0 + first.abs().max(last.abs()));
    found.retain(|t| first + room < *t && *t < last - room);
    found.sort_by(f64::total_cmp);
    found.dedup_by(|a, b| (*a - *b).abs() <= room);
    if curve.end < curve.start {
        found.reverse();
    }
    Ok(found)
}

/// A curve cut at the places of [`stops`].
pub fn cut_at(curve: &Segment, stops: &[f64]) -> Vec<Segment> {
    let mut from = curve.start;
    let mut pieces = Vec::with_capacity(stops.len() + 1);
    for &to in stops.iter().chain([&curve.end]) {
        pieces.push(Segment { curve: curve.curve.clone(), start: from, end: to });
        from = to;
    }
    pieces
}

/// The point in the middle of a curve, by its parameter.
pub fn middle(curve: &Segment) -> Vec2 {
    let p = curve.curve.point((curve.start + curve.end) / 2.0);
    Vec2::new(p.x, p.y)
}
