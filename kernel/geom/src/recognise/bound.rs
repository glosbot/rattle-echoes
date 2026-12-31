// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! How far a spline leaves a shape, everywhere and not only at places.
//!
//! The equation of a shape, such as x² + y² - r² = 0, with a piece of a spline in it is a polynomial. In Bezier's form its
//! numbers enclose all of its values, and so give a bound for the distance. Where the bound is much larger than what is seen
//! at places, the piece is cut in halves.

use crate::spline::net::Piece;
use crate::{Curve, Frame, Surface};
use num::Vec3;
use std::cmp::Ordering;
use std::collections::BinaryHeap;

/// So many pieces are looked at before the bound is taken as it is.
const MOST: usize = 6000;
/// A bound below this, in millimetres, is not made smaller.
const ENOUGH: f64 = 1e-9;

/// A polynomial in one or two parameters. Its numbers are those of Bezier's form times their binomials, so that a product
/// is a plain sum over all pairs.
#[derive(Clone, Debug)]
pub struct Poly {
    /// Numbers along u and along v: one more than the degrees.
    count: [usize; 2],
    values: Vec<f64>,
}

impl Poly {
    fn new(count: [usize; 2], value: impl Fn(usize) -> f64) -> Poly {
        let row = |count: usize| {
            let mut row = vec![1.0; count];
            for i in 1..count {
                row[i] = row[i - 1] * (count - i) as f64 / i as f64;
            }
            row
        };
        let (along_u, along_v) = (row(count[0]), row(count[1]));
        let values =
            (0..count[0] * count[1]).map(|k| value(k) * along_u[k / count[1]] * along_v[k % count[1]]).collect();
        Poly { count, values }
    }

    /// The product of two.
    pub fn times(&self, other: &Poly) -> Poly {
        let count = [self.count[0] + other.count[0] - 1, self.count[1] + other.count[1] - 1];
        let mut values = vec![0.0; count[0] * count[1]];
        for (k, a) in self.values.iter().enumerate() {
            let (i, j) = (k / self.count[1], k % self.count[1]);
            for (l, row) in other.values.chunks(other.count[1]).enumerate() {
                let start = (i + l) * count[1] + j;
                for (value, b) in values[start..start + row.len()].iter_mut().zip(row) {
                    *value += a * b;
                }
            }
        }
        Poly { count, values }
    }

    /// This plus `factor` times another one of the same degrees.
    pub fn plus(&self, other: &Poly, factor: f64) -> Poly {
        let values = self.values.iter().zip(&other.values).map(|(a, b)| a + factor * b).collect();
        Poly { count: self.count, values }
    }

    /// The derivative by u, over a piece that is 1 wide.
    pub fn slope(&self) -> Poly {
        let (n, width) = (self.count[0] - 1, self.count[1]);
        if n == 0 {
            return Poly { count: [1, width], values: vec![0.0; width] };
        }
        // For p = sum c(i) t^i (1-t)^(n-i): p' has (i+1) c(i+1) - (n-i) c(i) at t^i (1-t)^(n-1-i)
        let at = |i: usize, j: usize| self.values[i * width + j];
        let value = |k: usize| {
            let (i, j) = (k / width, k % width);
            (i + 1) as f64 * at(i + 1, j) - (n - i) as f64 * at(i, j)
        };
        Poly { count: [n, width], values: (0..n * width).map(value).collect() }
    }

    /// The smallest and the largest value of this divided by another one of the same degrees that is above 0.
    pub fn range(&self, below: &Poly) -> (f64, f64) {
        let parts = self.values.iter().zip(&below.values).map(|(a, b)| a / b);
        parts.fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), part| {
            if part.is_nan() { (f64::NEG_INFINITY, f64::INFINITY) } else { (low.min(part), high.max(part)) }
        })
    }
}

/// The three coordinates of a piece in a frame, each times the weight, and the weight.
pub struct Local {
    pub x: Poly,
    pub y: Poly,
    pub z: Poly,
    pub w: Poly,
}

