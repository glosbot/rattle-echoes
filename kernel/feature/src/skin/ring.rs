// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

use crate::outline::SAME;
use area2d::{check_area, check_lines};
use geom::{Curve, Frame, Segment, Spline};
use num::{Error, Result, Vec3};
use sketch::Border;
use std::f64::consts::TAU;

/// Directions closer than this go on smoothly.
pub const SMOOTH: f64 = std::f64::consts::PI / 180.0;

/// What a skin runs through: the borders of an area, open outlines, or a single point.
#[derive(Clone, Debug)]
pub(crate) struct Outline {
    pub place: Frame,
    /// The outer border first. None when the skin ends in the origin of `place`.
    pub rings: Vec<Ring>,
    /// The only border leads along an edge and back again.
    pub is_edge: bool,
}

/// One border with the length along it as parameter. A closed one goes on after its end.
#[derive(Clone, Debug)]
pub(crate) struct Ring {
    pub place: Frame,
    pub pieces: Vec<Piece>,
    pub length: f64,
    pub closed: bool,
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Side {
    Ahead,
    Behind,
}

/// One curve of a border in the plane of its section, or of a path.
#[derive(Clone, Debug)]
pub(crate) struct Piece {
    pub segment: Segment,
    /// Where it begins along the ring or the path, and how long it is.
    pub from: f64,
    pub length: f64,
    measured: Option<Measured>,
}

/// A curve whose length is no simple multiple of its parameter, with the length up to each of its knots.
#[derive(Clone, Debug)]
struct Measured {
    spline: Spline,
    marks: Vec<(f64, f64)>,
}

impl Outline {
    /// Refuses borders that cross themselves or each other. For a `solid` they are closed and go around an area.
    pub fn new(place: &Frame, borders: &[Border], solid: bool) -> Result<Outline> {
        let mut rings = borders.iter().map(|border| Ring::new(place, border)).collect::<Result<Vec<Ring>>>()?;
        if solid && rings.iter().any(|ring| !ring.closed) {
            return Err(Error::refused("a solid needs closed outlines"));
        }
        if solid {
            check_area(borders)?
        } else {
            check_lines(borders)?
        }
        if rings.iter().all(|ring| ring.closed) {
            rings.sort_by(|a, b| b.area().abs().total_cmp(&a.area().abs()));
        }
        Ok(Outline { place: *place, rings, is_edge: false })
    }

    /// An open outline in which a skin around an area ends: a border that leads there and back.
    pub fn edge(place: &Frame, border: &Border) -> Result<Outline> {
        check_lines(std::slice::from_ref(border))?;
        let back = border.iter().rev().map(|(number, segment)| (*number, segment.reversed()));
        let both: Border = border.iter().cloned().chain(back).collect();
        Ok(Outline { place: *place, rings: vec![Ring::new(place, &both)?], is_edge: true })
    }

    /// Does an outline end elsewhere than it begins?
    pub fn is_open(borders: &[Border]) -> bool {
        borders.iter().any(|border| match (border.first(), border.last()) {
            (Some((_, first)), Some((_, last))) => (last.end_point() - first.start_point()).length() > SAME,
            _ => false,
        })
    }

    pub fn has_corners(&self) -> bool {
        self.rings.iter().any(|ring| !ring.corners().is_empty())
    }
}

impl Ring {
    fn new(place: &Frame, border: &Border) -> Result<Ring> {
        let mut pieces = Vec::new();
        let mut length = 0.0;
        for (_, segment) in border {
            let piece = Piece::new(segment.clone(), length);
            if !piece.length.is_finite() {
                return Err(Error::refused("a point of the outline is not a finite number"));
            }
            // A piece that is hardly longer than nothing vanishes in its corner
            if piece.length > 4.0 * SAME {
                length += piece.length;
                pieces.push(piece);
            }
        }
        let Some(last) = pieces.last() else {
            return Err(Error::refused("the outline has no curves"));
        };
        let closed = (last.segment.end_point() - pieces[0].segment.start_point()).length() <= SAME;
        for pair in pieces.windows(2) {
            let gap = (pair[1].segment.start_point() - pair[0].segment.end_point()).length();
            if gap > SAME {
                return Err(Error::refused(format!("the outline is open: {gap} mm between two of its curves")));
            }
        }
        for piece in &pieces {
            for t in [piece.segment.start, (piece.segment.start + piece.segment.end) / 2.0, piece.segment.end] {
                let off = piece.segment.curve.point(t).z;
                if off.abs() > SAME {
                    return Err(Error::refused(format!("the outline leaves its plane by {off} mm")));
                }
            }
        }
        Ok(Ring { place: *place, pieces, length, closed })
    }

