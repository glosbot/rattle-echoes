// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! An outline as the search sees it: checked, its borders the right way round, and as polygons.

use area2d::{Area, Border};
use geom::{Curve, Segment, Spline};
use num::{Error, Result, Vec2, Vec3};
use std::f64::consts::TAU;

/// The most corners of the polygons of one outline.
const MOST_CORNERS: usize = 4000;

/// A checked outline.
pub struct Outline {
    /// The outer border counter-clockwise, then the holes clockwise, pieces of the given curves.
    pub borders: Vec<Border>,
    /// The area without the holes, in square millimetres.
    pub size: f64,
}

impl Outline {
    /// Refuses borders that are open, empty, cross or lie wrongly, and turns them the right way round.
    pub fn new(area: &Area) -> Result<Outline> {
        if area.borders.is_empty() || area.borders.iter().any(Vec::is_empty) {
            return Err(Error::argument("an outline is empty"));
        }
        let mut closed = Vec::with_capacity(area.borders.len());
        for (i, border) in area.borders.iter().enumerate() {
            let finite = |s: &Segment| {
                let ends = [s.start_point(), s.end_point()];
                s.start.is_finite() && s.end.is_finite() && ends.iter().all(|p| p.length().is_finite() && p.z == 0.0)
            };
            if !border.iter().all(|(_, s)| finite(s)) {
                return Err(Error::argument("an outline has to lie in the plane z = 0 and be finite"));
            }
            let border = area2d::closed(border).map_err(|e| Error::argument(e.text))?;
            let mut points = Vec::new();
            for (_, segment) in &border {
                polygon(segment, 0.01, &[], &mut points)?;
            }
            let area = signed_area(&points);
            if area == 0.0 {
                return Err(Error::argument("a border of an outline encloses nothing"));
            }
            let turn = (area > 0.0) != (i == 0);
            closed.push(if turn { border.iter().rev().map(|(n, s)| (*n, s.reversed())).collect() } else { border });
        }
        area2d::check_area(&closed).map_err(|e| Error::argument(e.text))?;
        let mut joined = area2d::join(&closed)?;
        match joined.pop() {
            Some(one) if joined.is_empty() && one.borders.len() == closed.len() => {
                Ok(Outline { borders: one.borders, size: one.size })
            }
            _ => Err(Error::argument("the borders of an outline do not bound one area with its holes")),
        }
    }

    /// Whether any curve of it is no straight line.
    pub fn bends(&self) -> bool {
        self.borders.iter().flatten().any(|(_, s)| !matches!(s.curve, Curve::Line { .. }))
    }

    /// Whether it has splines: only their extreme points are not corners of the polygons.
    pub fn has_splines(&self) -> bool {
        self.borders.iter().flatten().any(|(_, s)| matches!(s.curve, Curve::Spline(_)))
    }

    /// The borders as polygons whose chords are at most `tolerance` from the curves. The extreme points in the
    /// directions of `ways` are corners, so that the box of the polygon is that of the outline.
    pub fn polygons(&self, tolerance: f64, ways: &[Vec2]) -> Result<Vec<Vec<Vec2>>> {
        let mut loops = Vec::with_capacity(self.borders.len());
        let mut total = 0;
        for border in &self.borders {
            let mut points = Vec::new();
            for (_, segment) in border {
                polygon(segment, tolerance, ways, &mut points)?;
            }
            points.dedup_by(|a, b| (*a - *b).length() < 1e-9);
            if points.len() > 1 && (points[0] - points[points.len() - 1]).length() < 1e-9 {
                points.pop();
            }
            total += points.len();
            if total > MOST_CORNERS {
                return Err(Error::limit("an outline needs more than 4000 corners; use a coarser tolerance"));
            }
            loops.push(points);
        }
        Ok(loops)
    }
}

/// The area inside a closed loop, positive counter-clockwise.
pub fn signed_area(points: &[Vec2]) -> f64 {
    let Some(&first) = points.first() else { return 0.0 };
    points.windows(2).map(|p| (p[0] - first).cross(p[1] - first)).sum::<f64>() / 2.0
}

fn flat(p: Vec3) -> Vec2 {
    Vec2::new(p.x, p.y)
}

/// Adds the corners of one segment to `points`, without its end: the next segment begins there.
fn polygon(segment: &Segment, tolerance: f64, ways: &[Vec2], points: &mut Vec<Vec2>) -> Result<()> {
    let (start, end) = (segment.start, segment.end);
    let bend = |a: f64, b: f64, radius: f64| {
        // The largest step of the angle whose chord is `tolerance` from a circle of this radius.
        let step = (8.0 * tolerance / radius).sqrt().min(TAU / 8.0);
        let count = ((b - a).abs() / step).ceil().max(1.0);
        if count > MOST_CORNERS as f64 {
            return Err(Error::limit("a curve needs more than 4000 corners; use a coarser tolerance"));
        }
        Ok(count as usize)
    };
    match &segment.curve {
        Curve::Line { .. } => points.push(flat(segment.start_point())),
        Curve::Circle { frame, radius: major } | Curve::Ellipse { frame, major, .. } => {
            let minor = if let Curve::Ellipse { minor, .. } = segment.curve { minor } else { *major };
            let mut stops = vec![start, end];
            // Where the tangent is square to one of the ways.
            for way in ways {
                let (x, y) = (flat(frame.x).dot(*way), flat(frame.y).dot(*way));
                let first = (minor * y).atan2(major * x);
                let low = start.min(end);
                let t = low + (first - low).rem_euclid(TAU);
                if t < start.max(end) {
                    stops.push(t);
                }
            }
            stops.sort_by(f64::total_cmp);
            stops.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
            if end < start {
                stops.reverse();
            }
            for pair in stops.windows(2) {
                let count = bend(pair[0], pair[1], *major)?;
                for k in 0..count {
                    let t = pair[0] + (pair[1] - pair[0]) * k as f64 / count as f64;
                    points.push(flat(segment.curve.point(t)));
                }
            }
        }
        Curve::Spline(spline) => {
            let (low, high) = (start.min(end), start.max(end));
            let (first, last) = spline.domain();
            let piece = spline.piece(low.max(first), high.min(last));
            let mut found = Vec::new();
            for bezier in piece.beziers()? {
                flatten(&bezier, tolerance, 0, &mut found)?;
            }
            found.push(flat(piece.point(piece.domain().1)));
            if end < start {
                found.reverse();
            }
            found.pop();
            points.extend(found);
        }
    }
    Ok(())
}

/// A Bézier piece stays in the hull of its points: cut in halves until they lie near the chord.
fn flatten(piece: &Spline, tolerance: f64, depth: usize, points: &mut Vec<Vec2>) -> Result<()> {
    let (a, b) = (flat(piece.points[0]), flat(piece.points[piece.points.len() - 1]));
    let way = b - a;
    let near = |p: &Vec3| {
        let q = flat(*p) - a;
        let t = if way.dot(way) > 0.0 { (q.dot(way) / way.dot(way)).clamp(0.0, 1.0) } else { 0.0 };
        (q - way * t).length() <= tolerance
    };
    if piece.points.iter().all(near) {
        points.push(a);
        return Ok(());
    }
    if depth > 24 || points.len() > MOST_CORNERS {
        return Err(Error::limit("a spline needs more than 4000 corners; use a coarser tolerance"));
    }
    let (first, last) = piece.domain();
    let (one, two) = piece.split((first + last) / 2.0);
    flatten(&one, tolerance, depth + 1, points)?;
    flatten(&two, tolerance, depth + 1, points)
}
