// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Facets of spline surfaces, by the rules of `facets`.
//!
//! - Inside, the triangles lie on a grid of u and v that depends on the surface alone. The points on the four sides
//!   depend on the edge curves alone. A strip of triangles joins each side to the nearest line of the grid.
//! - A grid line closer to a side than half a step is left out there, unless the surface has a kink on it. So is an
//!   extra line that is nearer to a side than the distance. Where a strip is too wide for the distance, a line halfway
//!   is put in, and single points where that would be too near.
//! - A wall that is straight in one direction, as an extruded or a lofted one, needs no grid when its triangles stay
//!   close enough without.

use crate::facets::{Patch, SAME, stops};
use crate::mend::{Corner, Shape, Triangle, mend, off_surface};
use crate::spline::basis::smooth_parts;
use crate::{Curve, Segment, Spline, SplineSurface};
use num::{Error, Result, Vec3};
use std::sync::Arc;

/// The steps between two knots become 1, 2, 4, 8 ..., so finer places contain the coarser ones.
pub(crate) fn doubled(places: &[f64], knots: &[f64]) -> Vec<f64> {
    let mut result = vec![places[0]];
    let mut begin = 0;
    for (i, &to) in places.iter().enumerate().skip(1) {
        if knots.get(knots.partition_point(|knot| *knot < to)) == Some(&to) {
            let (from, steps) = (places[begin], (i - begin).next_power_of_two());
            result.extend((1..steps).map(|k| from + (to - from) * (k as f64 / steps as f64)));
            result.push(to);
            begin = i;
        }
    }
    result
}

/// How far the parameter runs along 1e-6 mm of the curve, roughly. `None` when the whole curve is a point.
pub(crate) fn sameness(points: impl Iterator<Item = Vec3>, domain: (f64, f64)) -> Option<f64> {
    let points: Vec<Vec3> = points.collect();
    let length: f64 = points.windows(2).map(|pair| (pair[1] - pair[0]).length()).sum();
    (length > SAME).then(|| SAME * (domain.1 - domain.0) / length)
}

/// Points along a line with rising u or v. A closed line ends with its first point.
type Chain = Vec<Corner>;

/// The points of the sides. `[0][0]` runs along u at the lowest v, `[1][1]` along v at the highest u. There is none
/// where the surface is closed.
type Sides = [[Option<Chain>; 2]; 2];

/// The share of the distance that a triangle may lie away at the places that are looked at.
const CLOSE: f64 = 0.9;

/// Not among the points yet.
const NONE: u32 = u32::MAX;

struct Cloth<'a> {
    surface: &'a SplineSurface,
    /// The lowest and the highest u, then v.
    ends: [(f64, f64); 2],
    closed: [bool; 2],
    /// The grid lines with both ends and the extra lines.
    stops: [Vec<f64>; 2],
    distance: f64,
}

impl SplineSurface {
    /// `Surface::facets`, with rising u and v.
    pub(crate) fn patch(&self, u: (f64, f64), v: (f64, f64), distance: f64, extra: (&[f64], &[f64])) -> Result<Patch> {
        let (ends, domains, extra) = ([u, v], [self.domain_u(), self.domain_v()], [extra.0, extra.1]);
        let off = |axis: usize| {
            let ((low, high), (first, last)) = (ends[axis], domains[axis]);
            ((low - first) / (last - first), (last - high) / (last - first))
        };
        for axis in [0, 1] {
            let (before, behind) = off(axis);
            let width = 1.0 - before - behind;
            if width.is_nan() || width <= 1e-9 || before < -1e-9 || behind < -1e-9 {
                return Err(Error::refused(format!(
                    "facets beyond the end of a spline surface, or of a piece without width: {u:?}, {v:?}"
                )));
            }
        }
        let whole = |axis: usize| off(axis).0 < 1e-10 && off(axis).1 < 1e-10;
        let closed = [whole(0) && self.is_closed_u(), whole(1) && self.is_closed_v()];
        let (us, vs) = self.facets(distance);
        let regular = [doubled(&us, &self.knots_u), doubled(&vs, &self.knots_v)];
        let (count_u, count_v) = (self.count_u(), self.count_v());
        // The longest line of the net decides.
        let along_u =
            (0..count_v).filter_map(|j| sameness((0..count_u).map(|i| self.points[i * count_v + j]), domains[0]));
        let along_v = self.points.chunks(count_v).filter_map(|line| sameness(line.iter().copied(), domains[1]));
        let (Some(same_u), Some(same_v)) = (along_u.reduce(f64::min), along_v.reduce(f64::min)) else {
            return Err(Error::refused("facets of a spline surface that is only a curve or a point"));
        };
        let same = [same_u, same_v];
        let stops = [0, 1]
            .map(|axis| stops(ends[axis], extra[axis].iter().copied(), regular[axis].iter().copied(), same[axis]));
        let cloth = Cloth { surface: self, ends, closed, stops, distance };
        let (points, sides) = cloth.sides(extra)?;
        let straight = [0, 1].into_iter().find_map(|axis| cloth.with_whole_lines(axis, &points, &sides));
        Ok(straight.unwrap_or_else(|| cloth.with_frame(points, &sides, extra)))
    }
}

