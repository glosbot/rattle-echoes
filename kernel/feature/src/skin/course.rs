// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A curve that a loft follows: where it meets the sections, and how far along it is between them.

use super::along::{Pose, paced};
use super::curves::{FOLLOW, evened};
use super::motion::{STRAIGHT, angle, chain, parts, pieces};
use super::ring::{Outline, Piece, SMOOTH, Side};
use crate::outline::SAME;
use geom::{Curve, Segment, Spline};
use num::{Error, Result, Vec3};
use std::f64::consts::PI;
use std::sync::Arc;

/// A curve from the first section of a loft to the last one, or around and back to the first one, with its length as
/// parameter.
pub(crate) struct Course {
    path: Vec<Piece>,
    /// Its lengths at the sections, rising. When it is closed the first one is 0, and its whole length follows them.
    stops: Vec<f64>,
    /// The lengths at which it has a corner. The start of a closed one counts as 0.
    corners: Vec<f64>,
    pub closed: bool,
}

/// What a curve has to do with the outlines of the sections.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Role {
    /// It touches each of them.
    Rail,
    /// It runs through their planes.
    CentreLine,
}

/// A place where a curve comes through a section: its length, and how far it is from what it should meet there.
struct Meeting {
    length: f64,
    gap: f64,
}

impl Course {
    /// `name` is what errors call the curve. A `closed` one leads back to its start.
    pub fn new(curves: &[Segment], outlines: &[Outline], role: Role, name: &str, closed: bool) -> Result<Course> {
        let segments = chain(curves, name)?;
        let segments = if role == Role::CentreLine { bends_apart(&segments) } else { segments };
        let gap = (segments[0].start_point() - segments[segments.len() - 1].end_point()).length();
        if closed && gap > 2.0 * SAME {
            return Err(Error::refused(format!("{name} of a closed loft is open by {gap:.6} mm")));
        }
        let path = pieces(&segments);
        for piece in &path {
            parts(&evened(&piece.segment.to_spline()))?;
        }
        let marks = marks(&path);
        let mut meetings = Vec::new();
        for (i, outline) in outlines.iter().enumerate() {
            let mut own = meet(&path, &marks, outline, role);
            own.sort_by(|a, b| a.gap.total_cmp(&b.gap));
            let Some(best) = own.first() else {
                return Err(Error::refused(format!("{name} does not reach section {}", i + 1)));
            };
            if role == Role::Rail {
                if best.gap > FOLLOW {
                    return Err(Error::refused(format!("{name} misses section {} by {:.6} mm", i + 1, best.gap)));
                }
                own.retain(|meeting| meeting.gap <= FOLLOW);
            } else {
                own.truncate(1);
            }
            let mut lengths: Vec<f64> = own.iter().map(|meeting| meeting.length).collect();
            lengths.sort_by(f64::total_cmp);
            meetings.push(lengths);
        }
        let whole = length(&path);
        let back = || -> Vec<Segment> { segments.iter().rev().map(Segment::reversed).collect() };
        let turned: Vec<Vec<f64>> =
            meetings.iter().map(|own| own.iter().rev().map(|stop| whole - stop).collect()).collect();
        if !closed {
            if let Some(stops) = rising(&meetings) {
                return Course::with_corners(path, stops, false);
            }
            let stops = rising(&turned);
            let stops = stops
                .ok_or_else(|| Error::refused(format!("{name} does not run through the sections in their order")))?;
            return Course::with_corners(pieces(&back()), stops, false);
        }
        for (own, is_back) in [(&meetings, false), (&turned, true)] {
            for &start in &own[0] {
                // From this start on; what lies just before it is the start itself
                let off = |stop: &f64| (stop - start + FOLLOW).rem_euclid(whole) - FOLLOW;
                let mut lengths: Vec<Vec<f64>> = own.iter().map(|own| own.iter().map(off).collect()).collect();
                lengths.iter_mut().for_each(|own| own.sort_by(f64::total_cmp));
                lengths[0] = vec![0.0];
                lengths.push(vec![whole]);
                if let Some(mut stops) = rising(&lengths) {
                    let path = if is_back { pieces(&back()) } else { path };
                    let path = pieces(&from(&path, start));
                    let last = stops.len() - 1;
                    stops[last] = length(&path);
                    return Course::with_corners(path, stops, true);
                }
            }
        }
        Err(Error::refused(format!("{name} does not run through the sections in their order")))
    }

    fn with_corners(path: Vec<Piece>, mut stops: Vec<f64>, closed: bool) -> Result<Course> {
        let mut corners = Vec::new();
        for i in if closed { 0 } else { 1 }..path.len() {
            let before = &path[(i + path.len() - 1) % path.len()];
            let angle = angle(before.at(before.length).1, path[i].at(0.0).1);
            if angle > PI - SMOOTH {
                return Err(Error::refused("a guide goes back the way it came"));
            }
            if angle > STRAIGHT {
                corners.push(path[i].from);
            }
        }
        // A corner in a section lies exactly there
        for stop in &mut stops {
            if let Some(corner) = corners.iter().find(|corner| (**corner - *stop).abs() <= 2.0 * FOLLOW) {
                *stop = *corner;
            }
        }
        Ok(Course { path, stops, corners, closed })
    }

