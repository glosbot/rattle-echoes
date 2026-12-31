// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Facets: points on curves and triangles on surfaces that stay close to the true shape.
//!
//! - The points of an edge depend on its curve alone (`Segment::facets`), not on its frame or its direction, so all
//!   surfaces that share the edge get the same points on it.
//! - The points inside a piece lie on lines that depend on the surface alone, not on the piece. So a pin and a hole of
//!   the same radius have the same facets.
//! - They do not depend on the end of its axis from which a surface is described.
//! - A spline is divided in 1, 2, 4, 8 ... steps between two knots.
//! - A circle is divided in 24, 48, 96, 192 ... steps, whatever is needed. Finer lines contain the coarser ones, and
//!   the ends of arcs of 15°, 30°, 45° ... fall on lines.
//! - Ends of arcs elsewhere are extra lines. Whoever gives one body an extra line on a surface gives it to all bodies
//!   and all faces that share the surface.

use crate::angle::angle;
use crate::cloth::{doubled, sameness};
use crate::mend::{self, Shape, mend};
use crate::{Curve, Frame, Segment, Surface};
use num::{Error, Result, Vec2, Vec3};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

/// How far facets may lie from the true shape when nothing nearby is thinner than 0.02 mm.
pub const DISTANCE: f64 = 0.002;

/// Places closer together than this, in millimetres, are one.
pub(crate) const SAME: f64 = 1e-6;
/// The fewest steps in a full turn.
const FEWEST: u32 = 24;
/// Circles from this radius on, in millimetres, are not divided.
const LARGEST: f64 = 1e9;
/// The most triangles on one piece, as many as `body` gives a face. They take some 200 MB.
const MOST: f64 = 4e6;

/// Triangles on a piece of a surface, counter-clockwise when seen from the side to which the normal points.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Patch {
    /// Every point once, in millimetres.
    pub points: Vec<Vec3>,
    /// Three numbers of `points` for each triangle.
    pub triangles: Vec<[u32; 3]>,
}

/// How far the middle of a step lies from its circle.
fn sagitta(radius: f64, steps: u32) -> f64 {
    let sin = (PI / (2.0 * steps as f64)).sin();
    2.0 * radius * sin * sin
}

/// The steps in a full turn. An edge takes half of the distance, because a surface that is round in both directions
/// needs the other half across the edge.
fn steps(radius: f64, distance: f64) -> Result<u32> {
    if radius.is_nan() {
        return Err(Error::refused("facets of a radius that is not a number"));
    }
    if radius >= LARGEST {
        return Err(Error::limit(format!("facets of a radius of {radius} mm; it must be below {LARGEST} mm")));
    }
    let mut steps = FEWEST;
    while sagitta(radius, steps) > distance / 2.0 {
        steps *= 2;
    }
    Ok(steps)
}

/// Refuses distances at which rounding decides where the facets lie.
fn check_distance(distance: f64) -> Result<()> {
    if distance >= SAME {
        return Ok(());
    }
    Err(Error::refused(format!("facets within {distance} mm; it must be {SAME} mm or more")))
}

/// The angle in this frame at which the lines of a circle or a surface around z begin. In space it is a direction that
/// depends on the axis alone.
fn phase(frame: &Frame) -> f64 {
    let begin = Frame::around(Vec3::ZERO, frame.z).expect("the axis has length 1").x;
    angle(begin.dot(frame.x), begin.dot(frame.y))
}

fn is_turn(width: f64) -> bool {
    width >= TAU - 1e-10
}

/// Both ends and what lies between them, in rising order. Of places closer than `same` the ends stay first, then the
/// extra ones.
pub(crate) fn stops(
    (low, high): (f64, f64),
    extra: impl Iterator<Item = f64>,
    regular: impl Iterator<Item = f64>,
    same: f64,
) -> Vec<f64> {
    let mut extra: Vec<f64> = extra.filter(|t| t - low > same && high - t > same).collect();
    extra.sort_unstable_by(f64::total_cmp);
    let mut fixed = vec![low];
    for t in extra {
        if t - fixed[fixed.len() - 1] > same {
            fixed.push(t);
        }
    }
    fixed.push(high);
    let mut next = 1;
    let mut result = vec![low];
    for t in regular.filter(|t| low < *t && *t < high) {
        while fixed[next] < t {
            result.push(fixed[next]);
            next += 1;
        }
        if t - fixed[next - 1] > same && fixed[next] - t > same {
            result.push(t);
        }
    }
    result.extend_from_slice(&fixed[next..]);
    result
}