    /// The same border walked the other way.
    pub fn reversed(&self) -> Ring {
        let mut length = 0.0;
        let mut pieces = Vec::with_capacity(self.pieces.len());
        for piece in self.pieces.iter().rev() {
            pieces.push(Piece::new(piece.segment.reversed(), length));
            length += pieces[pieces.len() - 1].length;
        }
        Ring { place: self.place, pieces, length, closed: self.closed }
    }

    /// Lengths closer than this are the same place.
    pub fn hair(&self) -> f64 {
        1e-9 * self.length
    }

    /// The point and the direction at a length from the start, in the plane of the section. Where two pieces meet,
    /// `side` chooses the one that begins there or the one that ends there.
    fn at(&self, length: f64, side: Side) -> (Vec3, Vec3) {
        let hair = self.hair();
        let mut length = if self.closed { length.rem_euclid(self.length) } else { length };
        if self.closed && side == Side::Behind && length <= hair {
            length = self.length;
        }
        if self.closed && side == Side::Ahead && length >= self.length - hair {
            length = 0.0;
        }
        let reach = if side == Side::Ahead { length + hair } else { length - hair };
        let next = self.pieces.partition_point(|piece| piece.from <= reach);
        let piece = &self.pieces[next.max(1) - 1];
        piece.at((length - piece.from).clamp(0.0, piece.length))
    }

    /// The same in the coordinates of the component.
    pub fn place_at(&self, length: f64, side: Side) -> (Vec3, Vec3) {
        let (point, way) = self.at(length, side);
        (self.place.point(point), self.place.vector(way))
    }

    /// The length at which it is nearest to a point of the component, and how near.
    pub fn nearest(&self, point: Vec3) -> (f64, f64) {
        let point = self.place.local(point);
        let mut best = (0.0, f64::INFINITY);
        for piece in &self.pieces {
            let (length, distance) = piece.nearest(point);
            if distance < best.1 {
                best = (piece.from + length, distance);
            }
        }
        best
    }

    /// The part between two lengths as one curve, when there is one.
    pub fn stretch(&self, from: f64, to: f64) -> Option<Segment> {
        let hair = self.hair();
        let near = |a: f64, b: f64| (a - b).abs() <= hair;
        let around = if self.closed { ((from + hair) / self.length).floor() * self.length } else { 0.0 };
        let (from, to) = (from - around, to - around);
        let piece = self.pieces.iter().find(|p| from >= p.from - hair && from < p.from + p.length - hair)?;
        if near(from, piece.from) && near(to, piece.from + piece.length) {
            return Some(piece.segment.clone());
        }
        let whole = self.closed && self.pieces.len() == 1 && matches!(piece.segment.curve, Curve::Circle { .. });
        if piece.measured.is_some() || !(whole || to <= piece.from + piece.length + hair) {
            return None;
        }
        let Segment { curve, start, end } = &piece.segment;
        let at = |length: f64| start + (end - start) * (length - piece.from) / piece.length;
        Some(Segment { curve: curve.clone(), start: at(from), end: at(to) })
    }

    /// The numbers of the pieces that begin in a corner.
    pub fn corners(&self) -> Vec<usize> {
        let count = self.pieces.len();
        (0..count).filter(|&i| (i > 0 || self.closed) && !self.is_smooth(i)).collect()
    }

    /// Does piece i go on in the direction in which the piece before it ends?
    pub fn is_smooth(&self, i: usize) -> bool {
        let before = &self.pieces[(i + self.pieces.len() - 1) % self.pieces.len()];
        let (one, two) = (before.at(before.length).1, self.pieces[i].at(0.0).1);
        one.cross(two).length() < SMOOTH.sin() && one.dot(two) > 0.0
    }

    /// Does the border go on smoothly at a length? Within a piece it does.
    pub fn goes_on(&self, length: f64) -> bool {
        let hair = 2.0 * self.hair();
        let length = if self.closed { length.rem_euclid(self.length) } else { length };
        let near = |piece: &Piece| {
            let off = (piece.from - length).abs();
            off <= hair || self.closed && self.length - off <= hair
        };
        self.pieces.iter().position(near).is_none_or(|i| (i > 0 || self.closed) && self.is_smooth(i))
    }

    /// The middle of the border, by its length.
    pub fn middle(&self) -> Vec3 {
        let count = 64;
        let at = |i: usize| self.place_at(self.length * (i as f64 + 0.5) / count as f64, Side::Ahead).0;
        (0..count).fold(Vec3::ZERO, |sum, i| sum + at(i)) / count as f64
    }

    /// Positive when it runs counter-clockwise, from a few points.
    pub fn area(&self) -> f64 {
        let count = 64 * self.pieces.len();
        let at = |i: usize| self.at(self.length * i as f64 / count as f64, Side::Ahead).0;
        (0..count).map(|i| at(i).cross(at((i + 1) % count)).z / 2.0).sum()
    }