    /// Where it meets each section.
    pub fn points(&self) -> Vec<Vec3> {
        let count = if self.closed { self.stops.len() - 1 } else { self.stops.len() };
        (0..count).map(|i| self.point(i)).collect()
    }

    /// Its directions there.
    pub fn ways(&self) -> Vec<Vec3> {
        let side = |i: usize| if i + 1 == self.stops.len() { Side::Behind } else { Side::Ahead };
        (0..self.points().len()).map(|i| self.at(self.stops[i], side(i)).1).collect()
    }

    /// The point at one of its stops.
    pub fn point(&self, stop: usize) -> Vec3 {
        let side = if stop + 1 == self.stops.len() { Side::Behind } else { Side::Ahead };
        self.at(self.stops[stop], side).0
    }

    /// Its corners between a section and the next one, as parts of the way between them.
    pub fn corners(&self, section: usize) -> Vec<f64> {
        let (from, to) = (self.stops[section], self.stops[section + 1]);
        let inside = self.corners.iter().filter(|&&corner| corner > from && corner < to);
        inside.map(|corner| (corner - from) / (to - from)).collect()
    }

    /// Does it have a corner in a section?
    pub fn is_corner(&self, section: usize) -> bool {
        self.corners.contains(&self.stops[section])
    }

    /// Does a closed one have a corner in the first section?
    pub fn begins_in_corner(&self) -> bool {
        self.closed && self.corners.first() == Some(&0.0)
    }

    /// The lengths at which it goes on smoothly but bends in another way than before. The start of a closed one counts
    /// as 0. A plane that it carries jumps in its speed there, away from the line.
    pub fn jumps(&self) -> Vec<f64> {
        let count = self.path.len();
        let joints = (if self.closed { 0 } else { 1 }..count).filter(|&i| {
            let (one, two) = (&self.path[(i + count - 1) % count].segment, &self.path[i].segment);
            let (before, behind) = (bend(one, one.end), bend(two, two.start));
            (before - behind).length() > 1e-9 && !self.corners.contains(&self.path[i].from)
        });
        joints.map(|i| self.path[i].from).collect()
    }

    /// How its length rises with v: from section to section, between them as evenly as the lines of the loft. `marks`
    /// are the places of the sections and of the corners between them, or of the sections alone.
    pub fn paces(&self, marks: &[f64]) -> Vec<Pose> {
        if marks.len() == self.stops.len() {
            return paced(&self.stops, marks, self.closed);
        }
        let (first, last) = (self.stops[0], self.stops[self.stops.len() - 1]);
        let mut lengths = self.stops.clone();
        lengths.extend(self.corners.iter().filter(|&&c| c > first && c < last && !self.stops.contains(&c)));
        lengths.sort_by(f64::total_cmp);
        paced(&lengths, marks, self.closed)
    }

    /// Its curves in their order.
    pub fn segments(&self) -> Vec<Segment> {
        self.path.iter().map(|piece| piece.segment.clone()).collect()
    }

    /// The point and the direction at a length. In a corner `side` says which of its two directions.
    pub fn at(&self, length: f64, side: Side) -> (Vec3, Vec3) {
        let hair = 1e-9 * self.stops[self.stops.len() - 1];
        at(&self.path, length, if side == Side::Ahead { hair } else { -hair })
    }
}

/// The curvature at a parameter, towards the middle of the circle that fits there.
fn bend(segment: &Segment, t: f64) -> Vec3 {
    let [_, first, second] = match &segment.curve {
        Curve::Line { .. } => return Vec3::ZERO,
        Curve::Circle { frame, radius } => return (frame.origin - segment.curve.point(t)) / (radius * radius),
        Curve::Spline(spline) => spline.derivatives(t),
        _ => {
            let spline = segment.to_spline();
            let (start, end) = spline.domain();
            spline.derivatives(if t == segment.start { start } else { end })
        }
    };
    let square = first.dot(first);
    if square > 0.0 { (second - first * (second.dot(first) / square)) / square } else { Vec3::ZERO }
}

/// The same curves, with splines cut at the knots at which their curvature can jump.
fn bends_apart(segments: &[Segment]) -> Vec<Segment> {
    let mut result = Vec::new();
    for segment in segments {
        let Curve::Spline(own) = &segment.curve else {
            result.push(segment.clone());
            continue;
        };
        let (low, high) = (segment.start.min(segment.end), segment.start.max(segment.end));
        let mut cuts = vec![low];
        for (i, &knot) in own.knots.iter().enumerate() {
            let often = own.knots[i..].iter().take_while(|other| **other == knot).count();
            let hair = 1e-9 * (high - low);
            if knot > cuts[cuts.len() - 1] + hair && knot < high - hair && often + 1 >= own.degree.max(2) {
                cuts.push(knot);
            }
        }
        cuts.push(high);
        let mut parts: Vec<Segment> = cuts
            .windows(2)
            .map(|ends| Segment { curve: segment.curve.clone(), start: ends[0], end: ends[1] })
            .collect();
        if segment.start > segment.end {
            parts.reverse();
            parts.iter_mut().for_each(|part| (part.start, part.end) = (part.end, part.start));
        }
        result.extend(parts);
    }
    result
}