/// The stops on a circle, from the lower angle to the higher one. A full turn has no ends: it begins and closes at the
/// phase.
fn stops_on_circle(ends: (f64, f64), phase: f64, radius: f64, distance: f64, extra: &[f64]) -> Result<Vec<f64>> {
    let count = steps(radius, distance)?;
    let (low, high) = if is_turn(ends.1 - ends.0) { (phase, phase + TAU) } else { ends };
    let line = |k: f64| phase + k * TAU / count as f64;
    let first = ((low - phase) / TAU * count as f64).floor();
    let regular = (0..=count + 1).map(|i| line(first + i as f64));
    let extra = extra.iter().map(|t| low + (t - low).rem_euclid(TAU));
    Ok(stops((low, high), extra, regular, (SAME / radius).min(0.05)))
}

impl Segment {
    /// The parameters of the points that stand for this piece, from `start` to `end`. The straight lines between them
    /// stay within half of `distance`. `extra` holds the parameters of extra lines that cross it; those outside the
    /// piece do not count.
    ///
    /// A full turn has no ends: the list begins at a regular place, and the last point is the first one again.
    ///
    /// Refused when `distance` is below 1e-6 mm. A `Limit` for a circle or an ellipse with a radius from 1e9 mm on.
    pub fn facets(&self, distance: f64, extra: &[f64]) -> Result<Vec<f64>> {
        check_distance(distance)?;
        let backwards = self.end < self.start;
        let ends = if backwards { (self.end, self.start) } else { (self.start, self.end) };
        let mut result = match &self.curve {
            Curve::Line { .. } => stops(ends, extra.iter().copied(), std::iter::empty(), SAME),
            Curve::Circle { frame, radius } => stops_on_circle(ends, phase(frame), *radius, distance, extra)?,
            Curve::Ellipse { major, minor, .. } => stops_on_circle(ends, 0.0, major.max(*minor), distance, extra)?,
            Curve::Spline(spline) => match sameness(spline.points.iter().copied(), spline.domain()) {
                Some(same) => {
                    let regular = doubled(&spline.facets(distance / 2.0), &spline.knots);
                    stops(ends, extra.iter().copied(), regular.into_iter(), same)
                }
                None => vec![ends.0, ends.1],
            },
        };
        if backwards {
            result.reverse();
        }
        Ok(result)
    }
}

