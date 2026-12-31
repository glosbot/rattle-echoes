// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The upper edge of curves in the half plane.

use super::half::looks;
use super::{COARSEST, STEP};
use geom::crossing::curve_and_curve;
use geom::{Curve, Segment};
use num::{Error, Result, Vec3, root};

/// Of two curves that are this close, in millimetres, neither lies above the other: as close as curves are followed.
const EVEN: f64 = COARSEST;
/// So many places are compared where two curves lie so close that the search for crossings gives up.
const PLACES: usize = 64;

/// A piece of a curve on which the height only rises.
#[derive(Clone, Debug)]
pub(super) struct Upper {
    /// Walked upwards.
    pub curve: Segment,
    low: f64,
    high: f64,
}

/// A part of a rising piece that nothing covers.
#[derive(Clone, Copy, Debug)]
struct Part {
    of: usize,
    low: f64,
    high: f64,
}

impl Upper {
    fn new(curve: Segment) -> Option<Upper> {
        let (low, high) = (curve.start_point().x, curve.end_point().x);
        if high < low {
            return Upper::new(curve.reversed());
        }
        (high - low > STEP).then_some(Upper { curve, low, high })
    }

    /// The pieces of a curve on which the height only rises, or only falls.
    pub fn rising(curve: &Segment) -> Vec<Upper> {
        let mut stops = vec![curve.start];
        if !matches!(curve.curve, Curve::Line { .. }) {
            let speed = |t: f64| {
                let [_, first, second] = curve.curve.derivatives(t);
                (first.x, second.x)
            };
            for pair in looks(curve).windows(2) {
                let (a, b) = (speed(pair[0]).0, speed(pair[1]).0);
                if a * b < 0.0 {
                    let (low, high) = (pair[0].min(pair[1]), pair[0].max(pair[1]));
                    stops.extend(root(speed, low, high));
                } else if b == 0.0 && a != 0.0 && pair[1] != curve.end {
                    stops.push(pair[1]);
                }
            }
        }
        stops.push(curve.end);
        let piece = |pair: &[f64]| Upper::new(Segment { curve: curve.curve.clone(), start: pair[0], end: pair[1] });
        stops.windows(2).filter_map(piece).collect()
    }

    pub fn ends(&self) -> [Vec3; 2] {
        [self.curve.start_point(), self.curve.end_point()]
    }

    /// The parameter at a height.
    fn at(&self, height: f64) -> f64 {
        if height <= self.low {
            return self.curve.start;
        }
        if height >= self.high {
            return self.curve.end;
        }
        let Segment { curve, start, end } = &self.curve;
        if let Curve::Line { .. } = curve {
            return start + (end - start) * ((height - self.low) / (self.high - self.low));
        }
        let off = |t: f64| {
            let [p, by, _] = curve.derivatives(t);
            (p.x - height, by.x)
        };
        root(off, start.min(*end), start.max(*end)).unwrap_or(if height - self.low < self.high - height {
            *start
        } else {
            *end
        })
    }

    /// The distance from the axis at a height.
    pub fn above(&self, height: f64) -> f64 {
        self.curve.curve.point(self.at(height)).y
    }

    fn between(&self, low: f64, high: f64) -> Segment {
        Segment { curve: self.curve.curve.clone(), start: self.at(low), end: self.at(high) }
    }

    /// Whether a place lies outside of this piece by more than some room, or not beside it at all.
    pub fn is_short_of(&self, place: Vec3, room: f64) -> bool {
        if place.x < self.low - room || place.x > self.high + room {
            return true;
        }
        let highest = [place.x - room, place.x, place.x + room].map(|height| self.above(height));
        highest.into_iter().all(|above| place.y > above + room)
    }
}

/// The upper edge of all pieces, in rising order. Where there is nothing at some height it has a gap.
pub(super) fn upper(pieces: Vec<Upper>) -> Result<Vec<Upper>> {
    let mut parts: Vec<Vec<Part>> =
        pieces.iter().enumerate().map(|(of, own)| vec![Part { of, low: own.low, high: own.high }]).collect();
    // Two and two, so that each piece is compared only with what is left of the others
    while parts.len() > 1 {
        let mut next = Vec::with_capacity(parts.len().div_ceil(2));
        for pair in parts.chunks(2) {
            next.push(match pair {
                [one, two] => over(&pieces, one, two)?,
                [one] => one.clone(),
                _ => Vec::new(),
            });
        }
        parts = next;
    }
    let Some(mut parts) = parts.pop() else { return Ok(Vec::new()) };
    // What is too short to be seen goes to its neighbour
    for i in 1..parts.len() {
        if (parts[i].low - parts[i - 1].high).abs() <= STEP {
            parts[i].low = parts[i - 1].high;
        }
    }
    let piece = |part: &Part| Upper::new(pieces[part.of].between(part.low, part.high));
    Ok(parts.iter().filter_map(piece).collect())
}

