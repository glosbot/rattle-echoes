// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Dense points on the curves of a hull, and their convex hull.

use super::OUTSIDE;
use crate::flat::flat;
use geom::{Curve, Segment};
use num::{Error, Result, Vec2, Vec3, side_of_line};
use std::cmp::Ordering;
use std::f64::consts::TAU;

/// One curve of a hull.
pub struct Source {
    /// The number that came with the curve.
    pub number: u32,
    /// The curve as it was given.
    pub segment: Segment,
    /// The lower and the higher parameter of the piece.
    pub low: f64,
    pub high: f64,
    /// A whole turn of a circle or an ellipse, without ends.
    pub periodic: bool,
    /// The parameters of its dense points, rising. A periodic curve has no point twice.
    pub stops: Vec<f64>,
}

impl Source {
    pub fn point(&self, t: f64) -> Vec2 {
        flat(self.segment.curve.point(t))
    }

    /// Point, first and second derivative.
    pub fn derivatives(&self, t: f64) -> [Vec2; 3] {
        self.segment.curve.derivatives(t).map(flat)
    }

    /// The parameter within the piece: a periodic curve goes on.
    pub fn within(&self, t: f64) -> f64 {
        if self.periodic { t } else { t.clamp(self.low, self.high) }
    }

    pub fn is_line(&self) -> bool {
        matches!(self.segment.curve, Curve::Line { .. })
    }

    /// The step to the parameter of the next dense point around `i`.
    pub fn step(&self, i: usize) -> f64 {
        let n = self.stops.len();
        let next = if i + 1 < n { self.stops[i + 1] - self.stops[i] } else { 0.0 };
        let last = if i > 0 { self.stops[i] - self.stops[i - 1] } else { 0.0 };
        let both = next.max(last);
        if both > 0.0 { both } else { self.high - self.low }
    }
}

/// A point of the hull: where it is, and the curves that have a dense point there, each with the place in its stops.
pub struct Corner {
    pub at: Vec2,
    pub on: Vec<(usize, usize)>,
}

/// The curves with their dense points, and the convex hull of these points, counter-clockwise.
pub struct Cloud {
    pub sources: Vec<Source>,
    /// Every dense point once; points closer than `OUTSIDE` are one.
    pub corners: Vec<Corner>,
    /// The corners of the hull of the points, as places in `corners`.
    pub ring: Vec<usize>,
}

impl Cloud {
    pub fn new(curves: &[(u32, Segment)], points: &[Vec2], distance: f64) -> Result<Cloud> {
        let mut sources = Vec::new();
        for (number, segment) in curves {
            let (low, high) = (segment.start.min(segment.end), segment.start.max(segment.end));
            let periodic = segment.curve.period().is_some() && high - low >= TAU - 1e-9;
            let high = if periodic { low + TAU } else { high };
            if let Curve::Spline(spline) = &segment.curve {
                // Corners of a spline split it: there a hull may turn as at the end of a curve.
                let mut cuts = vec![low];
                let knots = &spline.knots;
                let mut i = 0;
                while i < knots.len() {
                    let same = knots[i..].iter().take_while(|&&k| k == knots[i]).count();
                    if same >= spline.degree && knots[i] > low && knots[i] < high {
                        cuts.push(knots[i]);
                    }
                    i += same;
                }
                cuts.push(high);
                for piece in cuts.windows(2).filter(|p| p[1] > p[0]) {
                    let part = Segment { curve: segment.curve.clone(), start: piece[0], end: piece[1] };
                    let (low, high) = (piece[0], piece[1]);
                    sources.push(Source {
                        number: *number,
                        segment: part,
                        low,
                        high,
                        periodic: false,
                        stops: Vec::new(),
                    });
                }
            } else {
                let segment = segment.clone();
                sources.push(Source { number: *number, segment, low, high, periodic, stops: Vec::new() });
            }
        }
        // The ends of curves and the points: every curve that goes through one gets a dense point there.
        let mut special = points.to_vec();
        for source in sources.iter().filter(|s| !s.periodic) {
            special.push(source.point(source.low));
            special.push(source.point(source.high));
        }
        for source in &mut sources {
            let whole = Segment { curve: source.segment.curve.clone(), start: source.low, end: source.high };
            let mut extra = Vec::new();
            if !source.is_line() {
                for &p in &special {
                    let place = Vec3::new(p.x, p.y, 0.0);
                    let mut t = whole.curve.nearest(place);
                    if whole.curve.period().is_some() {
                        t = source.low + (t - source.low).rem_euclid(TAU);
                    }
                    if t >= source.low && t <= source.high && (source.point(t) - p).length() <= OUTSIDE {
                        extra.push(t);
                    }
                }
            }
            let mut stops = whole.facets(distance, &extra)?;
            if source.periodic && stops.len() > 1 {
                stops.pop();
            }
            if stops.len() > 200_000 {
                return Err(Error::limit("a curve of a convex hull needs too many points"));
            }
            source.stops = stops;
        }

        let mut raw: Vec<(Vec2, Option<(usize, usize)>)> = points.iter().map(|&p| (p, None)).collect();
        for (s, source) in sources.iter().enumerate() {
            raw.extend(source.stops.iter().enumerate().map(|(i, &t)| (source.point(t), Some((s, i)))));
        }
        // Given points and ends come first among equal places, so that a corner keeps their exact place.
        let rank = |who: &Option<(usize, usize)>| match who {
            None => 0,
            Some((s, i)) if *i == 0 || *i + 1 == sources[*s].stops.len() => 1,
            _ => 2,
        };
        // No -0, which would sort before 0 and spoil the order of the chain.
        raw.iter_mut().for_each(|r| r.0 = r.0 + Vec2::ZERO);
        raw.sort_by(|a, b| a.0.x.total_cmp(&b.0.x).then(a.0.y.total_cmp(&b.0.y)).then(rank(&a.1).cmp(&rank(&b.1))));
        let mut corners: Vec<Corner> = Vec::new();
        for (at, who) in raw {
            let near = corners.iter().enumerate().rev().take_while(|(_, c)| at.x - c.at.x <= OUTSIDE);
            let found = near.filter(|(_, c)| (c.at - at).length() <= OUTSIDE).map(|(i, _)| i).next();
            let place = match found {
                Some(place) => place,
                None => {
                    corners.push(Corner { at, on: Vec::new() });
                    corners.len() - 1
                }
            };
            corners[place].on.extend(who);
        }
        let ring = ring_of(&corners);
        let mut cloud = Cloud { sources, corners, ring };
        cloud.drop_flat();
        cloud.check_width()?;
        Ok(cloud)
    }