impl Surface {
    /// The piece between two u and two v as triangles that stay within `distance` of the surface. The points on its
    /// four edges are those of `Segment::facets` for `line_at_u` and `line_at_v`. `extra` holds the u and the v of
    /// extra lines.
    ///
    /// `distance` should be at most a tenth of the thinnest place of the piece; the caller sees to that. Otherwise a
    /// few triangles next to the sides can stand upright, still without gaps and within the distance. On a side where a
    /// spline surface turns by more than a right angle between two points of the side, the triangle there stands at about
    /// half of that turn to both.
    ///
    /// Next to the sides some points can lie off the lines, and an extra line can be missing where it is nearer to a
    /// side than the distance. The sides themselves always have their points on all extra lines.
    ///
    /// A piece that goes all around is closed there, without an edge; a spline surface is when its first and last line
    /// are the same.
    ///
    /// Refused when the piece has no width, covers a place twice, or reaches beyond the tip of a cone, a pole, the
    /// axis of a torus or the end of a spline surface; when `distance` is below 1e-6 mm; and when a radius is 1e9 mm
    /// or more. A piece of a round surface that needs more than four million triangles is a `Fault::Limit`.
    pub fn facets(&self, u: (f64, f64), v: (f64, f64), distance: f64, extra: (&[f64], &[f64])) -> Result<Patch> {
        check_distance(distance)?;
        let rising = |(a, b): (f64, f64)| if a <= b { (a, b) } else { (b, a) };
        let (u, v) = (rising(u), rising(v));
        if let Surface::Spline(surface) = self {
            return surface.patch(u, v, distance, extra);
        }
        if let Some(other) = self.turned_over() {
            let turned = |(a, b): (f64, f64)| (-b, -a);
            let [extra_u, extra_v] = [extra.0, extra.1].map(|all| all.iter().map(|t| -t).collect::<Vec<f64>>());
            return other.facets(turned(u), turned(v), distance, (&extra_u, &extra_v));
        }
        let round_u = !matches!(self, Surface::Plane { .. });
        let round_v = matches!(self, Surface::Torus { .. });
        let fits = |(from, to): (f64, f64), round: bool| to - from > 1e-9 && !(round && to - from > TAU + 1e-10);
        if !fits(u, round_u) || !fits(v, round_v) {
            return Err(Error::refused(format!(
                "facets of a piece without width, or one that covers a place twice: {u:?}, {v:?} of {self:?}"
            )));
        }
        let beyond = || Error::refused(format!("facets beyond a pole, a tip or the axis: heights {v:?} of {self:?}"));
        if matches!(self, Surface::Sphere { .. }) && (v.0 < -FRAC_PI_2 - 1e-9 || v.1 > FRAC_PI_2 + 1e-9) {
            return Err(beyond());
        }
        let closed = (round_u && is_turn(u.1 - u.0), round_v && is_turn(v.1 - v.0));
        let piece = Piece { surface: self, u, v, closed, distance, extra };
        let rows = piece.rows()?;
        if round_u {
            // Only a border may touch the axis.
            let radius = |v: &f64| self.outline(*v).0;
            let inner = &rows[1..rows.len() - 1];
            let least = if closed.1 { SAME } else { -SAME };
            if radius(&v.0) < least || radius(&v.1) < least || inner.iter().any(|v| radius(v) < SAME) {
                return Err(beyond());
            }
        }
        if round_u {
            piece.not_too_many(&rows)?;
        }
        let mut net = Net { surface: self, distance, patch: Patch::default() };
        let sides = [piece.side(u.0)?, piece.side(u.1)?];
        let on_rows =
            |side: &Vec<f64>| side.len() == rows.len() && side.iter().zip(&rows).all(|(a, b)| (a - b).abs() < 1e-10);
        if closed.0 || sides.iter().all(on_rows) {
            piece.with_whole_rows(&mut net, &rows)?;
        } else {
            piece.with_columns(&mut net, &rows, sides)?;
        }
        Ok(net.patch)
    }

    /// The same surface with its axis the other way, if that is the way from which facets are made. Then u and v run
    /// backwards, and the normal stays. So the triangles do not depend on the end from which somebody describes a cone.
    fn turned_over(&self) -> Option<Surface> {
        // Across this direction there is no axis that anybody designs with, so a last digit does not change the way.
        let way = Vec3::new(0.5377, 0.6821, 0.4957);
        let turned = |frame: &Frame| (frame.z.dot(way) < 0.0).then(|| Frame { y: -frame.y, z: -frame.z, ..*frame });
        Some(match self {
            Surface::Plane { .. } | Surface::Spline(_) => return None,
            Surface::Cylinder { frame, radius } => Surface::Cylinder { frame: turned(frame)?, radius: *radius },
            Surface::Cone { frame, radius, half_angle } => {
                Surface::Cone { frame: turned(frame)?, radius: *radius, half_angle: -half_angle }
            }
            Surface::Sphere { frame, radius } => Surface::Sphere { frame: turned(frame)?, radius: *radius },
            Surface::Torus { frame, major, minor } => {
                Surface::Torus { frame: turned(frame)?, major: *major, minor: *minor }
            }
        })
    }
}

impl Shape for Surface {
    fn point(&self, u: f64, v: f64) -> Vec3 {
        self.point(u, v)
    }

    fn normal(&self, u: f64, v: f64) -> Option<Vec3> {
        self.normal(u, v)
    }

    fn gap(&self, _: f64, _: f64, at: Vec3) -> f64 {
        self.nearest(at).distance.abs()
    }
}