impl Local {
    pub fn new(piece: &Piece, frame: &Frame) -> Local {
        let points: Vec<Vec3> = piece.net.iter().map(|q| frame.local(q.point()) * q.w).collect();
        let count = [piece.count_u, piece.count_v];
        Local {
            x: Poly::new(count, |k| points[k].x),
            y: Poly::new(count, |k| points[k].y),
            z: Poly::new(count, |k| points[k].z),
            w: Poly::new(count, |k| piece.net[k].w),
        }
    }
}

/// How far x is from r at most, when x² - r² is no larger than `off`, and neither is below 0.
fn off_root(off: f64, r: f64) -> f64 {
    if off < r * r { off / (r + (r * r - off).sqrt()) } else { off.sqrt() }
}

fn largest((low, high): (f64, f64)) -> f64 {
    high.max(-low)
}

/// No point of a piece lies farther from a surface than this. Spline surfaces have no such bound.
pub fn beside_surface(surface: &Surface, piece: &Piece) -> f64 {
    let (Surface::Plane { frame }
    | Surface::Cylinder { frame, .. }
    | Surface::Cone { frame, .. }
    | Surface::Sphere { frame, .. }
    | Surface::Torus { frame, .. }) = surface
    else {
        return f64::INFINITY;
    };
    // A cone is looked at from its tip, where rounding would count most
    let frame = match surface {
        Surface::Cone { radius, half_angle, .. } => {
            Frame { origin: frame.origin - frame.z * (radius / half_angle.tan()), ..*frame }
        }
        _ => *frame,
    };
    let Local { x, y, z, w } = Local::new(piece, &frame);
    let ww = w.times(&w);
    let around = || x.times(&x).plus(&y.times(&y), 1.0);
    match surface {
        Surface::Plane { .. } => largest(z.range(&w)),
        Surface::Cylinder { radius, .. } => off_root(largest(around().plus(&ww, -radius * radius).range(&ww)), *radius),
        Surface::Sphere { radius, .. } => {
            off_root(largest(around().plus(&z.times(&z), 1.0).plus(&ww, -radius * radius).range(&ww)), *radius)
        }
        Surface::Cone { half_angle, .. } => {
            let slope = half_angle.tan();
            let off = largest(around().plus(&z.times(&z), -slope * slope).range(&ww));
            let (low, high) = z.range(&w);
            let near = if low > 0.0 { low } else { (-high).max(0.0) } * slope.abs();
            half_angle.cos() * off_root(off, near)
        }
        Surface::Torus { major, minor, .. } => {
            let round = around();
            let whole = round.plus(&z.times(&z), 1.0).plus(&ww, major * major - minor * minor);
            let off = whole.times(&whole).plus(&round.times(&ww), -4.0 * major * major);
            let off = largest(off.range(&ww.times(&ww)));
            // With s the distance from the middle of the tube and t the one from its middle on the other side of the axis:
            // off = (s² - minor²)(t² - minor²), and t² = s² + 4 major out
            let out = round.range(&ww).0.max(0.0).sqrt();
            let half = 2.0 * major * out;
            let left = half * half - off;
            if left > 0.0 { off_root(off / (half + left.sqrt()), *minor) } else { f64::INFINITY }
        }
        Surface::Spline(_) => f64::INFINITY,
    }
}

/// The same for a curve.
pub fn beside_curve(curve: &Curve, piece: &Piece) -> f64 {
    match curve {
        Curve::Line { origin, direction } => {
            let away = |p: Vec3| (p - *origin).cross(*direction).length();
            piece.net.iter().map(|q| away(q.point())).fold(0.0, f64::max)
        }
        Curve::Circle { frame, radius } => beside_ellipse(frame, *radius, *radius, piece),
        Curve::Ellipse { frame, major, minor } => beside_ellipse(frame, *major, *minor, piece),
        Curve::Spline(_) => f64::INFINITY,
    }
}

