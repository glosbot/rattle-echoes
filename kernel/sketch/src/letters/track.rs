// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Letters along a path of any curves, and lines beside it.

use super::areas::Spot;
use super::line::{Letter, Setter};
use super::place::{Align, Drawn, missing, unknown};
use super::style::{Fit, TextAlong};
use super::{Band, Font};
use crate::Area;
use crate::area::in_space;
use geom::{Curve, Segment, Spline};
use num::{Error, Result, Vec2, Vec3};
use std::sync::Arc;

/// Lines and curves in the plane z = 0 that follow each other.
struct Track {
    /// Each with its length.
    pieces: Vec<(Segment, f64)>,
    length: f64,
    /// It ends where it begins.
    closed: bool,
}

/// Points up to this far apart are one.
const GAP: f64 = 1e-6;
/// How far the border of a line beside a curve may lie from its exact place. That border is no spline, so a spline
/// follows it.
const NEAR: f64 = 1e-7;

fn flat(v: Vec3) -> Vec2 {
    Vec2::new(v.x, v.y)
}

fn level(v: Vec2) -> Vec3 {
    Vec3::new(v.x, v.y, 0.0)
}

fn left(v: Vec2) -> Vec2 {
    Vec2::new(-v.y, v.x)
}

/// The point at this distance along a piece, and the direction there.
fn on(segment: &Segment, length: f64, distance: f64) -> Result<(Vec2, Vec2)> {
    let way = if segment.end < segment.start { -1.0 } else { 1.0 };
    let scale = match &segment.curve {
        Curve::Line { .. } => 1.0,
        Curve::Circle { radius, .. } => *radius,
        curve => {
            let t = parameter(segment, length, distance);
            let slope = flat(curve.derivatives(t)[1]) * way;
            let Some(slope) = slope.unit() else {
                return Err(Error::refused("the path of the text stands still at a place, and has no direction there"));
            };
            return Ok((flat(curve.point(t)), slope));
        }
    };
    let [point, slope, _] = segment.curve.derivatives(segment.start + way * distance / scale);
    Ok((flat(point), flat(slope) * (way / scale)))
}

/// Where a piece has reached a length: Newton's steps, held between two bounds that come together.
fn parameter(segment: &Segment, length: f64, distance: f64) -> f64 {
    let (a, b) = (segment.start, segment.end);
    if distance <= 0.0 || length <= 0.0 {
        return a;
    }
    if distance >= length {
        return b;
    }
    let (mut low, mut high, mut s) = (0.0, 1.0, distance / length);
    for _ in 0..100 {
        let t = a + (b - a) * s;
        let miss = Segment { curve: segment.curve.clone(), start: a, end: t }.length() - distance;
        if miss > 0.0 {
            high = s
        } else {
            low = s
        }
        let slope = segment.curve.derivatives(t)[1].length() * (b - a).abs();
        let next = s - miss / slope;
        if miss == 0.0 || (next - s).abs() < 1e-15 || high - low < 1e-15 {
            break;
        }
        s = if next > low && next < high { next } else { (low + high) / 2.0 };
    }
    a + (b - a) * s
}

/// A spline in pieces without a corner: it can have one where as many knots as its degree lie on each other.
fn smooth(segment: &Segment) -> Vec<Segment> {
    let Curve::Spline(spline) = &segment.curve else { return vec![segment.clone()] };
    let (low, high) = (segment.start.min(segment.end), segment.start.max(segment.end));
    let mut stops = vec![low];
    for (i, &knot) in spline.knots.iter().enumerate() {
        let last = spline.knots.get(i + spline.degree - 1).copied();
        if knot > stops[stops.len() - 1] && knot < high && last == Some(knot) {
            stops.push(knot);
        }
    }
    stops.push(high);
    let pieces = stops.windows(2).map(|pair| (pair[0], pair[1]));
    let make = |(start, end)| Segment { curve: segment.curve.clone(), start, end };
    if segment.start <= segment.end {
        pieces.map(make).collect()
    } else {
        pieces.rev().map(|(low, high)| make((high, low))).collect()
    }
}