struct Piece<'a> {
    surface: &'a Surface,
    u: (f64, f64),
    v: (f64, f64),
    /// It goes all around along u, along v.
    closed: (bool, bool),
    distance: f64,
    extra: (&'a [f64], &'a [f64]),
}

impl Piece<'_> {
    /// The v of all rows, both ends included.
    fn rows(&self) -> Result<Vec<f64>> {
        match self.surface {
            Surface::Sphere { radius, .. } => self.arc(0.0, *radius),
            Surface::Torus { minor, .. } => self.arc(0.0, *minor),
            Surface::Cone { radius, half_angle, .. } => {
                // One row near the end of each range of radii with the same number of steps. Between two of them the
                // number doubles, so the triangles stay flat enough.
                let slope = half_angle.tan();
                let radii = (0..).map(|k| 0.45 * self.distance / sagitta(1.0, FEWEST << k));
                let largest = (radius + self.v.0 * slope).max(radius + self.v.1 * slope);
                let mut heights: Vec<f64> = radii.take_while(|r| *r < largest).map(|r| (r - radius) / slope).collect();
                heights.sort_unstable_by(f64::total_cmp);
                Ok(stops(self.v, self.extra.1.iter().copied(), heights.into_iter(), SAME))
            }
            _ => Ok(self.straight()),
        }
    }

    /// Counts the triangles between these rows, before any is made: two for each step of a row.
    fn not_too_many(&self, rows: &[f64]) -> Result<()> {
        let mut count = 0.0;
        for v in &rows[1..] {
            count += 2.0 * f64::from(steps(self.surface.outline(*v).0, self.distance)?);
        }
        count *= (self.u.1 - self.u.0) / TAU;
        if count > MOST {
            let text =
                format!("{count:.0} triangles within {} mm on {:?}; {MOST} are the most", self.distance, self.surface);
            return Err(Error::limit(text));
        }
        Ok(())
    }

    /// The v of the points on an edge with fixed u.
    fn side(&self, u: f64) -> Result<Vec<f64>> {
        match &self.surface.line_at_u(u, self.v).curve {
            Curve::Circle { frame, radius } => self.arc(phase(frame), *radius),
            _ => Ok(self.straight()),
        }
    }

    fn arc(&self, phase: f64, radius: f64) -> Result<Vec<f64>> {
        stops_on_circle(self.v, phase, radius, self.distance, self.extra.1)
    }

    fn straight(&self) -> Vec<f64> {
        stops(self.v, self.extra.1.iter().copied(), std::iter::empty(), SAME)
    }

    /// The u of the points with this v, both ends included; one alone at a tip or a pole.
    fn row(&self, v: f64) -> Result<Vec<f64>> {
        match self.surface.line_at_v(v, self.u) {
            Some(line) => line.facets(self.distance, self.extra.0),
            None => Ok(vec![self.u.0]),
        }
    }

    /// Every row goes from side to side.
    fn with_whole_rows(&self, net: &mut Net, rows: &[f64]) -> Result<()> {
        let own = rows.len() - usize::from(self.closed.1);
        let mut chains: Vec<Chain> = Vec::new();
        for v in &rows[..own] {
            chains.push(net.row(&self.row(*v)?, *v, self.closed.0));
        }
        if self.closed.1 {
            chains.push(chains[0].clone());
        }
        net.strips(&chains);
        Ok(())
    }

    /// The rows between the first and the last one, at least one. One that is nearer to an end than the distance is
    /// left out: the straight lines of the edge there can lie on its other side.
    fn inner_rows(&self, rows: &[f64]) -> Result<Vec<f64>> {
        let (radius, widest) = match self.surface {
            Surface::Sphere { radius, .. } | Surface::Torus { minor: radius, .. } => {
                (*radius, TAU / steps(*radius, self.distance)? as f64)
            }
            _ => (1.0, f64::INFINITY),
        };
        let (low, high) = self.v;
        let is_near = |v: f64| (v - low).min(high - v) * radius < self.distance;
        let mut inner: Vec<f64> = rows[1..rows.len() - 1].iter().copied().filter(|v| !is_near(*v)).collect();
        let (first, last) = (inner.first().copied().unwrap_or(high), inner.last().copied().unwrap_or(low));
        // Without that one the step can be too wide.
        if first - low > widest * (1.0 + 1e-9) || inner.is_empty() {
            inner.insert(0, (low + first) / 2.0);
        }
        if high - last > widest * (1.0 + 1e-9) && last > low {
            inner.push((last + high) / 2.0);
        }
        Ok(inner)
    }

    /// The points on the sides, which depend on the edges there, are not where the rows are. So the rows end before the
    /// sides, and a column of triangles joins their ends to each side.
    fn with_columns(&self, net: &mut Net, rows: &[f64], sides: [Vec<f64>; 2]) -> Result<()> {
        let ends = [self.u.0, self.u.1];
        let own = usize::from(!self.closed.1);
        let inner = if self.closed.1 { rows[..rows.len() - 1].to_vec() } else { self.inner_rows(rows)? };
        let mut chains: Vec<Chain> = Vec::new();
        for v in &inner {
            let row = self.row(*v)?;
            let middle = [(ends[0] + ends[1]) / 2.0];
            chains.push(net.row(if row.len() > 2 { &row[1..row.len() - 1] } else { &middle }, *v, false));
        }
        // Without the ends, which belong to the first and the last row, or are one point when the sides are closed.
        let [mut left, mut right] = [0, 1].map(|i| -> Chain {
            let side = &sides[i][own..sides[i].len() - 1];
            side.iter().map(|v| net.corner(ends[i], *v)).collect()
        });
        let first: Chain = chains.iter().map(|chain| chain[0]).collect();
        let last: Chain = chains.iter().map(|chain| chain[chain.len() - 1]).collect();
        if self.closed.1 {
            chains.push(chains[0].clone());
            net.strips(&chains);
            let (first, left) = opened(first, left, |a, b| a.u < b.u);
            let (last, right) = opened(last, right, |a, b| a.u > b.u);
            net.column(&left, &first, ends[0]);
            net.column(&last, &right, ends[1]);
            return Ok(());
        }
        let bottom = net.row(&self.row(self.v.0)?, self.v.0, false);
        let top = net.row(&self.row(self.v.1)?, self.v.1, false);
        // A tip or a pole belongs to both sides.
        left.insert(0, bottom[0]);
        left.push(top[0]);
        right.insert(0, Corner { u: ends[1], ..bottom[bottom.len() - 1] });
        right.push(Corner { u: ends[1], ..top[top.len() - 1] });
        chains.insert(0, bottom);
        chains.push(top);
        net.strips(&chains);
        net.column(&left, &first, ends[0]);
        net.column(&last, &right, ends[1]);
        Ok(())
    }
}

