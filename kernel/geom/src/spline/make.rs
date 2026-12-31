// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! New splines: through points, through section curves, along a straight or a round way, and exact arcs.

use super::basis::{domain, shares, span};
use super::net::{Rows, Weighted, join, part};
use crate::{Curve, Frame, Segment, Spline, SplineSurface};
use num::Vec3;
use std::f64::consts::FRAC_PI_2;

impl Spline {
    /// The curve of degree 3 through all points, bent as evenly as possible, with the length of the straight ways
    /// between them as parameter. `start` and `end` are the directions in which it leaves the first point and reaches
    /// the last one. An end without a direction follows the four points next to it, as in OpenCascade; two points give
    /// a line and three a parabola when neither end has a direction.
    ///
    /// Neighbours must not lie on one another.
    pub fn through(points: &[Vec3], start: Option<Vec3>, end: Option<Vec3>) -> Result<Spline, &'static str> {
        if !(points.iter().all(|p| p.is_finite()) && [start, end].iter().flatten().all(|way| way.is_finite())) {
            return Err("a point or an end direction is infinite or not a number");
        }
        let places = lengths(points)?;
        let net = join(points, &[]);
        let direction = |way: Option<Vec3>| match way {
            Some(way) => Ok(Some(vec![Weighted { p: way.unit().ok_or("an end direction has no length")?, w: 0.0 }])),
            None => Ok(None),
        };
        let rows = through(&net, 1, &places, direction(start)?, direction(end)?)?;
        Ok(Spline { degree: rows.degree, knots: rows.knots, points: part(&rows.net, false).0, weights: Vec::new() })
    }

    /// The closed curve of degree 3 through all points, equally smooth in all of them. The first point is not repeated.
    pub fn through_closed(points: &[Vec3]) -> Result<Spline, &'static str> {
        if !(points.iter().all(|p| p.is_finite())) {
            return Err("a point or an end direction is infinite or not a number");
        }
        if points.len() < 3 {
            return Err("a closed curve needs three points");
        }
        let mut around = points.to_vec();
        around.push(points[0]);
        let places = lengths(&around)?;
        let rows = through_around(&join(points, &[]), 1, &places)?;
        Ok(Spline { degree: 3, knots: rows.knots, points: part(&rows.net, false).0, weights: Vec::new() })
    }
}

impl Segment {
    /// The same piece as a spline, exactly. It runs from the start to the end; for arcs the parameter is the angle at
    /// the ends of each quarter, and nearly the angle between them.
    pub fn to_spline(&self) -> Spline {
        let (low, high) = (self.start.min(self.end), self.start.max(self.end));
        let spline = match &self.curve {
            Curve::Line { .. } => Spline {
                degree: 1,
                knots: vec![low, low, high, high],
                points: vec![self.curve.point(low), self.curve.point(high)],
                weights: Vec::new(),
            },
            Curve::Circle { frame, radius } => arc(frame, *radius, *radius, low, high),
            Curve::Ellipse { frame, major, minor } => arc(frame, *major, *minor, low, high),
            // A piece without a length is its one point. It gets the parameters from there to 1 further on: a
            // spline without a domain has no points
            Curve::Spline(spline) if low == high => Spline {
                degree: 1,
                knots: vec![low, low, low + 1.0, low + 1.0],
                points: vec![spline.point(low); 2],
                weights: Vec::new(),
            },
            Curve::Spline(spline) => {
                if spline.domain() == (low, high) {
                    (**spline).clone()
                } else {
                    spline.piece(low, high)
                }
            }
        };
        if self.start <= self.end { spline } else { spline.reversed() }
    }
}

fn arc(frame: &Frame, major: f64, minor: f64, from: f64, to: f64) -> Spline {
    let (count, corners) = quarters(from, to);
    let place = |corner: &(f64, f64, f64)| frame.origin + frame.x * (major * corner.0) + frame.y * (minor * corner.1);
    Spline {
        degree: 2,
        knots: quarter_knots(from, to, count),
        points: corners.iter().map(place).collect(),
        weights: corners.iter().map(|corner| corner.2).collect(),
    }
}

