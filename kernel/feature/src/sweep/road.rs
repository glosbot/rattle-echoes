// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The path of a sweep: its pieces, where the outline stands on it, and the part that is used.

use crate::checks::missing;
use crate::outline::SAME;
use crate::skin::curves::evened;
use crate::skin::motion::{angle, chain, parts, pieces};
use crate::skin::ring::{Piece, SMOOTH};
use geom::{Curve, Frame, Segment, Spline};
use num::{Error, Result, Vec3};
use std::sync::Arc;

/// A place of the path: the point, its direction, how fast the point runs there per unit of v, and how fast the direction
/// changes.
#[derive(Clone, Copy)]
pub(super) struct Spot {
    pub point: Vec3,
    pub way: Vec3,
    pub speed: f64,
    pub bend: Vec3,
}

/// One piece of the path. v runs from 0 to 1 along it.
pub(super) struct Stretch {
    pub piece: Piece,
    /// None for lines and circles, whose points run evenly.
    curve: Option<Spline>,
    /// Between these v it is smooth, with the lengths up to them.
    pub stops: Vec<f64>,
    marks: Vec<f64>,
}

pub(super) struct Road {
    pub stretches: Vec<Stretch>,
    pub length: f64,
    pub closed: bool,
    /// The piece and the place on it where the outline stands.
    pub from: (usize, f64),
}

impl Stretch {
    fn new(piece: Piece) -> Result<Stretch> {
        if let Curve::Line { .. } | Curve::Circle { .. } = piece.segment.curve {
            return Ok(Stretch { marks: vec![0.0, piece.length], piece, curve: None, stops: vec![0.0, 1.0] });
        }
        let curve = evened(&piece.segment.to_spline());
        parts(&curve)?;
        let mut stops = curve.knots.clone();
        stops.dedup();
        let mut marks = vec![0.0];
        for ends in stops.windows(2) {
            marks.push(marks[marks.len() - 1] + curve.length(ends[0], ends[1]));
        }
        Ok(Stretch { piece, curve: Some(curve), stops, marks })
    }

    pub fn is_line(&self) -> bool {
        matches!(self.piece.segment.curve, Curve::Line { .. })
    }

    pub fn spot(&self, v: f64) -> Result<Spot> {
        let Segment { curve, start, end } = &self.piece.segment;
        if let Some(spline) = &self.curve {
            let [point, first, second] = spline.derivatives(v);
            let speed = first.length();
            let way = first.unit().filter(|_| speed > 1e-9 * self.piece.length);
            let way = way.ok_or_else(|| Error::refused("the path stands still at one of its points"))?;
            return Ok(Spot { point, way, speed, bend: (second - way * second.dot(way)) / speed });
        }
        let (point, way) = self.piece.at(v * self.piece.length);
        let bend = match curve {
            Curve::Circle { frame, .. } => frame.z.cross(way) * (end - start),
            _ => Vec3::ZERO,
        };
        Ok(Spot { point, way, speed: self.piece.length, bend })
    }

    /// The length from the start of the path.
    pub fn length(&self, v: f64) -> f64 {
        let Some(curve) = &self.curve else { return self.piece.from + v * self.piece.length };
        let next = self.stops.partition_point(|stop| *stop <= v).clamp(1, self.stops.len() - 1);
        self.piece.from + self.marks[next - 1] + curve.length(self.stops[next - 1], v)
    }

    /// Where it is at a length from its start.
    fn place(&self, length: f64) -> f64 {
        if self.curve.is_none() {
            return length / self.piece.length;
        }
        let segment = &self.piece.segment;
        let (low, high) = (segment.start.min(segment.end), segment.start.max(segment.end));
        ((self.piece.place(length) - low) / (high - low)).clamp(0.0, 1.0)
    }
}

