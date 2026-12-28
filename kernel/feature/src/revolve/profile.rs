// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! An outline as its axis sees it: x is the distance from the axis, y the height along it.
//!
//! Curves are made as simple as they are: a spline that runs straight becomes a line, a round ellipse a circle, and a
//! spline is cut where it has a corner. A curve that touches the axis on its way is cut there too, because the skin
//! shrinks to a point in that place.

use crate::Axis;
use crate::checks::finite;
use crate::outline::{SAME, closed, joined};
use geom::{Curve, Frame, Segment, Spline};
use num::{Error, Matrix, Result, Vec3};
use sketch::Border;
use std::f64::consts::{PI, TAU};

/// How far a curve may lie beside a simpler one that takes its place, in millimetres.
const EXACT: f64 = 1e-10;
/// The sine of the angle from which on a spline has a corner at a knot.
const CORNER: f64 = 1e-6;

pub(crate) struct Profile {
    /// Its origin lies on the axis and its z runs along it. It depends on the axis alone.
    pub around: Frame,
    /// Right of the axis or on it, the outer border of an area counter-clockwise.
    pub borders: Vec<Border>,
    /// The angle of the plane of the outline around the axis.
    pub own: f64,
}

/// The outlines of an area, or without `solid` those of a surface body, from the axis in their plane. Those that cross
/// the axis are refused.
pub(crate) fn profile(place: &Frame, borders: &[Border], axis: &Axis, solid: bool) -> Result<Profile> {
    let Axis { origin, direction } = *axis;
    let around = Frame::around(origin, direction).filter(|_| finite(origin));
    let around = around.ok_or_else(|| Error::argument("a revolution needs an axis"))?;
    let up = around.z;
    let across = up.cross(place.z).unit().filter(|_| place.z.dot(up).abs() < 1e-9);
    let across = across.ok_or_else(|| Error::refused("the axis does not run along the plane of the outline"))?;
    let seen = |out: Vec3| {
        let back = out.cross(up);
        let local = |v: Vec3| Vec3::new(v.dot(out), v.dot(up), v.dot(back));
        Matrix { x: local(place.x), y: local(place.y), z: local(place.z), origin: local(place.origin - origin) }
    };
    let put = |piece: &Segment, flat: &Matrix| {
        piece.moved(flat).ok_or_else(|| Error::argument("the axes of a sketch do not fit"))
    };
    let flat = seen(across);
    if flat.origin.z.abs() > SAME {
        return Err(Error::refused(format!("the axis lies {} mm beside the plane of the outline", flat.origin.z)));
    }
    let borders = if solid { closed(borders)? } else { joined(borders)? };
    // The outline may lie on both sides of `across`; it is where it reaches farther.
    let (mut left, mut right) = (0.0f64, 0.0f64);
    for (_, piece) in borders.iter().flatten() {
        let (low, high) = put(piece, &flat)?.bounds();
        (left, right) = (left.min(low.x), right.max(high.x));
    }
    let out = if -left > right { -across } else { across };
    let flat = seen(out);
    let turned = |border: &Border| -> Result<Border> {
        let mut result = Border::new();
        for (number, piece) in border {
            // Seen from the other side of the sketch, the area would lie to the right of its borders.
            let piece = put(piece, &flat)?;
            let piece = if flat.z.z < 0.0 { piece.reversed() } else { piece };
            crossing(&piece, &around, out)?;
            let mut parts = Vec::new();
            for piece in simple(piece) {
                apart(piece, border.len() == 1, &mut parts);
            }
            if flat.z.z < 0.0 {
                parts.reverse();
            }
            result.extend(parts.into_iter().map(|piece| (*number, piece)));
        }
        if flat.z.z < 0.0 {
            result.reverse();
        }
        Ok(result)
    };
    let borders = borders.iter().map(turned).collect::<Result<Vec<Border>>>()?;
    if solid && borders.first().is_some_and(|border| area(border) < 0.0) {
        return Err(Error::refused("the outer border has to run counter-clockwise"));
    }
    Ok(Profile { around, borders, own: out.dot(around.y).atan2(out.dot(around.x)) })
}