/// The corners of an arc around 0 with radius 1, and their weights: ends and middle corners in turn.
fn quarters(from: f64, to: f64) -> (usize, Vec<(f64, f64, f64)>) {
    // A piece that `check` refuses must not take all memory: 100000 turns are the most
    let count = ((to - from) / FRAC_PI_2 - 1e-9).ceil().clamp(1.0, 400_000.0) as usize;
    let half = (to - from) / (2 * count) as f64;
    let mut corners = Vec::with_capacity(2 * count + 1);
    for i in 0..=2 * count {
        let (sin, cos) = (from + half * i as f64).sin_cos();
        corners.push(if i % 2 == 0 { (cos, sin, 1.0) } else { (cos / half.cos(), sin / half.cos(), half.cos()) });
    }
    (count, corners)
}

fn quarter_knots(from: f64, to: f64, count: usize) -> Vec<f64> {
    let mut knots = vec![from; 3];
    for i in 1..count {
        let knot = from + (to - from) * i as f64 / count as f64;
        knots.extend([knot, knot]);
    }
    knots.extend([to; 3]);
    knots
}

impl SplineSurface {
    /// The surface through several curves: u runs along them, v from one to the next. The curves get the same degree
    /// and knots first, and their parameters run from 0 to 1; so points with the same share of the parameter are
    /// joined. With `straight` the way from curve to curve is a line, otherwise it bends evenly as in
    /// `Spline::through`. `start` and `end` are the derivatives by v at the first and the last curve; v runs from 0 to 1.
    pub fn through(
        curves: &[Spline],
        straight: bool,
        start: Option<Vec3>,
        end: Option<Vec3>,
    ) -> Result<SplineSurface, &'static str> {
        if ![start, end].iter().flatten().all(|way| way.is_finite()) {
            return Err("a derivative at a curve is infinite or not a number");
        }
        let Sections { degree, knots, net, places } = sections(curves, false)?;
        let width = net.len() / curves.len();
        let weighted = curves.iter().any(|curve| !curve.weights.is_empty());
        let rows = if straight {
            let mut across = vec![places[0]];
            across.extend_from_slice(&places);
            across.push(places[places.len() - 1]);
            Rows { degree: 1, knots: across, width, net }
        } else {
            let way = |way: Option<Vec3>, row: usize| {
                way.map(|way| (0..width).map(|j| Weighted { p: way * net[row * width + j].w, w: 0.0 }).collect())
            };
            through(&net, width, &places, way(start, 0), way(end, curves.len() - 1))?
        };
        Ok(across(degree, knots, rows, weighted))
    }

    /// The same around a ring: behind the last curve comes the first one again.
    pub fn through_closed(curves: &[Spline]) -> Result<SplineSurface, &'static str> {
        if curves.len() < 3 {
            return Err("a closed surface needs three curves");
        }
        let Sections { degree, knots, net, places } = sections(curves, true)?;
        let weighted = curves.iter().any(|curve| !curve.weights.is_empty());
        let rows = through_around(&net, net.len() / curves.len(), &places)?;
        Ok(across(degree, knots, rows, weighted))
    }

    /// What a curve covers when it moves along `way`. u runs along the curve, v from 0 to 1 along the way.
    pub fn extruded(curve: &Spline, way: Vec3) -> SplineSurface {
        let double = |values: &[f64]| values.iter().flat_map(|&w| [w, w]).collect();
        SplineSurface {
            degree_u: curve.degree,
            degree_v: 1,
            knots_u: curve.knots.clone(),
            knots_v: vec![0.0, 0.0, 1.0, 1.0],
            points: curve.points.iter().flat_map(|&p| [p, p + way]).collect(),
            weights: double(&curve.weights),
        }
    }

    /// What a curve covers when it turns around the z axis of a frame, exactly. u is the angle at every quarter, counted
    /// from where the curve lies; v runs along the curve.
    pub fn revolved(curve: &Spline, axis: &Frame, from: f64, to: f64) -> SplineSurface {
        let (count, corners) = quarters(from, to);
        let mut points = Vec::with_capacity(corners.len() * curve.points.len());
        let mut weights = Vec::with_capacity(points.capacity());
        for (cos, sin, w) in corners {
            for (j, &p) in curve.points.iter().enumerate() {
                let height = axis.z * (p - axis.origin).dot(axis.z);
                let out = p - axis.origin - height;
                points.push(axis.origin + height + out * cos + axis.z.cross(out) * sin);
                weights.push(w * if curve.weights.is_empty() { 1.0 } else { curve.weights[j] });
            }
        }
        SplineSurface {
            degree_u: 2,
            degree_v: curve.degree,
            knots_u: quarter_knots(from, to, count),
            knots_v: curve.knots.clone(),
            points,
            weights,
        }
    }
}