impl Track {
    fn new(path: &[Segment]) -> Result<Track> {
        let mut out = Track { pieces: Vec::new(), length: 0.0, closed: false };
        let path: Vec<Segment> = path.iter().flat_map(smooth).collect();
        for (i, segment) in path.iter().enumerate() {
            let length = match &segment.curve {
                Curve::Circle { radius, .. } => (segment.end - segment.start).abs() * *radius,
                _ => segment.length(),
            };
            if i > 0 && (path[i - 1].end_point() - segment.start_point()).length() > GAP {
                return Err(Error::refused("the path of the text has a gap"));
            }
            let points = [segment.start_point(), segment.end_point()];
            if points.iter().any(|p| p.z.abs() > GAP) || !length.is_finite() {
                return Err(Error::refused("the path of the text leaves the plane of the text"));
            }
            out.length += length;
            out.pieces.push((segment.clone(), length));
        }
        if let (Some((first, _)), Some((last, _))) = (out.pieces.first(), out.pieces.last()) {
            out.closed = out.length > GAP && (last.end_point() - first.start_point()).length() <= GAP;
        }
        Ok(out)
    }

    /// Straight pieces at both ends, so long that a text from `start` to `end` stands on the path. Returns by how much
    /// the start has moved.
    fn longer(&mut self, start: f64, end: f64) -> Result<f64> {
        let (Some((first, first_length)), Some((last, last_length))) = (self.pieces.first(), self.pieces.last()) else {
            return Ok(0.0);
        };
        let (before, after) = ((-start).max(0.0), (end - self.length).max(0.0));
        let line = |origin: Vec2, way: Vec2, length: f64| {
            let curve = Curve::Line { origin: level(origin), direction: level(way) };
            (Segment { curve, start: 0.0, end: length }, length)
        };
        let (p, way) = on(first, *first_length, 0.0)?;
        let (q, on_way) = on(last, *last_length, *last_length)?;
        if before > 0.0 {
            self.pieces.insert(0, line(p - way * before, way, before));
        }
        if after > 0.0 {
            self.pieces.push(line(q, on_way, after));
        }
        self.length += before + after;
        Ok(before)
    }

    fn walk(&self, mut distance: f64) -> Result<(Vec2, Vec2)> {
        for (i, (segment, length)) in self.pieces.iter().enumerate() {
            if distance <= *length || i + 1 == self.pieces.len() {
                return on(segment, *length, distance);
            }
            distance -= length;
        }
        Err(Error::refused("the path of the text is empty"))
    }

    /// The pieces of the path between two distances along it.
    fn between(&self, from: f64, to: f64) -> Vec<Segment> {
        let mut out = Vec::new();
        let mut done = 0.0;
        for (segment, length) in &self.pieces {
            let (a, b) = ((from - done).max(0.0), (to - done).min(*length));
            done += length;
            if b - a > GAP {
                let at = |distance: f64, end: f64| match &segment.curve {
                    _ if distance == 0.0 => segment.start,
                    _ if distance == *length => end,
                    Curve::Line { .. } | Curve::Circle { .. } => {
                        segment.start + (end - segment.start) * (distance / length)
                    }
                    _ => parameter(segment, *length, distance),
                };
                out.push(Segment { curve: segment.curve.clone(), start: at(a, segment.end), end: at(b, segment.end) });
            }
        }
        out
    }
}