/// Refuses a piece that reaches over the axis, with the place that lies farthest on the other side.
fn crossing(piece: &Segment, around: &Frame, out: Vec3) -> Result<()> {
    let least = piece.bounds().0.x;
    if least >= -SAME {
        return Ok(());
    }
    let deepest = piece.curve.point(lowest(piece));
    let p = around.origin + out * deepest.x + around.z * deepest.y;
    let round = |x: f64| (x * 1e6).round() / 1e6 + 0.0;
    Err(Error::refused(format!(
        "the outline crosses the axis by {} mm, farthest at ({}, {}, {})",
        round(-least),
        round(p.x),
        round(p.y),
        round(p.z)
    )))
}

/// The simplest curves that are the same piece.
fn simple(piece: Segment) -> Vec<Segment> {
    match &piece.curve {
        Curve::Ellipse { frame, major, minor } if (major - minor).abs() <= EXACT => {
            vec![Segment { curve: Curve::Circle { frame: *frame, radius: *major }, ..piece }]
        }
        Curve::Spline(spline) => {
            let backwards = piece.end < piece.start;
            let (low, high) = if backwards { (piece.end, piece.start) } else { (piece.start, piece.end) };
            let mut ends = vec![low];
            ends.extend(corners(spline).into_iter().filter(|knot| low < *knot && *knot < high));
            ends.push(high);
            let mut parts: Vec<Segment> = ends
                .windows(2)
                .map(|t| Segment { start: t[0], end: t[1], ..piece.clone() })
                .map(|part| straight(&part).unwrap_or(part))
                .collect();
            if backwards {
                parts.reverse();
                parts = parts.iter().map(Segment::reversed).collect();
            }
            parts
        }
        _ => vec![piece],
    }
}

/// The knots at which a spline turns sharply.
fn corners(spline: &Spline) -> Vec<f64> {
    let (first, last) = spline.domain();
    let mut knots = spline.knots.clone();
    knots.dedup();
    let sharp = |knot: &f64| {
        let count = spline.knots.iter().filter(|other| *other == knot).count();
        if !(first < *knot && *knot < last) || count < spline.degree {
            return false;
        }
        let before = spline.piece(first, *knot).derivatives(*knot)[1].unit();
        let after = spline.piece(*knot, last).derivatives(*knot)[1].unit();
        matches!((before, after), (Some(a), Some(b)) if a.cross(b).length() > CORNER || a.dot(b) < 0.0)
    };
    knots.into_iter().filter(sharp).collect()
}

/// A piece of a spline whose points lie on a line, one behind the other, as that line.
fn straight(piece: &Segment) -> Option<Segment> {
    let points = piece.to_spline().points;
    let (first, last) = (points[0], points[points.len() - 1]);
    let direction = (last - first).unit()?;
    let along: Vec<f64> = points.iter().map(|p| (*p - first).dot(direction)).collect();
    let on = points.iter().zip(&along).all(|(p, t)| (first + direction * *t - *p).length() <= EXACT);
    let rising = along.windows(2).all(|t| t[0] <= t[1]);
    let curve = Curve::Line { origin: first, direction };
    (on && rising).then(|| Segment { curve, start: 0.0, end: (last - first).length() })
}

/// Cuts a piece where it touches the axis between its ends. `alone` says that it is a whole border.
fn apart(piece: Segment, alone: bool, parts: &mut Vec<Segment>) {
    let beside = [&piece.start_point(), &piece.end_point()].iter().all(|p| p.x > SAME);
    match &piece.curve {
        Curve::Line { .. } => parts.push(piece),
        Curve::Circle { .. } | Curve::Ellipse { .. } => {
            let t = lowest(&piece);
            if !beside || piece.curve.point(t).x > SAME {
                parts.push(piece);
                return;
            }
            let way = if piece.end > piece.start { 1.0 } else { -1.0 };
            let whole = alone && ((piece.end - piece.start).abs() - TAU).abs() < 1e-9;
            let ends = match (&piece.curve, whole) {
                // One face from the axis around to the axis.
                (Curve::Ellipse { .. }, true) => vec![t, t + way * TAU],
                (_, true) => vec![t, t + way * PI, t + way * TAU],
                _ => vec![piece.start, t, piece.end],
            };
            parts.extend(ends.windows(2).map(|t| Segment { start: t[0], end: t[1], ..piece.clone() }));
        }
        Curve::Spline(spline) => {
            let (low, high) = (piece.start.min(piece.end), piece.start.max(piece.end));
            // Whole steps between two knots can lie on the axis.
            let mut knots = vec![low];
            knots.extend(spline.knots.iter().copied().filter(|knot| low < *knot && *knot < high));
            knots.push(high);
            knots.dedup();
            let part = |start: f64, end: f64| Segment { start, end, ..piece.clone() };
            let is_on = |t: &[f64]| part(t[0], t[1]).bounds().1.x <= EXACT;
            let mut stretches: Vec<(f64, f64, bool)> = Vec::new();
            for step in knots.windows(2) {
                let on = is_on(step);
                match stretches.last_mut() {
                    Some(last) if last.2 == on => last.1 = step[1],
                    _ => stretches.push((step[0], step[1], on)),
                }
            }
            let mut found = Vec::new();
            for (start, end, on) in stretches {
                let own = part(start, end);
                if on {
                    let (a, b) = (own.start_point(), own.end_point());
                    if let Some(direction) = (b - a).unit() {
                        let curve = Curve::Line { origin: a, direction };
                        found.push(Segment { curve, start: 0.0, end: (b - a).length() });
                    }
                    continue;
                }
                let mut ends = vec![start, end];
                touches(&own, &mut ends);
                ends.sort_unstable_by(f64::total_cmp);
                found.extend(ends.windows(2).map(|t| part(t[0], t[1])));
            }
            if piece.end < piece.start {
                found.reverse();
                found = found.iter().map(Segment::reversed).collect();
            }
            parts.extend(found);
        }
    }
}