/// Curves brought to one degree and one set of knots.
struct Sections {
    degree: usize,
    knots: Vec<f64>,
    /// The points, one row for each curve.
    net: Vec<Weighted>,
    /// Where the curves lie along v, from 0 to 1.
    places: Vec<f64>,
}

fn sections(curves: &[Spline], closed: bool) -> Result<Sections, &'static str> {
    if curves.len() < 2 {
        return Err("a surface needs two curves");
    }
    let all = alike(curves)?;
    let (degree, knots) = (all[0].degree, all[0].knots.clone());
    // Each point of the net has its own way across; their mean says where the curves lie
    let width = all[0].net.len();
    let steps = if closed { curves.len() } else { curves.len() - 1 };
    let mut shares = vec![0.0; steps];
    let mut ways = 0;
    for j in 0..width {
        let at = |k: usize| all[k % curves.len()].net[j].point();
        let long: Vec<f64> = (0..steps).map(|k| (at(k + 1) - at(k)).length()).collect();
        let whole: f64 = long.iter().sum();
        if whole > 0.0 {
            ways += 1;
            for (share, length) in shares.iter_mut().zip(&long) {
                *share += length / whole;
            }
        }
    }
    if ways == 0 || shares.contains(&0.0) {
        return Err("two neighbouring curves are the same");
    }
    let mut across = vec![0.0];
    for share in &shares {
        across.push(across[across.len() - 1] + share / ways as f64);
    }
    across[steps] = 1.0;
    let net = all.into_iter().flat_map(|rows| rows.net).collect();
    Ok(Sections { degree, knots, net, places: across })
}

/// The points of several curves with one degree and the same knots, from 0 to 1. The curves keep their shape and the shares
/// of their parameters.
pub(crate) fn alike(curves: &[Spline]) -> Result<Vec<Rows>, &'static str> {
    for curve in curves {
        curve.check()?;
    }
    let degree = curves.iter().map(|curve| curve.degree).max().unwrap_or(1);
    let mut all: Vec<Rows> = Vec::new();
    for curve in curves {
        let (first, last) = curve.domain();
        let mut rows = curve.piece(first, last).raised(degree).rows();
        for knot in &mut rows.knots {
            *knot = (*knot - first) / (last - first);
        }
        all.push(rows);
    }
    // Knots that differ only by rounding become the same
    let mut places: Vec<f64> = all.iter().flat_map(|rows| rows.knots.iter().copied()).collect();
    places.sort_by(f64::total_cmp);
    places.dedup_by(|b, a| *b - *a <= 1e-9);
    for rows in &mut all {
        for knot in &mut rows.knots {
            let near = places.partition_point(|&p| p < *knot - 1e-9);
            *knot = places[near.min(places.len() - 1)];
        }
        without_hairs(rows);
    }
    let mut knots = Vec::new();
    for &place in &places {
        let times = all.iter().map(|rows| rows.multiplicity(place)).max().unwrap_or(0);
        knots.extend(std::iter::repeat_n(place, times));
    }
    for rows in &mut all {
        rows.add_knots(&knots);
    }
    if all.iter().any(|rows| rows.net.len() != all[0].net.len()) {
        return Err("curves that do not come to the same knots");
    }
    Ok(all)
}