/// Letters stay as they are and touch the path in the middle of their width, where they have its direction. `size` is that
/// of the letters and `capital` the height of the A, both in millimetres.
pub(super) fn along<F: Font>(text: &str, place: &TextAlong, set: &Setter<F>, size: f64, capital: f64) -> Result<Drawn> {
    if set.down().is_some() {
        return Err(missing("letters below each other along a path"));
    }
    if text.contains('\n') && !set.fusion() {
        return Err(Error::refused("a text along a path has one line"));
    }
    let paragraph = set.paragraph(text)?;
    let line = set.line(&paragraph, 0..paragraph.text.len())?;
    let mut track = Track::new(&place.on.path)?;
    let (mut size, mut wide, mut capital) = (size, size * set.style.width, capital);
    let mut width = line.width * wide;
    let count = line.letters.len();
    let stretched = place.fit != Fit::Refuse && place.fit != Fit::RunOn && width > 0.0;
    if stretched && track.length <= GAP {
        return Err(Error::refused("the path of the text has no length that a text could get"));
    }
    let mut room = 0.0;
    match place.fit {
        _ if !stretched => {}
        Fit::Spaces if track.closed => room = (track.length - width) / count as f64,
        Fit::Spaces if count > 1 => room = (track.length - width) / (count - 1) as f64,
        Fit::Letters => wide *= track.length / width,
        Fit::Size => {
            let scale = track.length / width;
            (wide, size, capital) = (wide * scale, size * scale, capital * scale);
        }
        _ => {}
    }
    if room != 0.0 {
        if paragraph.text.iter().any(|&c| super::bidi::joins(c)) {
            return Err(missing(super::line::JOINED));
        }
        // Letters may run into each other, but none may overtake the next one.
        let middle = |letter: &Letter| (letter.x + letter.width / 2.0) * wide;
        if line.letters.windows(2).any(|pair| middle(&pair[1]) - middle(&pair[0]) + room <= 0.0) {
            return Err(Error::refused(format!("the path is too short for the letters of {text:?}")));
        }
        width += room * if track.closed { count as f64 } else { (count - 1) as f64 };
    }
    if matches!(place.fit, Fit::Letters | Fit::Size) && stretched {
        width = track.length;
    }
    let too_long = width > track.length * (1.0 + 1e-9);
    if !track.pieces.is_empty() && too_long && !stretched {
        if place.fit == Fit::Refuse {
            return Err(unknown(format!("the text {text:?} is longer than its path, and where Fusion puts the rest")));
        }
        if track.closed {
            return Err(Error::refused(format!("the text {text:?} is longer than its closed path")));
        }
    }
    let mut start = match place.on.across {
        Align::Start => 0.0,
        Align::Middle => (track.length - width) / 2.0,
        Align::End => track.length - width,
    };
    if too_long && !stretched {
        start += track.longer(start, start + width)?;
    }
    let mut out = Drawn::default();
    for (i, letter) in line.letters.iter().enumerate() {
        let mut at = start + (letter.x + letter.width / 2.0) * wide + room * i as f64;
        if place.mirrored {
            at = 2.0 * start + width - at;
        }
        let (point, way) = track.walk(at)?;
        let right = way * wide * if place.mirrored { -1.0 } else { 1.0 };
        let up = left(way) * size;
        let down = if place.on.above { Vec2::ZERO } else { up * (capital / size) };
        let mut origin = point - right * (letter.width / 2.0) - down;
        let mut up = up;
        if place.upside_down {
            origin = origin + up * (capital / size);
            up = up * -1.0;
        }
        for &(glyph, shift) in &letter.parts {
            let own = origin + right * shift.x + up * shift.y;
            out.letters.push((glyph, Spot { origin: own, right, up: up + right * set.style.slant.tan() }));
        }
    }
    if out.letters.is_empty() {
        return Ok(out);
    }
    for Band { middle, thickness } in bands(set) {
        let [mut low, mut high] = [middle - thickness / 2.0, middle + thickness / 2.0].map(|y| y * size);
        if place.upside_down {
            (low, high) = (capital - high, capital - low);
        }
        let down = if place.on.above { 0.0 } else { capital };
        out.bands.extend(strip(&track.between(start, start + width), low - down, high - down)?);
    }
    Ok(out)
}

/// The lines that the style asks for, in the font's units.
pub(super) fn bands<F: Font>(set: &Setter<F>) -> Vec<Band> {
    let em = set.font.em();
    let [under, through] = set.font.bands();
    let mut out = Vec::new();
    if set.style.underlined {
        out.push(under.unwrap_or(Band { middle: -0.1 * em, thickness: 0.05 * em }));
    }
    if set.style.struck {
        out.push(through.unwrap_or(Band { middle: 0.25 * em, thickness: 0.05 * em }));
    }
    out
}