    /// The dense point of a curve at a corner.
    pub fn place_of(&self, corner: usize, source: usize) -> Option<usize> {
        self.corners[corner].on.iter().find(|w| w.0 == source).map(|w| w.1)
    }

    /// The curve along which the hull goes from one corner to the next, with the direction in its parameter: +1 rising.
    /// `None` for a straight piece. `last` is taken again if it can.
    pub fn along(&self, from: usize, to: usize, last: Option<usize>) -> Option<(usize, f64)> {
        let (a, b) = (self.corners[from].at, self.corners[to].at);
        let mut found = None;
        for &(s, i) in &self.corners[from].on {
            let source = &self.sources[s];
            let n = source.stops.len();
            for &(s2, j) in &self.corners[to].on {
                if s2 != s {
                    continue;
                }
                let sign = if j == i + 1 || (source.periodic && i + 1 == n && j == 0) {
                    1.0
                } else if i == j + 1 || (source.periodic && i == 0 && j + 1 == n) {
                    -1.0
                } else {
                    continue;
                };
                let (ta, mut tb) = (source.stops[i], source.stops[j]);
                if source.periodic && (tb - ta) * sign < 0.0 {
                    tb += TAU * sign;
                }
                let middle = source.point((ta + tb) / 2.0);
                // The curve may not lie inside, to the left of a hull that goes counter-clockwise.
                if (b - a).cross(middle - a) <= 1e-9 * (b - a).length() && (Some(s) == last || found.is_none()) {
                    found = Some((s, sign));
                }
            }
        }
        found
    }

    /// Leaves out corners that lie on the line between their neighbours, unless a curve leads there.
    fn drop_flat(&mut self) {
        loop {
            let n = self.ring.len();
            if n < 3 {
                return;
            }
            let flat = (0..n).find(|&k| {
                let (p, v, q) = (self.ring[(k + n - 1) % n], self.ring[k], self.ring[(k + 1) % n]);
                let (a, c, b) = (self.corners[p].at, self.corners[v].at, self.corners[q].at);
                let way = b - a;
                way.length() > 0.0
                    && way.cross(c - a).abs() <= OUTSIDE * way.length()
                    && self.along(p, v, None).is_none()
                    && self.along(v, q, None).is_none()
            });
            match flat {
                Some(k) => {
                    self.ring.remove(k);
                }
                None => return,
            }
        }
    }

    fn check_width(&self) -> Result<()> {
        let refused = || Error::refused("a convex hull of points that lie on one line has no area");
        let at: Vec<Vec2> = self.ring.iter().map(|&c| self.corners[c].at).collect();
        if at.len() < 3 && self.sources.iter().all(|s| s.is_line()) {
            return Err(refused());
        }
        if at.is_empty() {
            return Err(refused());
        }
        let far = at
            .iter()
            .copied()
            .fold(at[0], |best, p| if (p - at[0]).length() > (best - at[0]).length() { p } else { best });
        let way = far - at[0];
        let wide = |p: &Vec2| way.length() > 0.0 && way.cross(*p - at[0]).abs() / way.length() > OUTSIDE;
        if !self.corners.iter().any(|c| wide(&c.at)) {
            return Err(refused());
        }
        Ok(())
    }
}

/// Andrew's monotone chain over corners sorted by x, then y, with exact sides.
fn ring_of(corners: &[Corner]) -> Vec<usize> {
    let n = corners.len();
    if n < 3 {
        return (0..n).collect();
    }
    let turns_left = |ring: &[usize], next: usize| {
        let (a, b) = (corners[ring[ring.len() - 2]].at, corners[ring[ring.len() - 1]].at);
        side_of_line(a, b, corners[next].at) == Ordering::Greater
    };
    let half = |order: &mut dyn Iterator<Item = usize>| {
        let mut ring: Vec<usize> = Vec::new();
        for i in order {
            while ring.len() >= 2 && !turns_left(&ring, i) {
                ring.pop();
            }
            ring.push(i);
        }
        ring.pop();
        ring
    };
    let mut ring = half(&mut (0..n));
    ring.extend(half(&mut (0..n).rev()));
    ring
}