/// Takes out the pieces of a curve that have no length since their knots became one. Such a knot is there more often than
/// a curve can use: its first point stays, at the end of the curve its last one, and the others go.
fn without_hairs(rows: &mut Rows) {
    let degree = rows.degree;
    let mut from = 0;
    while from < rows.knots.len() {
        let times = rows.knots[from..].iter().take_while(|knot| **knot == rows.knots[from]).count();
        let at_end = from == 0 || from + times == rows.knots.len();
        let most = if at_end { degree + 1 } else { degree };
        let surplus = times.saturating_sub(most);
        if surplus > 0 {
            let first = if from == 0 {
                1
            } else if at_end {
                from - 1
            } else {
                from
            };
            rows.net.drain(first..first + surplus);
            rows.knots.drain(from..from + surplus);
        }
        from += times - surplus;
    }
}

fn across(degree: usize, knots: Vec<f64>, rows: Rows, weighted: bool) -> SplineSurface {
    let (points, weights) = part(&Rows::turned(&rows.net, rows.width), weighted);
    SplineSurface { degree_u: degree, degree_v: rows.degree, knots_u: knots, knots_v: rows.knots, points, weights }
}

fn lengths(points: &[Vec3]) -> Result<Vec<f64>, &'static str> {
    if points.len() < 2 {
        return Err("a curve needs two points");
    }
    let mut result = vec![0.0];
    for i in 1..points.len() {
        let length = (points[i] - points[i - 1]).length();
        if !(length > 1e-9 && length.is_finite()) {
            return Err("two neighbouring points are the same");
        }
        result.push(result[i - 1] + length);
    }
    Ok(result)
}

/// The spline through rows of points at the places. The ends have derivatives there, or follow their neighbours.
pub(crate) fn through(
    net: &[Weighted],
    width: usize,
    places: &[f64],
    start: Option<Vec<Weighted>>,
    end: Option<Vec<Weighted>>,
) -> Result<Rows, &'static str> {
    let count = places.len();
    let (first, last) = (places[0], places[count - 1]);
    if start.is_none() && end.is_none() && count <= 3 {
        // The one polynomial through all points
        let degree = count - 1;
        let mut knots = vec![first; degree + 1];
        knots.extend(vec![last; degree + 1]);
        let matrix = places.iter().map(|&t| shares::<1>(&knots, degree, degree, t)[0][..count].to_vec()).collect();
        return Ok(Rows { degree, width, net: solve(matrix, net.to_vec(), width)?, knots });
    }
    let near = count.min(4);
    let next_to = |rows: std::ops::Range<usize>, at: usize| slopes(net, width, places, &rows.collect::<Vec<_>>(), at);
    let start = start.unwrap_or_else(|| next_to(0..near, 0));
    let end = end.unwrap_or_else(|| next_to(count - near..count, count - 1));
    let mut knots = vec![first; 3];
    knots.extend_from_slice(places);
    knots.extend([last; 3]);
    let mut matrix = Vec::with_capacity(count + 2);
    let mut right = Vec::with_capacity((count + 2) * width);
    let line = |t: f64, order: usize| {
        let s = span(&knots, 3, t);
        let mut line = vec![0.0; count + 2];
        line[s - 3..=s].copy_from_slice(&shares::<3>(&knots, 3, s, t)[order][..4]);
        line
    };
    for (i, &t) in places.iter().enumerate() {
        if i == count - 1 {
            matrix.push(line(last, 1));
            right.extend_from_slice(&end);
        }
        matrix.push(line(t, 0));
        right.extend_from_slice(&net[i * width..(i + 1) * width]);
        if i == 0 {
            matrix.push(line(first, 1));
            right.extend_from_slice(&start);
        }
    }
    Ok(Rows { degree: 3, net: solve(matrix, right, width)?, width, knots })
}