/// What lies between two distances to the left of a path, with sharp corners where the path has some.
fn strip(path: &[Segment], low: f64, high: f64) -> Result<Vec<Area>> {
    let far = low.abs().max(high.abs());
    let ends = path
        .iter()
        .map(|segment| {
            let length = segment.length();
            Ok([on(segment, length, 0.0)?, on(segment, length, length)?])
        })
        .collect::<Result<Vec<_>>>()?;
    let mut parts: Vec<area2d::Border> = Vec::new();
    for (i, segment) in path.iter().enumerate() {
        let [(first, first_way), (last, last_way)] = ends[i];
        // At a corner the strip runs straight on, and is cut along the line that halves the corner.
        let corner = |from: Vec2, to: Vec2| -> Result<Option<(Vec2, f64)>> {
            let (turn, along) = (from.cross(to), from.dot(to));
            if turn.abs() < 1e-7 && along > 0.0 {
                return Ok(None);
            }
            // Beyond this turn the tip lies more than four times as far out as the line.
            if along < -0.875 {
                return Err(missing("a line beside a path that turns back so sharply"));
            }
            let half = (from + to).unit().ok_or_else(|| Error::refused("the path of the text folds back on itself"))?;
            Ok(Some((half, 2.0 * far * (turn.abs() / (1.0 + along)) + far * 0.5)))
        };
        let before = if i > 0 { corner(ends[i - 1][1].1, first_way)? } else { None };
        let after = if i + 1 < path.len() { corner(last_way, ends[i + 1][0].1)? } else { None };
        let side = |distance: f64| -> Result<Vec<Segment>> {
            let own = beside(segment, distance)?;
            let mut out = Vec::new();
            let from = before.map(|(_, more)| (first + left(first_way) * distance - first_way * more, more));
            if let (Curve::Line { .. }, true) = (&segment.curve, before.is_some() || after.is_some()) {
                // One line from end to end.
                let (from, more) = from.unwrap_or((first + left(first_way) * distance, 0.0));
                out.push(straight(from, first_way, more + length_of(&own) + after.map_or(0.0, |(_, more)| more)));
                return Ok(out);
            }
            out.extend(from.map(|(from, more)| straight(from, first_way, more)));
            out.extend(own);
            out.extend(after.map(|(_, more)| straight(last + left(last_way) * distance, last_way, more)));
            Ok(out)
        };
        let mut border = side(low)?;
        let mut back = side(high)?;
        back.reverse();
        let across = |from: Vec3, to: Vec3| -> Result<Segment> {
            let way = to - from;
            let direction = way.unit().ok_or(Error::refused("a line along the text without a thickness"))?;
            Ok(Segment { curve: Curve::Line { origin: from, direction }, start: 0.0, end: way.length() })
        };
        border.push(across(end_of(&border), back[0].end_point())?);
        border.extend(back.iter().map(Segment::reversed));
        border.push(across(end_of(&border), border[0].start_point())?);
        let mut parts_here = vec![border.into_iter().map(|side| (0, side)).collect::<area2d::Border>()];
        for (corner, at, way) in [(before, first, -1.0), (after, last, 1.0)] {
            let Some((half, more)) = corner else { continue };
            // A square on the other side of the line that halves the corner.
            let (ahead, side) = (half * (way * 3.0 * (more + far)), left(half) * (3.0 * (more + far)));
            let square = [at - side, at - side + ahead, at + side + ahead, at + side];
            let knife = (0..4).map(|i| {
                let step = square[(i + 1) % 4] - square[i];
                (0, straight(square[i], step.unit().unwrap_or(half), step.length()))
            });
            let left_over = area2d::cut(&parts_here, &[knife.collect()])?;
            parts_here = left_over.into_iter().flat_map(|area| area.borders).collect();
        }
        parts.append(&mut parts_here);
    }
    Ok(area2d::join(&parts)?.into_iter().map(in_space).collect())
}

fn length_of(border: &[Segment]) -> f64 {
    border.iter().map(Segment::length).sum()
}