/// The parameters at which a piece of a spline touches the axis between its ends.
fn touches(piece: &Segment, found: &mut Vec<f64>) {
    if piece.end - piece.start <= 1e-9 * piece.end.abs().max(piece.start.abs()).max(1.0) || piece.bounds().0.x > SAME {
        return;
    }
    let t = lowest(piece);
    // Around the place the curve stays near the axis for a while. What lies beyond can touch it again.
    let near = |other: f64| {
        let part = Segment { start: t.min(other), end: t.max(other), ..piece.clone() };
        part.bounds().1.x <= 4.0 * SAME
    };
    let edge = |end: f64| {
        if t == end || near(end) {
            return None;
        }
        let (mut inside, mut outside) = (t, end);
        for _ in 0..60 {
            let middle = (inside + outside) / 2.0;
            *(if near(middle) { &mut inside } else { &mut outside }) = middle;
        }
        Some(outside)
    };
    let (before, behind) = (edge(piece.start), edge(piece.end));
    if before.is_some() && behind.is_some() {
        found.push(t);
    }
    if let Some(end) = before {
        touches(&Segment { end, ..piece.clone() }, found);
    }
    if let Some(start) = behind {
        touches(&Segment { start, ..piece.clone() }, found);
    }
}

/// The parameter of the place with the smallest x.
fn lowest(piece: &Segment) -> f64 {
    let x = |t: f64| piece.curve.point(t).x;
    let end = if x(piece.start) <= x(piece.end) { piece.start } else { piece.end };
    match &piece.curve {
        Curve::Line { .. } => end,
        Curve::Circle { .. } | Curve::Ellipse { .. } => {
            let [_, along, _] = piece.curve.derivatives(0.0);
            let [_, _, bend] = piece.curve.derivatives(0.0);
            // x = middle - bend cos t + along sin t
            let t = (-along.x).atan2(bend.x);
            let low = piece.start.min(piece.end);
            let t = low + (t - low).rem_euclid(TAU);
            if t < piece.start.max(piece.end) && x(t) < x(end) { t } else { end }
        }
        Curve::Spline(_) => {
            let (mut low, mut high) = (piece.start.min(piece.end), piece.start.max(piece.end));
            let least = |start: f64, end: f64| Segment { start, end, ..piece.clone() }.bounds().0.x;
            for _ in 0..60 {
                let middle = (low + high) / 2.0;
                if !(low < middle && middle < high) {
                    break;
                }
                if least(low, middle) <= least(middle, high) { high = middle } else { low = middle }
            }
            let t = (low + high) / 2.0;
            if x(t) < x(end) { t } else { end }
        }
    }
}

/// The area that a border encloses, above 0 when it runs counter-clockwise. Its sign is what counts.
pub(super) fn area(border: &Border) -> f64 {
    let steps = 64;
    let point = |piece: &Segment, i: usize| {
        piece.curve.point(piece.start + (piece.end - piece.start) * i as f64 / steps as f64)
    };
    let points: Vec<Vec3> = border.iter().flat_map(|(_, p)| (0..steps).map(move |i| point(p, i))).collect();
    let next = points.iter().cycle().skip(1);
    points.iter().zip(next).map(|(a, b)| (a.x * b.y - b.x * a.y) / 2.0).sum()
}