/// Both parts of a piece, cut at a share of its length.
pub(super) fn cut(piece: &Piece, share: f64) -> (Segment, Segment) {
    let place = piece.place(piece.length * share);
    let segment = &piece.segment;
    if matches!(segment.curve, Curve::Line { .. } | Curve::Circle { .. }) {
        return (Segment { end: place, ..segment.clone() }, Segment { start: place, ..segment.clone() });
    }
    let spline = segment.to_spline();
    // Not beside a knot: the hair between both would be a piece of its own that cannot be followed
    let (start, end) = spline.domain();
    let near = |knot: &f64| (knot - place).abs() <= 1e-9 * (end - start);
    let place = spline.knots.iter().copied().find(near).unwrap_or(place);
    let (one, two) = spline.split(place);
    let whole = |spline: Spline| {
        let (start, end) = spline.domain();
        Segment { curve: Curve::Spline(Arc::new(spline)), start, end }
    };
    (whole(one), whole(two))
}

/// The curves of a closed path from a length on.
fn from(path: &[Piece], length: f64) -> Vec<Segment> {
    let count = path.len();
    let k = path.partition_point(|piece| piece.from <= length).max(1) - 1;
    let off = length - path[k].from;
    let whole = |i: usize| path[(k + i) % count].segment.clone();
    if off <= FOLLOW {
        return (0..count).map(whole).collect();
    }
    if off >= path[k].length - FOLLOW {
        return (1..=count).map(whole).collect();
    }
    let (one, two) = cut(&path[k], off / path[k].length);
    [two].into_iter().chain((1..count).map(whole)).chain([one]).collect()
}

fn length(path: &[Piece]) -> f64 {
    path.iter().map(|piece| piece.length).sum()
}

/// The point and the direction at a length. The piece is the one that holds a place `ahead` of it.
fn at(path: &[Piece], length: f64, ahead: f64) -> (Vec3, Vec3) {
    let next = path.partition_point(|piece| piece.from <= length + ahead).max(1);
    let piece = &path[next - 1];
    piece.at((length - piece.from).clamp(0.0, piece.length))
}

/// Points of a path that lie so close together that it hardly bends between them.
fn marks(path: &[Piece]) -> Vec<(f64, Vec3, Vec3)> {
    let mut marks = Vec::new();
    for piece in path {
        let count = 64.max(8 * piece.parts());
        for i in 0..=count {
            let along = piece.length * i as f64 / count as f64;
            let (point, way) = piece.at(along);
            marks.push((piece.from + along, point, way));
        }
    }
    marks
}

/// All places where a path comes through the plane of a section, or closest to its point.
fn meet(path: &[Piece], marks: &[(f64, Vec3, Vec3)], outline: &Outline, role: Role) -> Vec<Meeting> {
    let origin = outline.place.origin;
    let ring = outline.rings.first();
    let height = |point: Vec3, way: Vec3| (point - origin).dot(if ring.is_some() { outline.place.z } else { way });
    let gap = |point: Vec3| match (ring, role) {
        (Some(_), Role::Rail) => outline.rings.iter().map(|ring| ring.nearest(point).1).fold(f64::INFINITY, f64::min),
        (Some(ring), Role::CentreLine) => (point - ring.middle()).length(),
        (None, _) => (point - origin).length(),
    };
    let mut result = Vec::new();
    for (length, point, way) in [marks[0], marks[marks.len() - 1]] {
        if ring.is_none() || height(point, way).abs() <= FOLLOW {
            result.push(Meeting { length, gap: gap(point) });
        }
    }
    for pair in marks.windows(2) {
        let (one, two) = (height(pair[0].1, pair[0].2), height(pair[1].1, pair[1].2));
        if one != 0.0 && one * two > 0.0 || pair[0].0 == pair[1].0 {
            continue;
        }
        let (mut low, mut high) = (pair[0].0, pair[1].0);
        while one != 0.0 && high - low > 1e-13 * high {
            let half = (low + high) / 2.0;
            if half <= low || half >= high {
                break;
            }
            let (point, way) = at(path, half, 0.0);
            if height(point, way) * one > 0.0 { low = half } else { high = half }
        }
        let length = if one == 0.0 { low } else { high };
        result.push(Meeting { length, gap: gap(at(path, length, 0.0).0) });
    }
    result
}

/// One length for each section, each behind the one before.
fn rising(sections: &[Vec<f64>]) -> Option<Vec<f64>> {
    let mut stops: Vec<f64> = Vec::new();
    for lengths in sections {
        let least = stops.last().map_or(f64::NEG_INFINITY, |last| last + FOLLOW);
        stops.push(*lengths.iter().find(|length| **length > least)?);
    }
    Some(stops)
}
