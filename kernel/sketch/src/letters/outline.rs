// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The outlines of letters: lines and Bézier curves, their areas and their centres.

use num::Vec2;

/// A piece of an outline from where the last one ended. The points of a curve are those of a Bézier curve; the last one
/// is its end.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Piece {
    /// Straight to its end.
    Line(Vec2),
    /// Degree 2, as in TrueType fonts: the point that pulls it, and its end.
    Quadratic(Vec2, Vec2),
    /// Degree 3, as in PostScript fonts: the two points that pull it, and its end.
    Cubic(Vec2, Vec2, Vec2),
}

/// A closed line: the last piece ends exactly at `start`.
#[derive(Clone, Debug, PartialEq)]
pub struct Contour {
    /// Where the first piece begins.
    pub start: Vec2,
    /// One after the other.
    pub pieces: Vec<Piece>,
}

/// The outline of a letter as the font has it, y upwards. Contours may overlap: a point belongs to the letter when they
/// go around it, with those of opposite direction taken off. A space has none.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Outline {
    /// The outer borders and the holes, in the order of the font.
    pub contours: Vec<Contour>,
}

impl Piece {
    /// The point where it ends.
    pub fn end(&self) -> Vec2 {
        match *self {
            Piece::Line(end) | Piece::Quadratic(_, end) | Piece::Cubic(_, _, end) => end,
        }
    }

    /// The same piece walked from its end to `start`, where it began.
    fn reversed(&self, start: Vec2) -> Piece {
        match *self {
            Piece::Line(_) => Piece::Line(start),
            Piece::Quadratic(a, _) => Piece::Quadratic(a, start),
            Piece::Cubic(a, b, _) => Piece::Cubic(b, a, start),
        }
    }
}

/// Five places between 0 and 1 with their weights (Gauss): exact for polynomials up to degree 9.
const GAUSS: [(f64, f64); 5] = [
    (0.046910077030668, 0.118463442528094545),
    (0.230765344947158, 0.239314335249683235),
    (0.5, 0.284444444444444444),
    (0.769234655052842, 0.239314335249683235),
    (0.953089922969332, 0.118463442528094545),
];

impl Contour {
    /// Each piece with the point where it begins.
    pub fn walk(&self) -> impl Iterator<Item = (Vec2, Piece)> + '_ {
        let mut end = self.start;
        self.pieces.iter().map(move |piece| (std::mem::replace(&mut end, piece.end()), *piece))
    }

    /// The same line walked the other way.
    pub fn reversed(&self) -> Contour {
        let mut pieces: Vec<Piece> = self.walk().map(|(start, piece)| piece.reversed(start)).collect();
        pieces.reverse();
        Contour { start: self.start, pieces }
    }

    /// The contour in another place: `x` and `y` are where a step of length 1 to the right and one upwards lead.
    pub fn moved(&self, origin: Vec2, x: Vec2, y: Vec2) -> Contour {
        let to = |p: Vec2| origin + x * p.x + y * p.y;
        let pieces = self.pieces.iter().map(|piece| match *piece {
            Piece::Line(a) => Piece::Line(to(a)),
            Piece::Quadratic(a, b) => Piece::Quadratic(to(a), to(b)),
            Piece::Cubic(a, b, c) => Piece::Cubic(to(a), to(b), to(c)),
        });
        Contour { start: to(self.start), pieces: pieces.collect() }
    }

    /// The area inside, negative when the contour runs clockwise.
    pub fn area(&self) -> f64 {
        let mut sum = 0.0;
        for (p, piece) in self.walk() {
            // The triangle with the start of the contour, then what lies between the chord and the curve.
            sum += (p - self.start).cross(piece.end() - self.start) / 2.0;
            match piece {
                Piece::Line(_) => {}
                Piece::Quadratic(a, b) => sum += (a - p).cross(b - p) / 3.0,
                Piece::Cubic(a, b, c) => {
                    let (a, b, c) = (a - p, b - p, c - p);
                    sum += (a.cross(b) + a.cross(c) + b.cross(c) * 2.0) * 0.15;
                }
            }
        }
        sum
    }

    /// The sum of all steps from a point to the area inside, each times the size of what is there: the area times the
    /// step to its centre.
    pub fn moment(&self, from: Vec2) -> Vec2 {
        let mut sum = Vec2::ZERO;
        for (p, piece) in self.walk() {
            // The thin triangles from the point to the curve have their centres at two thirds of the way to it.
            let mut add = |at: Vec2, slope: Vec2, weight: f64| sum = sum + at * (at.cross(slope) * weight / 3.0);
            let p = p - from;
            match piece {
                Piece::Line(b) => {
                    let b = b - from;
                    add((p + b) / 2.0, b - p, 1.0);
                }
                Piece::Quadratic(a, b) => {
                    let (a, b) = (a - from, b - from);
                    for (t, weight) in GAUSS {
                        let (u, v) = (p + (a - p) * t, a + (b - a) * t);
                        add(u + (v - u) * t, (v - u) * 2.0, weight);
                    }
                }
                Piece::Cubic(a, b, c) => {
                    let (a, b, c) = (a - from, b - from, c - from);
                    for (t, weight) in GAUSS {
                        let (u, v, w) = (p + (a - p) * t, a + (b - a) * t, b + (c - b) * t);
                        let (u, v) = (u + (v - u) * t, v + (w - v) * t);
                        add(u + (v - u) * t, (v - u) * 3.0, weight);
                    }
                }
            }
        }
        sum
    }
}