    /// Where a ray from `middle` in the direction `way` meets the border: of several places the one that fits best.
    pub fn towards(&self, middle: Vec3, way: Vec3) -> f64 {
        let count = 256;
        let normal = self.place.z;
        let angle = |length: f64| {
            let out = self.place_at(length, Side::Ahead).0 - middle;
            way.cross(out).dot(normal).atan2(way.dot(out))
        };
        let step = self.length / count as f64;
        let mut best = (f64::INFINITY, 0.0);
        for i in 0..count {
            let off = angle(step * i as f64);
            if off.abs() < best.0 {
                best = (off.abs(), step * i as f64);
            }
        }
        let (mut low, mut high) = (best.1 - step, best.1 + step);
        let (below, above) = (angle(low), angle(high));
        if best.0 == 0.0 || below * above >= 0.0 || (below - above).abs() > 3.0 {
            return best.1;
        }
        for _ in 0..50 {
            let half = (low + high) / 2.0;
            if angle(half) * below > 0.0 {
                low = half;
            } else {
                high = half;
            }
        }
        (low + high) / 2.0
    }
}

impl Piece {
    pub fn new(segment: Segment, from: f64) -> Piece {
        let (length, measured) = match &segment.curve {
            Curve::Line { .. } => ((segment.end - segment.start).abs(), None),
            Curve::Circle { radius, .. } => (radius * (segment.end - segment.start).abs().min(TAU), None),
            Curve::Ellipse { .. } | Curve::Spline(_) => {
                let measured = Measured::new(segment.to_spline());
                (measured.marks[measured.marks.len() - 1].1, Some(measured))
            }
        };
        Piece { segment, from, length, measured }
    }

    /// The point and the direction at a length from its start.
    pub fn at(&self, length: f64) -> (Vec3, Vec3) {
        if let Some(measured) = &self.measured {
            return measured.at(length);
        }
        let Segment { curve, start, end } = &self.segment;
        let t = start + (end - start) * (length / self.length);
        let way = curve.tangent(t).unwrap_or(Vec3::ZERO);
        (curve.point(t), if end < start { -way } else { way })
    }

    /// The length at which it is nearest to a point, and how near.
    pub fn nearest(&self, point: Vec3) -> (f64, f64) {
        if let Some(measured) = &self.measured {
            let t = measured.spline.nearest(point);
            return (measured.length(t), (measured.spline.point(t) - point).length());
        }
        let Segment { start, end, .. } = &self.segment;
        let t = self.segment.nearest(point);
        ((t - start) / (end - start) * self.length, (self.segment.curve.point(t) - point).length())
    }

    /// The parameter of its spline at a length from its start; of a line or an arc the angle or the length itself.
    pub fn place(&self, length: f64) -> f64 {
        match &self.measured {
            Some(measured) => measured.place(length),
            None => self.segment.start + (self.segment.end - self.segment.start) * (length / self.length),
        }
    }

    /// Into how many parts knots divide it.
    pub fn parts(&self) -> usize {
        self.measured.as_ref().map_or(1, |measured| measured.marks.len() - 1)
    }
}

impl Measured {
    fn new(spline: Spline) -> Measured {
        let (first, last) = spline.domain();
        let mut marks = vec![(first, 0.0)];
        for &knot in spline.knots.iter().filter(|knot| (first..=last).contains(*knot)) {
            let (t, length) = marks[marks.len() - 1];
            if knot > t {
                marks.push((knot, length + spline.length(t, knot)));
            }
        }
        Measured { spline, marks }
    }

    fn at(&self, length: f64) -> (Vec3, Vec3) {
        let [point, way, _] = self.spline.derivatives(self.place(length));
        (point, way.unit().unwrap_or(Vec3::ZERO))
    }

    /// The length up to a parameter.
    fn length(&self, t: f64) -> f64 {
        let next = self.marks.partition_point(|mark| mark.0 <= t).max(1);
        let (from, before) = self.marks[next - 1];
        before + self.spline.length(from, t)
    }

    /// The parameter at a length.
    fn place(&self, length: f64) -> f64 {
        let next = self.marks.partition_point(|mark| mark.1 <= length).clamp(1, self.marks.len() - 1);
        let ((low, before), (high, after)) = (self.marks[next - 1], self.marks[next]);
        let mut t = low + (high - low) * ((length - before) / (after - before)).clamp(0.0, 1.0);
        for _ in 0..20 {
            let speed = self.spline.derivatives(t)[1].length();
            let way = self.spline.length(low, t);
            let step = if speed > 0.0 { (length - before - way) / speed } else { 0.0 };
            let to = (t + step).clamp(low, high);
            let done = (to - t).abs() <= 1e-13 * (high - low);
            t = to;
            if done {
                break;
            }
        }
        t
    }
}