/// `None` when the curve is a point.
pub(crate) fn with_length(line: Spline, (start, end): (f64, f64)) -> Option<Segment> {
    let is_point = line.points.iter().all(|p| (*p - line.points[0]).length() < SAME);
    (!is_point).then(|| Segment { curve: Curve::Spline(Arc::new(line)), start, end })
}

impl Shape for SplineSurface {
    fn point(&self, u: f64, v: f64) -> Vec3 {
        self.point(u, v)
    }

    fn normal(&self, u: f64, v: f64) -> Option<Vec3> {
        self.normal(u, v)
    }

    fn gap(&self, u: f64, v: f64, at: Vec3) -> f64 {
        (self.point(u, v) - at).length()
    }
}

impl Cloth<'_> {
    /// The corner on a line that runs along an axis.
    fn corner(&self, axis: usize, along: f64, across: f64) -> Corner {
        let place = if axis == 0 { [along, across] } else { [across, along] };
        Corner { place, at: self.surface.point(place[0], place[1]), point: NONE, free: None }
    }

    /// The points of the patch so far, and the sides that they form.
    fn sides(&self, extra: [&[f64]; 2]) -> Result<(Vec<Vec3>, Sides)> {
        let end = |axis: usize, side: usize| if side == 0 { self.ends[axis].0 } else { self.ends[axis].1 };
        let places = |axis: usize, side: usize| -> Result<Option<Vec<f64>>> {
            let across = end(1 - axis, side);
            let line = if axis == 0 { self.surface.line_at_v(across) } else { self.surface.line_at_u(across) };
            with_length(line, self.ends[axis]).map(|line| line.facets(self.distance, extra[axis])).transpose()
        };
        let lines = [[places(0, 0)?, places(0, 1)?], [places(1, 0)?, places(1, 1)?]];
        // The four corners, by the sides of u and v. Those of a closed side or of one without length are one point.
        let mut points = Vec::new();
        let mut numbers = [[0, 1], [2, 3]];
        let mut free = [[None; 2]; 2];
        for axis in [0, 1] {
            for side in [0, 1] {
                let (a, b) = if axis == 0 { ([0, side], [1, side]) } else { ([side, 0], [side, 1]) };
                let is_point = lines[axis][side].is_none();
                if self.closed[axis] || is_point {
                    let (from, to) = (numbers[b[0]][b[1]], numbers[a[0]][a[1]]);
                    numbers.iter_mut().flatten().filter(|number| **number == from).for_each(|number| *number = to);
                }
                if is_point {
                    free[a[0]][a[1]] = Some(axis);
                    free[b[0]][b[1]] = Some(axis);
                }
            }
        }
        let mut known = [NONE; 4];
        let sides = [0, 1].map(|axis| {
            [0, 1].map(|side| {
                if self.closed[1 - axis] {
                    return None;
                }
                let line = lines[axis][side].clone().unwrap_or_else(|| vec![self.ends[axis].0]);
                let last = line.len() - 1;
                let chain = line.iter().enumerate().map(|(i, &along)| {
                    let mut corner = self.corner(axis, along, end(1 - axis, side));
                    if i == 0 || i == last {
                        let along = usize::from(i > 0);
                        let (a, b) = if axis == 0 { (along, side) } else { (side, along) };
                        corner.free = free[a][b];
                        let known = &mut known[numbers[a][b]];
                        if *known == NONE {
                            *known = points.len() as u32;
                            points.push(corner.at);
                        }
                        corner.point = *known;
                        corner.at = points[*known as usize];
                    } else {
                        corner.point = points.len() as u32;
                        points.push(corner.at);
                    }
                    corner
                });
                Some(chain.collect())
            })
        });
        Ok((points, sides))
    }

    /// Lines along one axis from side to side. That goes when the sides have their points just where the lines are, and
    /// when the edges at both ends are close enough to the next line.
    fn with_whole_lines(&self, axis: usize, points: &[Vec3], sides: &Sides) -> Option<Patch> {
        let across = &self.stops[1 - axis];
        let [Some(left), Some(right)] = &sides[1 - axis] else { return None };
        let [Some(first), Some(last)] = &sides[axis] else { return None };
        let fits = |side: &Chain| {
            side.len() == across.len() && side.iter().zip(across).all(|(corner, stop)| corner.place[1 - axis] == *stop)
        };
        if self.closed != [false; 2] || !fits(left) || !fits(right) {
            return None;
        }
        let last_line = across.len() - 1;
        let apart = |side: usize, next: usize| self.is_apart(1 - axis, across[next], across[side]);
        if last_line > 1 && !(apart(0, 1) && apart(last_line, last_line - 1)) {
            return None;
        }
        let inner = &self.stops[axis][1..self.stops[axis].len() - 1];
        let mut points = points.to_vec();
        let mut chains = vec![first.clone()];
        for k in 1..last_line {
            let mut chain = vec![left[k]];
            for &along in inner {
                let corner = self.corner(axis, along, across[k]);
                chain.push(Corner { point: points.len() as u32, ..corner });
                points.push(corner.at);
            }
            chain.push(right[k]);
            chains.push(chain);
        }
        chains.push(last.clone());
        let strips: Vec<_> = chains.windows(2).map(|pair| strip(axis, &pair[0], &pair[1])).collect();
        if !strips[0].iter().chain(&strips[strips.len() - 1]).all(|triangle| self.is_close(triangle)) {
            return None;
        }
        let mut all = strips.concat();
        // The strips at both ends hang on the points of the sides, so they are looked at as a whole.
        let net = strips[0].len()..(all.len() - strips[strips.len() - 1].len()).max(strips[0].len());
        mend(self.surface, &mut points, &mut all, net, CLOSE * self.distance);
        Some(Patch { points, triangles: all.iter().map(|triangle| triangle.map(|corner| corner.point)).collect() })
    }

    /// The grid in the middle, and a strip along each side.
    fn with_frame(&self, mut points: Vec<Vec3>, sides: &Sides, extra: [&[f64]; 2]) -> Patch {
        let mut lines = [0, 1]
            .map(|axis| if self.closed[axis] { self.stops[axis].clone() } else { self.inner_lines(axis, extra[axis]) });
        loop {
            let mut enough = true;
            for axis in [0, 1] {
                let [Some(low), Some(high)] = &sides[axis] else { continue };
                let across = 1 - axis;
                for side in [0, 1] {
                    let (edge, end) = if side == 0 { (low, self.ends[across].0) } else { (high, self.ends[across].1) };
                    let next = if side == 0 { lines[across].first() } else { lines[across].last() };
                    // Without a line between them, the other edge is next.
                    let other = if side == 0 { self.ends[across].1 } else { self.ends[across].0 };
                    let opposite = if side == 0 { high } else { low };
                    let chain: Chain = match next {
                        Some(&next) => lines[axis].iter().map(|&along| self.corner(axis, along, next)).collect(),
                        None => opposite.clone(),
                    };
                    let next = next.copied().unwrap_or(other);
                    let strip = if side == 0 { strip(axis, edge, &chain) } else { strip(axis, &chain, edge) };
                    let widths = lines[axis].iter().map(|along| self.width(across, *along, end, next));
                    let room = widths.fold(f64::INFINITY, f64::min);
                    // Both lines bulge sideways by less than half of the distance, so two strips that are wider than it
                    // do not fold. In a narrower one single points do.
                    if room > 2.0 * self.distance && !strip.iter().all(|triangle| self.is_close(triangle)) {
                        let place = if side == 0 { 0 } else { lines[across].len() };
                        lines[across].insert(place, (end + next) / 2.0);
                        enough = false;
                    }
                }
            }
            if enough {
                break;
            }
        }
        let [us, vs] = &lines;
        let own = us.len() - usize::from(self.closed[0]);
        let mut rows: Vec<Chain> = Vec::with_capacity(vs.len());
        for (j, &v) in vs.iter().enumerate() {
            if self.closed[1] && j + 1 == vs.len() {
                let again = rows[0].iter().map(|corner| Corner { place: [corner.place[0], v], ..*corner }).collect();
                rows.push(again);
                continue;
            }
            let mut row: Chain = Vec::with_capacity(us.len());
            for &u in &us[..own] {
                let corner = self.corner(0, u, v);
                row.push(Corner { point: points.len() as u32, ..corner });
                points.push(corner.at);
            }
            if self.closed[0] {
                row.push(Corner { place: [us[own], v], ..row[0] });
            }
            rows.push(row);
        }
        let mut all: Vec<Triangle> = rows.windows(2).flat_map(|pair| strip(0, &pair[0], &pair[1])).collect();
        let grid = all.len();
        for axis in [0, 1] {
            let [Some(low), Some(high)] = &sides[axis] else { continue };
            if lines[1 - axis].is_empty() {
                all.extend(strip(axis, low, high));
                continue;
            }
            let line = |last: bool| -> Chain {
                match (axis, last) {
                    (0, false) => rows[0].clone(),
                    (0, true) => rows[rows.len() - 1].clone(),
                    (_, false) => rows.iter().map(|row| row[0]).collect(),
                    (_, true) => rows.iter().map(|row| row[row.len() - 1]).collect(),
                }
            };
            all.extend(strip(axis, low, &line(false)));
            all.extend(strip(axis, &line(true), high));
        }
        mend(self.surface, &mut points, &mut all, 0..grid, CLOSE * self.distance);
        Patch { points, triangles: all.iter().map(|triangle| triangle.map(|corner| corner.point)).collect() }
    }

    /// The lines that cross an axis between both ends. Only where the surface is closed the other way there may be
    /// none.
    fn inner_lines(&self, axis: usize, extra: &[f64]) -> Vec<f64> {
        let (knots, degree) = if axis == 0 {
            (&self.surface.knots_u, self.surface.degree_u)
        } else {
            (&self.surface.knots_v, self.surface.degree_v)
        };
        let kinks = smooth_parts(knots, degree);
        let stops = &self.stops[axis];
        let last = stops.len() - 1;
        let stays = |i: usize, side: usize, next: usize| {
            let gap = |a: usize, b: usize| (stops[a] - stops[b]).abs();
            let is_extra = |i: usize| extra.contains(&stops[i]);
            // Lines of the grid alone are never near each other, only extra ones come in between.
            kinks.contains(&stops[i])
                || (is_extra(i) || gap(i, side) >= gap(i, next) / 2.0)
                    && (!is_extra(i) && !is_extra(next) || self.is_apart(axis, stops[i], stops[side]))
        };
        let (mut from, mut to) = (1, last);
        while from < to && !stays(from, 0, from + 1) {
            from += 1;
        }
        while from < to && !stays(to - 1, last, to - 2) {
            to -= 1;
        }
        let mut inner = stops[from..to].to_vec();
        if inner.is_empty() && !self.closed[1 - axis] {
            inner.push((self.ends[axis].0 + self.ends[axis].1) / 2.0);
        }
        inner
    }

    /// How far apart two lines are that cross an axis, square to them.
    fn width(&self, axis: usize, along: f64, one: f64, two: f64) -> f64 {
        let [p, q] = [one, two].map(|t| self.corner(1 - axis, along, t));
        let slopes = self.surface.derivatives(p.place[0], p.place[1]);
        let way = q.at - p.at;
        let line = if axis == 0 { slopes.v } else { slopes.u };
        line.unit().map_or(way.length(), |line| line.cross(way).length())
    }

    /// Are two lines that cross an axis farther apart than the distance? Each bulges sideways by up to half of it, so
    /// the triangles between two that are nearer can fold.
    fn is_apart(&self, axis: usize, one: f64, two: f64) -> bool {
        let along = &self.stops[1 - axis];
        let last = along.len() - 1;
        let middle = (last == 1).then_some((along[0] + along[1]) / 2.0);
        let is_wide = |t: f64| self.width(axis, t, one, two) > self.distance;
        // At an end they can meet in a pole.
        let meet = |t: f64| (self.corner(1 - axis, t, one).at - self.corner(1 - axis, t, two).at).length() < SAME;
        let ends = [along[0], along[last]];
        along[1..last].iter().copied().chain(middle).all(is_wide) && ends.into_iter().all(|t| meet(t) || is_wide(t))
    }

    fn is_close(&self, triangle: &Triangle) -> bool {
        off_surface(self.surface, triangle) <= CLOSE * self.distance
    }
}