impl Road {
    /// The part of a path that is used. When only its end lies in the plane of the outline, it is walked backwards.
    pub fn new(path: &[Segment], place: &Frame, [behind, ahead]: [f64; 2]) -> Result<Road> {
        if ![behind, ahead].iter().all(|share| (0.0..=1.0).contains(share)) {
            return Err(Error::refused("the part of a path is given by shares between 0 and 1"));
        }
        let mut segments = chain(path, "the path")?;
        let beside = |p: Vec3| place.local(p).z.abs();
        let (start, end) = (segments[0].start_point(), segments[segments.len() - 1].end_point());
        if beside(start) > SAME && beside(end) <= SAME {
            segments = segments.iter().rev().map(Segment::reversed).collect();
        }
        // The parameter of an ellipse is not quite the one of its spline, so only the spline is used
        for segment in segments.iter_mut().filter(|segment| matches!(segment.curve, Curve::Ellipse { .. })) {
            let spline = segment.to_spline();
            let (start, end) = spline.domain();
            *segment = Segment { curve: Curve::Spline(Arc::new(spline)), start, end };
        }
        let whole = pieces(&segments);
        let length = whole[whole.len() - 1].from + whole[whole.len() - 1].length;
        let stands = if beside(segments[0].start_point()) <= SAME { 0.0 } else { crossing(&whole, place)? };
        let low = stands * (1.0 - behind);
        let high = stands + (length - stands) * ahead;
        if high - low <= SAME {
            return Err(Error::refused("nothing is left of the path"));
        }
        let closed = (start - end).length() <= SAME && low <= SAME && length - high <= SAME;
        let mut used = Vec::new();
        for piece in &whole {
            let (from, to) = ((low - piece.from).max(0.0), (high - piece.from).min(piece.length));
            if to - from > SAME {
                used.push(cut(piece, from, to));
            }
        }
        // One surface that meets itself in a corner has no edge there: a body has edges between different surfaces only
        if closed && used.len() == 1 && has_corner_at_its_start(&used[0]) {
            let whole = pieces(&used);
            let half = whole[0].length / 2.0;
            used = vec![cut(&whole[0], 0.0, half), cut(&whole[0], half, whole[0].length)];
        }
        let stretches = pieces(&used).into_iter().map(Stretch::new).collect::<Result<Vec<Stretch>>>()?;
        let mut road = Road { stretches, length: high - low, closed, from: (0, 0.0) };
        let at = stands - low;
        if at > 0.0 {
            let ends = |s: &Stretch| s.piece.from + s.piece.length;
            let last = road.stretches.len() - 1;
            let k = road.stretches.iter().position(|s| ends(s) > at + SAME).unwrap_or(last);
            let own = (at - road.stretches[k].piece.from).clamp(0.0, road.stretches[k].piece.length);
            road.from = (k, road.stretches[k].place(own));
        }
        Ok(road)
    }

    /// The length from the start of the path to the outline.
    pub fn stands(&self) -> f64 {
        self.stretches[self.from.0].length(self.from.1)
    }

    /// The direction before piece k and behind its start. None for the start of an open path.
    pub fn corner(&self, k: usize) -> Result<Option<(Vec3, Vec3)>> {
        let before = match (k, self.closed) {
            (0, false) => return Ok(None),
            (0, true) => self.stretches.len() - 1,
            _ => k - 1,
        };
        Ok(Some((self.stretches[before].spot(1.0)?.way, self.stretches[k].spot(0.0)?.way)))
    }
}

/// Whether a closed curve comes back in another direction than it left.
fn has_corner_at_its_start(whole: &Segment) -> bool {
    let way = |t: f64| whole.curve.tangent(t).and_then(Vec3::unit);
    match (way(whole.start), way(whole.end)) {
        (Some(from), Some(to)) => angle(from, to) > SMOOTH,
        _ => false,
    }
}

/// The part of a piece between two lengths.
fn cut(piece: &Piece, from: f64, to: f64) -> Segment {
    let ends = [from, to].map(|length| {
        if length <= 0.0 {
            piece.segment.start
        } else if length >= piece.length {
            piece.segment.end
        } else if piece.segment.end >= piece.segment.start {
            piece.place(length)
        } else if let Curve::Spline(_) = piece.segment.curve {
            // A spline that is walked backwards is measured on its mirror image
            piece.segment.start + piece.segment.end - piece.place(length)
        } else {
            piece.place(length)
        }
    });
    Segment { start: ends[0], end: ends[1], ..piece.segment.clone() }
}

/// The length at which a path first comes through the plane of the outline.
fn crossing(path: &[Piece], place: &Frame) -> Result<f64> {
    let height = |piece: &Piece, along: f64| (piece.at(along).0 - place.origin).dot(place.z);
    for piece in path {
        let count = 64.max(8 * piece.parts());
        let at = |i: usize| piece.length * i as f64 / count as f64;
        for i in 0..count {
            let (mut low, mut high) = (at(i), at(i + 1));
            let (one, two) = (height(piece, low), height(piece, high));
            if two.abs() <= 1e-9 {
                return Ok(piece.from + high);
            }
            if one * two > 0.0 {
                continue;
            }
            for _ in 0..200 {
                let half = (low + high) / 2.0;
                if half <= low || half >= high {
                    break;
                }
                if height(piece, half) * one > 0.0 { low = half } else { high = half }
            }
            return Ok(piece.from + low);
        }
    }
    let beside = (path[0].segment.start_point() - place.origin).dot(place.z).abs();
    Err(missing(&format!("a path that begins {beside} mm beside the plane of the outline")))
}