impl Outline {
    /// The sum of the contours' areas. It is the letter's own area when no two contours of one direction overlap.
    pub fn area(&self) -> f64 {
        self.contours.iter().map(|contour| contour.area()).sum()
    }

    /// The lowest and the highest corner of the smallest box around the outline, `None` for an empty one.
    pub fn bounds(&self) -> Option<(Vec2, Vec2)> {
        let first = self.contours.first()?.start;
        let (mut low, mut high) = (first, first);
        for (p, piece) in self.contours.iter().flat_map(|contour| contour.walk()) {
            let (x, y) = match piece {
                Piece::Line(a) => (range(&[p.x, a.x]), range(&[p.y, a.y])),
                Piece::Quadratic(a, b) => (range(&[p.x, a.x, b.x]), range(&[p.y, a.y, b.y])),
                Piece::Cubic(a, b, c) => (range(&[p.x, a.x, b.x, c.x]), range(&[p.y, a.y, b.y, c.y])),
            };
            low = Vec2::new(low.x.min(x.0), low.y.min(y.0));
            high = Vec2::new(high.x.max(x.1), high.y.max(y.1));
        }
        Some((low, high))
    }

    /// The lowest and the highest corner of the box around all points of the outline, `None` for an empty one. The points
    /// that pull a curve count too, so it can be larger than [`Outline::bounds`]. This is the box that Windows tells of a
    /// letter.
    pub fn frame(&self) -> Option<(Vec2, Vec2)> {
        let first = self.contours.first()?.start;
        let (mut low, mut high) = (first, first);
        let mut take = |points: &[Vec2]| {
            for p in points {
                low = Vec2::new(low.x.min(p.x), low.y.min(p.y));
                high = Vec2::new(high.x.max(p.x), high.y.max(p.y));
            }
        };
        for (start, piece) in self.contours.iter().flat_map(|contour| contour.walk()) {
            match piece {
                Piece::Line(a) => take(&[start, a]),
                Piece::Quadratic(a, b) => take(&[start, a, b]),
                Piece::Cubic(a, b, c) => take(&[start, a, b, c]),
            }
        }
        Some((low, high))
    }
}

/// The smallest and the largest value of a Bézier curve in one direction.
fn range(p: &[f64]) -> (f64, f64) {
    let last = p[p.len() - 1];
    let (mut low, mut high) = (p[0].min(last), p[0].max(last));
    // It leaves its ends' range only where its slope is 0: a + b t + c t² = 0.
    let (a, b, c) = match *p {
        [p0, p1, p2] => (p1 - p0, p0 - 2.0 * p1 + p2, 0.0),
        [p0, p1, p2, p3] => (p1 - p0, 2.0 * (p0 - 2.0 * p1 + p2), p3 - p0 + 3.0 * (p1 - p2)),
        _ => return (low, high),
    };
    let root = (b * b - 4.0 * a * c).max(0.0).sqrt();
    // Of the two usual forms of the solution, this one stays exact when c is small or 0.
    let q = -0.5 * (b + if b < 0.0 { -root } else { root });
    for t in [a / q, q / c] {
        if t > 0.0 && t < 1.0 {
            let mut points = p.to_vec();
            while points.len() > 1 {
                for i in 1..points.len() {
                    points[i - 1] += (points[i] - points[i - 1]) * t;
                }
                points.pop();
            }
            low = low.min(points[0]);
            high = high.max(points[0]);
        }
    }
    (low, high)
}