/// The derivative at place `at` of the one polynomial through the rows of points with the numbers `rows`.
pub(crate) fn slopes(net: &[Weighted], width: usize, places: &[f64], rows: &[usize], at: usize) -> Vec<Weighted> {
    let t = places[at];
    let mut result = vec![Weighted::ZERO; width];
    for &i in rows {
        // The derivative at t of the polynomial that is 1 at place i and 0 at the others
        let mut slope = 0.0;
        for &skipped in rows.iter().filter(|&&k| k != i) {
            let mut product = 1.0 / (places[i] - places[skipped]);
            for &k in rows.iter().filter(|&&k| k != i && k != skipped) {
                product *= (t - places[k]) / (places[i] - places[k]);
            }
            slope += product;
        }
        for (j, sum) in result.iter_mut().enumerate() {
            *sum = sum.add(net[i * width + j], slope);
        }
    }
    result
}

/// The same around a ring. `places` has one more entry than there are rows: where the first one comes again.
pub(crate) fn through_around(net: &[Weighted], width: usize, places: &[f64]) -> Result<Rows, &'static str> {
    let count = places.len() - 1;
    let whole = places[count] - places[0];
    // Knot i + 3 is place i; before and behind them the ring goes on
    let knots: Vec<f64> = (0..count + 7)
        .map(|k| {
            let i = k + count * 3 - 3;
            places[i % count] + whole * ((i / count) as f64 - 3.0)
        })
        .collect();
    let mut matrix = Vec::with_capacity(count);
    for i in 0..count {
        let share = shares::<1>(&knots, 3, i + 3, knots[i + 3])[0];
        let mut line = vec![0.0; count];
        for (k, value) in share.iter().enumerate().take(4) {
            line[(i + k) % count] += value;
        }
        matrix.push(line);
    }
    let mut points = solve(matrix, net.to_vec(), width)?;
    points.extend_from_within(..3 * width);
    let around = Rows { degree: 3, knots, width, net: points };
    let (first, last) = domain(&around.knots, 3);
    Ok(around.piece(first, last))
}

/// Solves matrix x = right, where each entry of x and right is a row of `width`. The matrix is mostly zero.
pub(crate) fn solve(
    mut matrix: Vec<Vec<f64>>,
    mut right: Vec<Weighted>,
    width: usize,
) -> Result<Vec<Weighted>, &'static str> {
    let count = matrix.len();
    for i in 0..count {
        let mut best = i;
        for k in i + 1..count {
            if matrix[k][i].abs() > matrix[best][i].abs() {
                best = k;
            }
        }
        if matrix[best][i].abs() < 1e-13 {
            return Err("the points do not settle a curve");
        }
        if best != i {
            matrix.swap(i, best);
            for j in 0..width {
                right.swap(i * width + j, best * width + j);
            }
        }
        let pivot = matrix[i].clone();
        let end = pivot.iter().rposition(|&value| value != 0.0).unwrap_or(i) + 1;
        for k in i + 1..count {
            let factor = matrix[k][i] / pivot[i];
            if factor != 0.0 {
                for j in i..end {
                    matrix[k][j] -= factor * pivot[j];
                }
                for j in 0..width {
                    right[k * width + j] = right[k * width + j].add(right[i * width + j], -factor);
                }
            }
        }
    }
    for i in (0..count).rev() {
        for k in i + 1..count {
            let factor = matrix[i][k];
            if factor != 0.0 {
                for j in 0..width {
                    right[i * width + j] = right[i * width + j].add(right[k * width + j], -factor);
                }
            }
        }
        for j in 0..width {
            right[i * width + j] = Weighted::ZERO.add(right[i * width + j], 1.0 / matrix[i][i]);
        }
    }
    Ok(right)
}