fn end_of(border: &[Segment]) -> Vec3 {
    border.last().map_or(Vec3::new(0.0, 0.0, 0.0), Segment::end_point)
}

fn straight(from: Vec2, way: Vec2, length: f64) -> Segment {
    Segment { curve: Curve::Line { origin: level(from), direction: level(way) }, start: 0.0, end: length }
}

/// The curve at a distance to the left of a piece.
fn beside(segment: &Segment, distance: f64) -> Result<Vec<Segment>> {
    let way = if segment.end < segment.start { -1.0 } else { 1.0 };
    let turns_over =
        || Error::refused(format!("the path turns more tightly than the line {distance} mm beside it can follow"));
    let curve = match &segment.curve {
        Curve::Line { origin, direction } => {
            Curve::Line { origin: *origin + level(left(flat(*direction)) * (way * distance)), direction: *direction }
        }
        Curve::Circle { frame, radius } => {
            // Seen from above, the circle turns left when its axis points up.
            let radius = radius - distance * way * frame.z.z.signum();
            if radius <= GAP {
                return Err(turns_over());
            }
            Curve::Circle { frame: *frame, radius }
        }
        curve => {
            // At a parameter: the point beside the curve and its slope.
            let at = |t: f64| -> Result<(Vec3, Vec3)> {
                let [p, slope, bend] = curve.derivatives(t);
                let (slope, bend) = (flat(slope), flat(bend));
                let speed = slope.length();
                if speed < 1e-9 {
                    return Err(Error::refused("the path of the text stands still at a place, and has no side there"));
                }
                let turn = slope.cross(bend) / speed.powi(3);
                let stay = 1.0 - way * distance * turn;
                if stay <= 1e-6 {
                    return Err(turns_over());
                }
                Ok((p + level(left(slope) * (way * distance / speed)), level(slope * stay)))
            };
            let mut stops = vec![segment.start.min(segment.end), segment.start.max(segment.end)];
            if let Curve::Spline(spline) = curve {
                stops.extend(
                    spline.knots.iter().filter(|&&k| k > stops[0] && k < stops[1]).copied().collect::<Vec<_>>(),
                );
            }
            stops.sort_by(f64::total_cmp);
            stops.dedup();
            // Cubic pieces with the points and the slopes of the curve at both ends, halved until they are near enough.
            let mut open: Vec<(f64, f64)> = stops.windows(2).map(|pair| (pair[0], pair[1])).collect();
            open.reverse();
            let mut points: Vec<Vec3> = Vec::new();
            let mut knots: Vec<f64> = Vec::new();
            while let Some((a, b)) = open.pop() {
                let ((p, u), (q, v)) = (at(a)?, at(b)?);
                let step = (b - a) / 3.0;
                let four = [p, p + u * step, q - v * step, q];
                let mut far = 0.0f64;
                for i in 1..8 {
                    let s = f64::from(i) / 8.0;
                    let weights = [(1.0 - s).powi(3), 3.0 * s * (1.0 - s).powi(2), 3.0 * s * s * (1.0 - s), s.powi(3)];
                    let ours = (0..4).fold(Vec3::new(0.0, 0.0, 0.0), |sum, i| sum + four[i] * weights[i]);
                    far = far.max((ours - at(a + (b - a) * s)?.0).length());
                }
                if far > NEAR && b - a > 1e-9 * (stops[stops.len() - 1] - stops[0]) {
                    let middle = (a + b) / 2.0;
                    open.extend([(middle, b), (a, middle)]);
                    continue;
                }
                // Neighbours share their slope, so two knots between them do, and the point there is not needed.
                if points.is_empty() {
                    points.push(p);
                    knots.extend([a; 4]);
                } else {
                    knots.extend([a; 2]);
                }
                points.extend(&four[1..3]);
                if open.is_empty() {
                    points.push(q);
                    knots.extend([b; 4]);
                }
            }
            Curve::Spline(Arc::new(Spline { degree: 3, knots, points, weights: Vec::new() }))
        }
    };
    Ok(vec![Segment { curve, start: segment.start, end: segment.end }])
}