fn over(pieces: &[Upper], one: &[Part], two: &[Part]) -> Result<Vec<Part>> {
    let mut stops: Vec<f64> = one.iter().chain(two).flat_map(|part| [part.low, part.high]).collect();
    stops.sort_by(f64::total_cmp);
    stops.dedup();
    let mut result: Vec<Part> = Vec::new();
    let mut put = |of: usize, low: f64, high: f64| match result.last_mut() {
        Some(last) if last.of == of && last.high >= low - STEP => last.high = high,
        Some(last) if high - low <= STEP && last.high >= low - STEP => last.high = high.min(pieces[last.of].high),
        _ => result.push(Part { of, low, high }),
    };
    let (mut i, mut j) = (0, 0);
    for pair in stops.windows(2) {
        let (low, high) = (pair[0], pair[1]);
        let covers = |parts: &[Part], i: &mut usize| {
            while *i < parts.len() && parts[*i].high <= low {
                *i += 1;
            }
            parts.get(*i).filter(|part| part.low <= low && part.high >= high).map(|part| part.of)
        };
        match (covers(one, &mut i), covers(two, &mut j)) {
            (Some(a), Some(b)) => {
                let mut from = low;
                let mut cuts = crossings(&pieces[a], &pieces[b], low, high)?;
                cuts.push(high);
                for to in cuts {
                    if to <= from {
                        continue;
                    }
                    let middle = (from + to) / 2.0;
                    let (above, other) = (pieces[a].above(middle), pieces[b].above(middle));
                    let first = if (above - other).abs() <= EVEN {
                        rank(&pieces[a]) <= rank(&pieces[b])
                    } else {
                        above > other
                    };
                    put(if first { a } else { b }, from, to);
                    from = to;
                }
            }
            (Some(of), None) | (None, Some(of)) => put(of, low, high),
            (None, None) => {}
        }
    }
    Ok(result)
}

/// Of curves that lie on each other the simpler one is kept.
fn rank(piece: &Upper) -> usize {
    match &piece.curve.curve {
        Curve::Line { .. } => 0,
        Curve::Circle { .. } => 1,
        Curve::Ellipse { .. } => 2,
        Curve::Spline(spline) => 2 + spline.points.len(),
    }
}

/// The heights between two others at which two pieces cross.
fn crossings(a: &Upper, b: &Upper, low: f64, high: f64) -> Result<Vec<f64>> {
    let (one, two) = (a.between(low, high), b.between(low, high));
    let is_apart = |one: &Segment, two: &Segment| {
        let ((least, _), (_, most)) = (one.bounds(), two.bounds());
        least.y > most.y + EVEN
    };
    if is_apart(&one, &two) || is_apart(&two, &one) || one.start == one.end || two.start == two.end {
        return Ok(Vec::new());
    }
    let mut heights: Vec<f64> = match curve_and_curve(&one, &two) {
        Ok(found) => {
            let ends = found.along.iter().flat_map(|&(from, to)| [from, to]);
            found.places.iter().map(|place| place.t).chain(ends).map(|t| one.curve.point(t).x).collect()
        }
        Err(_) => {
            let gap = |height: f64| a.above(height) - b.above(height);
            let at = |i: usize| low + (high - low) * i as f64 / PLACES as f64;
            let changes = (0..PLACES).filter(|&i| gap(at(i)) * gap(at(i + 1)) < 0.0);
            changes.filter_map(|i| root(|height| (gap(height), 0.0), at(i), at(i + 1))).collect()
        }
    };
    if heights.iter().any(|height| !height.is_finite()) {
        return Err(Error::broken("two curves of an outline cross at no place"));
    }
    heights.retain(|&height| low < height && height < high);
    heights.sort_by(f64::total_cmp);
    Ok(heights)
}
