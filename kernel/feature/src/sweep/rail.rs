// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A guide: a second curve beside the path that the outline follows.

use super::road::Road;
use crate::outline::SAME;
use crate::skin::motion::{chain, pieces};
use crate::skin::ring::Piece;
use geom::Segment;
use num::{Error, Result, Vec3};

pub(super) struct Rail {
    path: Vec<Piece>,
    length: f64,
    /// It leads back to its start and goes on there.
    closed: bool,
    name: &'static str,
    /// Where the plane across the path meets it, for places of each piece of the path. Empty when the share of the
    /// length counts.
    marks: Vec<Vec<(f64, f64)>>,
}

/// Along every piece of the path the guide is met at so many places first; between them it is found from the nearest one.
const MARKS: usize = 64;

impl Rail {
    pub fn new(curve: &[Segment], road: &Road, even: bool, name: &'static str) -> Result<Rail> {
        let path = pieces(&chain(curve, name)?);
        let last = &path[path.len() - 1];
        let closed = (last.segment.end_point() - path[0].segment.start_point()).length() <= SAME;
        let mut rail = Rail { length: last.from + last.length, closed, path, name, marks: Vec::new() };
        if even {
            return Ok(rail);
        }
        let mut near = None;
        for stretch in &road.stretches {
            let mut marks = Vec::new();
            for ends in stretch.stops.windows(2) {
                let count = MARKS.div_ceil(stretch.stops.len() - 1).max(8);
                for i in usize::from(!marks.is_empty())..=count {
                    let v = if i == count { ends[1] } else { ends[0] + (ends[1] - ends[0]) * i as f64 / count as f64 };
                    let spot = stretch.spot(v)?;
                    let place = match near {
                        None => rail.first(spot.point, spot.way)?,
                        Some(near) => rail.next(spot.point, spot.way, near)?,
                    };
                    near = Some(place);
                    marks.push((v, place));
                }
            }
            rail.marks.push(marks);
        }
        Ok(rail)
    }

    fn at(&self, length: f64) -> (Vec3, Vec3) {
        let length = if self.closed { length.rem_euclid(self.length) } else { length };
        let next = self.path.partition_point(|piece| piece.from <= length).max(1);
        let piece = &self.path[next - 1];
        piece.at((length - piece.from).clamp(0.0, piece.length))
    }

    /// Where it belongs to a place of the path.
    pub fn meet(&self, road: &Road, k: usize, v: f64) -> Result<Vec3> {
        let stretch = &road.stretches[k];
        if self.marks.is_empty() {
            return Ok(self.at(self.length * (stretch.length(v) / road.length).clamp(0.0, 1.0)).0);
        }
        let marks = &self.marks[k];
        let next = marks.partition_point(|mark| mark.0 <= v).clamp(1, marks.len() - 1);
        let ((from, one), (to, two)) = (marks[next - 1], marks[next]);
        let spot = stretch.spot(v)?;
        let near = one + (two - one) * (v - from) / (to - from);
        Ok(self.at(self.next(spot.point, spot.way, near)?).0)
    }

    fn height(&self, length: f64, point: Vec3, way: Vec3) -> (f64, f64) {
        let (place, ahead) = self.at(length);
        ((place - point).dot(way), ahead.dot(way))
    }

    fn lost(&self) -> Error {
        Error::refused(format!("{} does not reach the plane across the path everywhere", self.name))
    }

    /// The place in the plane that lies nearest to the path.
    fn first(&self, point: Vec3, way: Vec3) -> Result<f64> {
        let count = 256;
        let at = |i: usize| self.length * i as f64 / count as f64;
        let mut best: Option<(f64, f64)> = None;
        for i in 0..count {
            let (one, two) = (self.height(at(i), point, way).0, self.height(at(i + 1), point, way).0);
            let hair = 0.5 * SAME;
            if one * two > 0.0 && one.abs().min(two.abs()) > hair {
                continue;
            }
            let near = if one.abs() < two.abs() { at(i) } else { at(i + 1) };
            let Ok(place) = self.next(point, way, near) else { continue };
            let far = (self.at(place).0 - point).length();
            if best.is_none_or(|best| far < best.1) {
                best = Some((place, far));
            }
        }
        best.map(|best| best.0).ok_or_else(|| self.lost())
    }

    /// The place in the plane, sought from a near one.
    fn next(&self, point: Vec3, way: Vec3, near: f64) -> Result<f64> {
        let mut place = near;
        let mut last = f64::INFINITY;
        for _ in 0..60 {
            let (height, slope) = self.height(place, point, way);
            if slope.abs() < 1e-6 {
                break;
            }
            // At first no step is longer than a tenth of the guide, so that it does not jump to another branch
            let step = (-height / slope).clamp(-0.1 * self.length, 0.1 * self.length);
            let next = if self.closed { place + step } else { (place + step).clamp(0.0, self.length) };
            if (next - place).abs() <= 1e-14 * self.length || height == 0.0 {
                place = next;
                last = self.height(place, point, way).0.abs();
                break;
            }
            place = next;
            last = self.height(place, point, way).0.abs();
        }
        if last > 0.5 * SAME { Err(self.lost()) } else { Ok(place) }
    }
}