fn beside_ellipse(frame: &Frame, major: f64, minor: f64, piece: &Piece) -> f64 {
    let Local { x, y, z, w } = Local::new(piece, frame);
    let (ww, share) = (w.times(&w), major / minor);
    let off = x.times(&x).plus(&y.times(&y), share * share).plus(&ww, -major * major);
    let off = largest(off.range(&ww)) / (major * major);
    if off >= 1.0 {
        return f64::INFINITY;
    }
    // Seen from the centre the point lies on an ellipse that is larger or smaller by this share: its size is off by `flat`
    let flat = major * off / (1.0 + (1.0 - off).sqrt());
    // The size grows by 1 for each millimetre away from a tip of the ellipse, and faster beside its flat sides. It is a
    // convex function, so it changes at least by its slope at the place that is nearer to a tip.
    let ((y_low, y_high), (x_low, x_high)) = (y.range(&w), x.range(&w));
    let beside = (y_low.max(-y_high) - flat).max(0.0) / (x_high.max(-x_low) + flat);
    let steep = (share * beside).powi(2);
    (flat * ((1.0 + steep) / (1.0 + share * share * steep)).sqrt()).hypot(largest(z.range(&w)))
}

struct Entry {
    bound: f64,
    piece: Piece,
}

impl PartialEq for Entry {
    fn eq(&self, other: &Entry) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for Entry {}

impl PartialOrd for Entry {
    fn partial_cmp(&self, other: &Entry) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Entry {
    fn cmp(&self, other: &Entry) -> Ordering {
        self.bound.total_cmp(&other.bound)
    }
}

/// The largest distance of pieces from a shape, at most a twentieth too large where it matters, never too small. `None` when
/// it is above `within`, or when that much cannot be shown. `bound` is one of the functions above, `at` the distance of a
/// point.
pub fn farthest(
    pieces: Vec<Piece>,
    within: f64,
    bound: &dyn Fn(&Piece) -> f64,
    at: &dyn Fn(Vec3) -> f64,
) -> Option<f64> {
    let mut seen = 0.0f64;
    let mut look = |piece: Piece| {
        let corner = piece.net[0].point();
        let there = [0, piece.count_v - 1, piece.net.len() - piece.count_v, piece.net.len() - 1];
        for i in there {
            seen = seen.max(at(piece.net[i].point()));
        }
        // No point is farther from the corner than the hull reaches
        let reach = piece.net.iter().map(|q| (q.point() - corner).length()).fold(0.0, f64::max);
        let (by_way, by_hull) = (at(corner) + reach, bound(&piece));
        let bound = if by_hull.is_nan() { by_way } else { by_hull.min(by_way) };
        (Entry { bound, piece }, seen)
    };
    let mut heap = BinaryHeap::with_capacity(pieces.len());
    let mut low = 0.0;
    for piece in pieces {
        let (entry, seen) = look(piece);
        low = seen;
        if !(seen <= within) {
            return None;
        }
        heap.push(entry);
    }
    for _ in 0..MOST {
        let most = heap.peek()?.bound;
        if most <= within && most <= (1.05 * low).max(ENOUGH.min(within)) {
            return Some(most);
        }
        for half in heap.pop()?.piece.halves() {
            let (entry, seen) = look(half);
            low = seen;
            if !(seen <= within) {
                return None;
            }
            heap.push(entry);
        }
    }
    Some(heap.peek()?.bound).filter(|most| *most <= within)
}

/// Whether a polynomial over a piece of a curve never falls below 0, but for rounding. `polynomial` makes it for a piece.
pub fn never_below(pieces: Vec<Piece>, polynomial: &dyn Fn(&Piece) -> Poly) -> bool {
    let mut left = pieces;
    let mut steps = 0;
    while let Some(piece) = left.pop() {
        let Poly { values, .. } = polynomial(&piece);
        let size = piece.net.iter().map(|q| q.p.length()).fold(0.0, f64::max);
        let reach = piece.net.iter().map(|q| (q.p - piece.net[0].p).length()).fold(0.0, f64::max);
        let rounding = 1e-12 * size.max(1e-300) * size.max(reach);
        let (first, last) = (values[0], values[values.len() - 1]);
        if first < -rounding || last < -rounding {
            return false;
        }
        if values.iter().all(|&value| value >= -rounding) {
            continue;
        }
        steps += 1;
        if steps > MOST {
            return false;
        }
        left.extend(piece.halves_u());
    }
    true
}