#[derive(Clone, Copy, Debug)]
struct Corner {
    u: f64,
    v: f64,
    point: u32,
}

/// Points along a line, u or v rising.
type Chain = Vec<Corner>;

struct Net<'a> {
    surface: &'a Surface,
    distance: f64,
    patch: Patch,
}

impl Net<'_> {
    fn corner(&mut self, u: f64, v: f64) -> Corner {
        self.patch.points.push(self.surface.point(u, v));
        Corner { u, v, point: self.patch.points.len() as u32 - 1 }
    }

    /// Points with the same v. In a closed row the last one is the first one again.
    fn row(&mut self, places: &[f64], v: f64, closed: bool) -> Chain {
        let closed = closed && places.len() > 1;
        let own = places.len() - usize::from(closed);
        let mut chain: Chain = places[..own].iter().map(|u| self.corner(*u, v)).collect();
        if closed {
            chain.push(Corner { u: places[own], ..chain[0] });
        }
        chain
    }

    fn strips(&mut self, chains: &[Chain]) {
        chains.windows(2).for_each(|pair| self.strip(&pair[0], &pair[1]));
    }

    /// The triangles between two rows. The row whose next step has its middle first takes that step, so the triangles
    /// depend on the places around them alone: not on where the rows begin, nor from which end one looks at them.
    fn strip(&mut self, lower: &[Corner], upper: &[Corner]) {
        let middle = |row: &[Corner], i: usize| row[i].u + row[i + 1].u;
        let (mut i, mut j) = (0, 0);
        while i + 1 < lower.len() || j + 1 < upper.len() {
            if j + 1 == upper.len() || i + 1 < lower.len() && middle(lower, i) <= middle(upper, j) {
                self.patch.triangles.push([lower[i].point, lower[i + 1].point, upper[j].point]);
                i += 1;
            } else {
                self.patch.triangles.push([lower[i].point, upper[j + 1].point, upper[j].point]);
                j += 1;
            }
        }
    }

    /// The triangles between two chains with rising v whose ends are joined by straight lines; one of them is the edge
    /// with this u. The usual way to divide a polygon that no level line crosses more than twice, from the bottom up.
    fn column(&mut self, left: &[Corner], right: &[Corner], edge: f64) {
        let mut all: Vec<(Corner, bool)> = left.iter().map(|c| (*c, false)).collect();
        all.extend(right.iter().map(|c| (*c, true)));
        all.sort_by(|(a, _), (b, _)| a.v.total_cmp(&b.v).then(a.u.total_cmp(&b.u)));
        // Drawn with true widths, so that lines through the tip of a cone stay straight.
        let place = |c: Corner| Vec2::new((c.u - edge) * self.surface.outline(c.v).0, c.v);
        let mut triangles: Vec<[Corner; 3]> = Vec::new();
        // What still waits for a triangle: a chain on one side that bends inwards.
        let mut open = vec![all[0].0, all[1].0];
        let mut side = all[1].1;
        for (number, &(corner, own)) in all.iter().enumerate().skip(2) {
            let mut triangle = |a: Corner, b: Corner, on_right: bool| {
                triangles.push(if on_right { [a, b, corner] } else { [a, corner, b] });
            };
            // The top belongs to both sides.
            if own != side || number + 1 == all.len() {
                open.windows(2).for_each(|pair| triangle(pair[0], pair[1], side));
                open = vec![open[open.len() - 1], corner];
                side = own;
                continue;
            }
            // A corner on a straight line waits too, also when rounding bends the line.
            let bends = |a: Corner, b: Corner| {
                let (to, on) = (place(b) - place(a), place(corner) - place(b));
                let bend = if side { to.cross(on) } else { on.cross(to) };
                bend > 1e-9 * (to.length() + on.length())
            };
            while let [.., a, b] = open[..]
                && bends(a, b)
            {
                triangle(a, b, side);
                open.pop();
            }
            open.push(corner);
        }
        let mut triangles: Vec<_> = triangles.iter().map(|t| t.map(|corner| self.on_surface(corner))).collect();
        mend(self.surface, &mut self.patch.points, &mut triangles, 0..0, 0.9 * self.distance);
        self.patch.triangles.extend(triangles.iter().map(|t| t.map(|corner| corner.point)));
    }

    fn on_surface(&self, Corner { u, v, point }: Corner) -> mend::Corner {
        // A tip or a pole has no direction u.
        let free = (self.surface.outline(v).0.abs() < SAME).then_some(0);
        mend::Corner { place: [u, v], at: self.patch.points[point as usize], point, free }
    }
}

/// Cuts a closed column open: both chains begin at a line that crosses nothing, from the end of a row that lies next to
/// the edge to the nearest point on the edge. Both close with their first point, one turn higher.
fn opened(rows: Chain, edge: Chain, nearer: fn(&Corner, &Corner) -> bool) -> (Chain, Chain) {
    let begin = (1..rows.len()).fold(0, |best, i| if nearer(&rows[i], &rows[best]) { i } else { best });
    let v = rows[begin].v;
    let away = |c: &Corner| (c.v - v + PI).rem_euclid(TAU) - PI;
    let from = (1..edge.len()).fold(0, |best, i| if away(&edge[i]).abs() < away(&edge[best]).abs() { i } else { best });
    let turned = |chain: Chain, begin: usize, start: f64| -> Chain {
        let first = chain[begin].v;
        let mut result: Chain = (0..chain.len())
            .map(|i| {
                let corner = chain[(begin + i) % chain.len()];
                Corner { v: start + (corner.v - first).rem_euclid(TAU), ..corner }
            })
            .collect();
        result.push(Corner { v: start + TAU, ..result[0] });
        result
    };
    let start = v + away(&edge[from]);
    (turned(rows, begin, v), turned(edge, from, start))
}