/// The triangles between two lines along an axis, `low` where the other parameter is smaller. The line whose next step
/// has its middle first takes that step, so the triangles depend on the places around them alone.
///
/// Where a side ends in a pole, all lines across meet, so the pole and two places of the next line can lie on one
/// straight line. The pole gets only the triangle with the end of that line.
fn strip(axis: usize, low: &[Corner], high: &[Corner]) -> Vec<Triangle> {
    // Seen from the normal, the strip lies to the left of `one`.
    let (one, two) = if axis == 0 { (low, high) } else { (high, low) };
    let middle = |line: &[Corner], i: usize| {
        let pole = |corner: &Corner| corner.free == Some(1 - axis);
        match (i == 0 && pole(&line[i]), i + 2 == line.len() && pole(&line[i + 1])) {
            (true, false) => f64::NEG_INFINITY,
            (false, true) => f64::INFINITY,
            _ => line[i].place[axis] + line[i + 1].place[axis],
        }
    };
    let (mut i, mut j) = (0, 0);
    let mut result = Vec::with_capacity(one.len() + two.len());
    while i + 1 < one.len() || j + 1 < two.len() {
        if j + 1 == two.len() || i + 1 < one.len() && middle(one, i) <= middle(two, j) {
            result.push([one[i], one[i + 1], two[j]]);
            i += 1;
        } else {
            result.push([one[i], two[j + 1], two[j]]);
            j += 1;
        }
    }
    result
}
