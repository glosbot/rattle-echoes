// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Patches in a border of any number of curves, that meet their neighbours smoothly and go through curves and points inside.

use super::base::{Base, range};
use super::coons::{four, walked};
use super::mixed::Mixed;
use super::plate::{Energy, Grid, Plate, Region, Want};
use super::refit::{check_within, parts_of};
use super::side::{Fit, Limits, Side, Smooth};
use super::{Blend, TOUCH};
use crate::spline::net::Weighted;
use crate::{Frame, Segment, SplineSurface, Surface};
use num::{Error, Result, Vec3};
use std::sync::Arc;

/// How many cells the finest patch has along its longer side.
const FINEST: usize = 64;
/// So far, as a part of its size, a patch reaches beyond its border.
const BEYOND: f64 = 0.05;

/// A patch, and how well it fits.
#[derive(Clone, Debug, PartialEq)]
pub struct Filled {
    /// The surface.
    pub surface: SplineSurface,
    /// The largest distance from the border, the curves and the points inside, in millimetres.
    pub gap: f64,
    /// The largest angle to the tangent plane of a neighbour, in radians.
    pub angle: f64,
    /// The largest difference from the curvature of a neighbour across the border, in 1/mm. 0 when none was asked for.
    pub bend: f64,
}

/// What a patch goes through inside of its border.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Inside {
    /// Points, in millimetres.
    pub points: Vec<Vec3>,
    /// Curves. They may touch the border and cross each other.
    pub curves: Vec<Segment>,
}

/// The patch in a border of any number of curves: the thin plate that bends least among all that keep the conditions, or,
/// where the curvature of a neighbour counts, the one whose bending changes least.
///
/// The curves are given in their order around the patch, each in any direction. One closed curve is a border as well. The
/// surface reaches a little beyond the border, which lies on it within `limits.gap`; whoever makes a face of it cuts it
/// there.
///
/// The patch is laid out on `base`: without one, on the plane that fits the border best. Seen along the normals of the
/// base, the border must not cross itself. For a border that goes around a corner or a tube give a surface that runs near
/// the patch, such as the cylinder.
///
/// Refused: an open border, one that crosses itself on the base, and whatever cannot be kept within `limits`, as two
/// neighbours whose tangent planes do not fit together in their common corner.
pub fn filled(sides: &[Side], inside: &Inside, base: Option<&Surface>, limits: &Limits) -> Result<Filled> {
    check_within(limits.gap)?;
    let border = Border::new(sides, inside, base)?;
    let energy = if border.sides.iter().any(is_curved) { Energy::Change } else { Energy::Bending };
    let range = range(&border.places.iter().flatten().map(|place| place.at).collect::<Vec<_>>(), BEYOND)?;
    let region = Region { border: border.places.iter().flat_map(|places| outline(places)).collect() };
    // A plate has a sharp place where a point or the end of a curve holds it
    let mut cells = if inside.points.is_empty() && inside.curves.is_empty() { 8 } else { FINEST };
    loop {
        let grid = Grid::new(range, cells);
        let wants = border.wants(&grid, inside, limits)?;
        let base = border.base.sheet(&grid)?;
        let sheet = Plate::new(grid, Some(&region), energy).exactly(&base, &wants)?;
        let surface = Surface::Spline(Arc::new(sheet.surface()));
        let fit = border.fit(&surface, inside)?;
        if fit.keeps(limits) {
            let Surface::Spline(surface) = surface else { return Err(Error::broken("a spline that is none")) };
            let surface = Arc::unwrap_or_clone(surface);
            return Ok(Filled { surface, gap: fit.gap, angle: fit.angle, bend: fit.bend });
        }
        if cells >= FINEST {
            return Err(fit.refusal());
        }
        cells *= 2;
    }
}

fn is_curved(side: &Side) -> bool {
    side.beside.as_ref().is_some_and(|neighbour| neighbour.smooth == Smooth::Curved)
}

/// A place of the border: the parameter of its curve, and where it is on the base.
#[derive(Clone, Copy, Debug)]
struct Place {
    t: f64,
    at: [f64; 2],
}

/// The border on its base.
struct Border {
    /// In walking order, the patch on the left when seen from the base.
    sides: Vec<Side>,
    base: Base,
    /// Many places of each side, from its start to its end.
    places: Vec<Vec<Place>>,
}

/// So many places are looked at on a side to know its shape on the base.
const FINE: usize = 512;

impl Border {
    fn new(sides: &[Side], inside: &Inside, base: Option<&Surface>) -> Result<Border> {
        let curves: Vec<Segment> = sides.iter().map(|side| side.curve.clone()).collect();
        let curves = match &curves[..] {
            [] => return Err(Error::refused("a patch without a border")),
            [one] if (one.start_point() - one.end_point()).length() <= TOUCH => curves,
            [_] => return Err(Error::refused("the border is one curve, and it is open")),
            _ => walked(&curves)?,
        };
        let mut sides: Vec<Side> =
            curves.into_iter().zip(sides).map(|(curve, side)| Side { curve, beside: side.beside.clone() }).collect();
        let parameters = |curve: &Segment| -> Vec<f64> {
            let parts = parts_of(curve);
            let steps = (FINE / (parts.len() - 1)).max(16);
            let mut all = vec![parts[0]];
            for pair in parts.windows(2) {
                all.extend((1..=steps).map(|k| {
                    if k == steps { pair[1] } else { pair[0] + (pair[1] - pair[0]) * k as f64 / steps as f64 }
                }));
            }
            if curve.start > curve.end {
                all.reverse();
            }
            all
        };
        let points: Vec<Vec3> = sides
            .iter()
            .flat_map(|side| parameters(&side.curve).into_iter().map(|t| side.curve.curve.point(t)))
            .collect();
        if !points.iter().all(|p| p.length().is_finite()) {
            return Err(Error::refused("a border curve is not finite"));
        }
        let base = match base {
            Some(surface) => {
                let all = [&points[..], &inside.points[..]].concat();
                Base::of(surface, &all)?
            }
            None => Base::plane(best_plane(&points)?),
        };
        let laid = |side: &Side| -> Vec<Place> {
            let place = |t: f64| Place { t, at: base.place(side.curve.curve.point(t)) };
            parameters(&side.curve).into_iter().map(place).collect()
        };
        let mut places: Vec<Vec<Place>> = sides.iter().map(laid).collect();
        let area: f64 = places
            .iter()
            .flat_map(|places| places.windows(2))
            .map(|pair| pair[0].at[0] * pair[1].at[1] - pair[1].at[0] * pair[0].at[1])
            .sum();
        if area < 0.0 {
            sides.reverse();
            places.reverse();
            for (side, places) in sides.iter_mut().zip(&mut places) {
                side.curve = side.curve.reversed();
                places.reverse();
            }
        }
        // On a base that goes around, the border can leave the map at one end and come back at the other
        for i in 0..places.len() {
            let (end, next) = (places[i][places[i].len() - 1], places[(i + 1) % places.len()][0]);
            let gap = (end.at[0] - next.at[0]).hypot(end.at[1] - next.at[1]);
            let jumps = |pair: &[Place]| {
                let apart = (pair[1].at[0] - pair[0].at[0]).hypot(pair[1].at[1] - pair[0].at[1]);
                let true_one = sides[i].curve.curve.point(pair[1].t) - sides[i].curve.curve.point(pair[0].t);
                apart > 20.0 * true_one.length() + 1e-3
            };
            if gap > 1e-3 || places[i].windows(2).any(jumps) {
                return Err(Error::refused("the border goes all around the base surface; give another base"));
            }
        }
        let border = Border { sides, base, places };
        border.check_crossing()?;
        Ok(border)
    }

    /// Refuses a border that crosses itself on the base.
    fn check_crossing(&self) -> Result<()> {
        // Every eighth place is enough to see it
        let mut line: Vec<[f64; 2]> = Vec::new();
        for places in &self.places {
            line.extend(places[..places.len() - 1].iter().step_by(8).map(|place| place.at));
        }
        let count = line.len();
        let side =
            |a: [f64; 2], b: [f64; 2], c: [f64; 2]| (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
        for i in 0..count {
            let (a, b) = (line[i], line[(i + 1) % count]);
            for j in i + 2..count {
                if i == 0 && j == count - 1 {
                    continue;
                }
                let (c, d) = (line[j], line[(j + 1) % count]);
                if side(a, b, c) * side(a, b, d) < 0.0 && side(c, d, a) * side(c, d, b) < 0.0 {
                    let p = self.base.derivatives(a).point;
                    return Err(Error::refused(format!(
                        "the border crosses itself near ({:.3}, {:.3}, {:.3}) when it is seen from its base; give a base \
                         surface that runs near the patch",
                        p.x, p.y, p.z
                    )));
                }
            }
        }
        Ok(())
    }

    /// The direction into the patch at a place of the border, on the base and with length 1.
    fn inwards(&self, side: &Segment, place: Place) -> Result<[f64; 2]> {
        let [_, speed, _] = side.curve.derivatives(place.t);
        let speed = if side.start > side.end { -speed } else { speed };
        let along = if self.base.is_plane() {
            let d = self.base.derivatives(place.at);
            [speed.dot(d.u), speed.dot(d.v)]
        } else {
            // On a bent base the map has no formula for it; five places give eleven digits
            let step = 1e-3 * (side.end - side.start);
            let (low, high) = (side.start.min(side.end), side.start.max(side.end));
            let whole = (side.start_point() - side.end_point()).length() <= TOUCH && side.curve.period().is_some();
            let centre = if whole { place.t } else { place.t.clamp(low + 2.0 * step.abs(), high - 2.0 * step.abs()) };
            // Near an end the slope of the one curve through all five places is taken at the place itself
            let x = (place.t - centre) / step;
            let at = |k: f64| self.base.place(side.curve.point(centre + k * step));
            let nodes = [-2.0, -1.0, 0.0, 1.0, 2.0];
            let mut sum = [0.0; 2];
            for &node in &nodes {
                let mut slope = 0.0;
                for &skipped in nodes.iter().filter(|&&other| other != node) {
                    let others = nodes.iter().filter(|&&other| other != node && other != skipped);
                    slope +=
                        others.fold(1.0 / (node - skipped), |product, other| product * (x - other) / (node - other));
                }
                let here = at(node);
                sum = [sum[0] + here[0] * slope, sum[1] + here[1] * slope];
            }
            sum
        };
        let size = along[0].hypot(along[1]);
        if size.is_nan() || size <= 1e-12 * speed.length() || size == 0.0 {
            return Err(Error::refused("a border runs straight up from the base; give another base surface"));
        }
        Ok([-along[1] / size, along[0] / size])
    }

    /// The conditions, close enough for the cells of a grid.
    fn wants(&self, grid: &Grid, inside: &Inside, limits: &Limits) -> Result<Vec<Want>> {
        let cell = grid.width(0).min(grid.width(1));
        let long = grid.range.iter().map(|(from, to)| to - from).fold(0.0, f64::max);
        let mut wants = Vec::new();
        for (side, places) in self.sides.iter().zip(&self.places) {
            for (place, weight) in spread(places, cell / 3.0) {
                let place = self.exact(&side.curve, place);
                let at = side.curve.curve.point(place.t);
                wants.push(Want { at: place.at, parts: vec![([0, 0], 1.0)], value: at, weight: weight / long });
                let Some(neighbour) = &side.beside else { continue };
                let into = self.inwards(&side.curve, place)?;
                let d = self.base.derivatives(place.at);
                let [_, along, _] = side.curve.curve.derivatives(place.t);
                let up = d.u.cross(d.v).unit().ok_or_else(|| Error::refused("the base has no normal"))?;
                let leaving = neighbour.leaving(at, along, d.u * into[0] + d.v * into[1], up, limits.gap)?;
                let one = vec![([1, 0], into[0] * long), ([0, 1], into[1] * long)];
                wants.push(Want { at: place.at, parts: one, value: leaving.way * long, weight: weight / long });
                if let Some(turn) = leaving.turn {
                    let value = leaving.above * turn;
                    let square = long * long;
                    let two = vec![
                        ([2, 0], into[0] * into[0] * square),
                        ([1, 1], 2.0 * into[0] * into[1] * square),
                        ([0, 2], into[1] * into[1] * square),
                    ];
                    wants.push(Want { at: place.at, parts: two, value: value * square, weight: weight / long });
                }
            }
        }
        for &p in &inside.points {
            wants.push(self.through(p, 1.0, grid)?);
        }
        for curve in &inside.curves {
            for (p, weight) in self.along(curve, cell / 3.0) {
                wants.push(self.through(p, weight / long, grid)?);
            }
        }
        Ok(wants)
    }

    fn through(&self, p: Vec3, weight: f64, grid: &Grid) -> Result<Want> {
        let at = self.base.place(p);
        if (0..2).any(|axis| !(grid.range[axis].0 <= at[axis] && at[axis] <= grid.range[axis].1)) {
            return Err(Error::refused(format!(
                "a point or curve inside lies outside of the border: ({:.3}, {:.3}, {:.3})",
                p.x, p.y, p.z
            )));
        }
        Ok(Want { at, parts: vec![([0, 0], 1.0)], value: p, weight })
    }

    /// Places of a curve inside, closer than `step`, each with its share of the length.
    fn along(&self, curve: &Segment, step: f64) -> Vec<(Vec3, f64)> {
        let point = |k: usize, count: usize| {
            curve.curve.point(curve.start + (curve.end - curve.start) * k as f64 / count as f64)
        };
        let long: f64 = (0..FINE).map(|k| (point(k + 1, FINE) - point(k, FINE)).length()).sum();
        let count = ((long / step).ceil() as usize).clamp(8, 4 * FINE);
        (0..=count).map(|k| (point(k, count), long / count as f64)).collect()
    }

    /// The place again from its parameter, without what lies between two fine places.
    fn exact(&self, curve: &Segment, place: Place) -> Place {
        Place { at: self.base.place(curve.curve.point(place.t)), ..place }
    }

    fn fit(&self, patch: &Surface, inside: &Inside) -> Result<Fit> {
        let mut fit = Fit::default();
        for (side, places) in self.sides.iter().zip(&self.places) {
            for pair in places.windows(2).step_by(3) {
                // Not the places at which the conditions stand
                let t = pair[0].t + (pair[1].t - pair[0].t) * 0.37;
                let place = self.exact(&side.curve, Place { t, at: [0.0; 2] });
                let into = self.inwards(&side.curve, place)?;
                let d = patch.derivatives(place.at[0], place.at[1]);
                let ahead = d.u * into[0] + d.v * into[1];
                fit.look(patch, (place.at[0], place.at[1]), side.curve.curve.point(t), ahead, side.beside.as_ref())?;
            }
            for place in [places[0], places[places.len() - 1]] {
                let into = self.inwards(&side.curve, place)?;
                let d = patch.derivatives(place.at[0], place.at[1]);
                let ahead = d.u * into[0] + d.v * into[1];
                fit.look(
                    patch,
                    (place.at[0], place.at[1]),
                    side.curve.curve.point(place.t),
                    ahead,
                    side.beside.as_ref(),
                )?;
            }
        }
        let curves = inside.curves.iter().flat_map(|curve| {
            (0..=300).map(move |k| curve.curve.point(curve.start + (curve.end - curve.start) * f64::from(k) / 300.0))
        });
        for p in curves.chain(inside.points.iter().copied()) {
            let at = self.base.place(p);
            fit.gap = fit.gap.max((patch.point(at[0], at[1]) - p).length());
        }
        Ok(fit)
    }
}

/// The corners of a line of short steps along a side, without its end. They lie a little outside of a bent side, so that the
/// line encloses the same area.
fn outline(places: &[Place]) -> Vec<[f64; 2]> {
    let moved = |i: usize| {
        let at = places[i].at;
        if i == 0 {
            return at;
        }
        let bent = |axis: usize| places[i - 1].at[axis] - 2.0 * at[axis] + places[i + 1].at[axis];
        let along = [places[i + 1].at[0] - places[i - 1].at[0], places[i + 1].at[1] - places[i - 1].at[1]];
        let square = along[0] * along[0] + along[1] * along[1];
        // Only what leads away from the side; steps of uneven length change the rest
        let off = if square > 0.0 { (bent(0) * along[1] - bent(1) * along[0]) / square / 12.0 } else { 0.0 };
        [at[0] - off * along[1], at[1] + off * along[0]]
    };
    (0..places.len() - 1).map(moved).collect()
}

/// Places of a side at about even steps on the base, each with its share of the length. Towards the ends the steps become
/// shorter, because a plate bends sharply in a corner.
fn spread(places: &[Place], step: f64) -> Vec<(Place, f64)> {
    let mut lengths = vec![0.0];
    for pair in places.windows(2) {
        let long = (pair[1].at[0] - pair[0].at[0]).hypot(pair[1].at[1] - pair[0].at[1]);
        lengths.push(lengths[lengths.len() - 1] + long);
    }
    let whole = lengths[lengths.len() - 1];
    let count = ((whole / step).ceil() as usize).max(8);
    let near: [f64; 12] = std::array::from_fn(|k| if k < 4 { k as f64 / 16.0 } else { (k - 3) as f64 / 4.0 });
    let mut stops: Vec<f64> = near.to_vec();
    stops.extend((3..=count - 3).map(|k| k as f64));
    stops.extend(near.iter().rev().map(|&t| count as f64 - t));
    let last = stops.len() - 1;
    (0..=last)
        .map(|k| {
            let wanted = whole * stops[k] / count as f64;
            let i = lengths.partition_point(|&length| length <= wanted).clamp(1, places.len() - 1);
            let share = ((wanted - lengths[i - 1]) / (lengths[i] - lengths[i - 1]).max(1e-300)).clamp(0.0, 1.0);
            let t = places[i - 1].t + (places[i].t - places[i - 1].t) * share;
            let around = stops[(k + 1).min(last)] - stops[k.saturating_sub(1)];
            (Place { t, at: [0.0; 2] }, whole / count as f64 * around / 2.0)
        })
        .collect()
}

/// The plane through the middle of a border, square to the direction from which its area looks largest.
fn best_plane(points: &[Vec3]) -> Result<Frame> {
    let middle = points.iter().fold(Vec3::ZERO, |sum, &p| sum + p) / points.len() as f64;
    let mut normal = Vec3::ZERO;
    let mut size = 0.0f64;
    for (i, &p) in points.iter().enumerate() {
        let next = points[(i + 1) % points.len()];
        normal = normal + (p - middle).cross(next - middle) * 0.5;
        size = size.max((p - middle).length());
    }
    if normal.length() <= 1e-9 * size * size {
        return Err(Error::refused("the border encloses no area; give a base surface"));
    }
    Frame::around(middle, normal).ok_or_else(|| Error::refused("the border encloses no area; give a base surface"))
}

/// The patch between four curves that is itself bounded by them: u runs along the first from 0 to 1, v away from it. The
/// borders are met exactly, also with weights. Where a side has a neighbour, the patch leaves it smoothly, and in between it
/// is as near to the surface of `coons` as a plate that bends little allows.
///
/// The four curves are given in their order around the patch, each in any direction. Refused: what `coons` refuses, a
/// neighbour that does not hold its border, and whatever cannot be kept within `limits`.
pub fn four_sided(sides: &[Side; 4], limits: &Limits) -> Result<Filled> {
    check_within(limits.gap)?;
    let curves: Vec<Segment> = sides.iter().map(|side| side.curve.clone()).collect();
    let walked = walked(&curves)?;
    if walked.iter().any(|curve| curve.length() <= TOUCH) {
        return Err(Error::refused("a border curve has no length"));
    }
    let along = |i: usize| walked[i].to_spline();
    let back = |i: usize| walked[i].to_spline().reversed();
    let plain = four(&[along(0), back(2)], &[back(3), along(1)], Blend::Even)?;
    if sides.iter().all(|side| side.beside.is_none()) {
        return Ok(Filled { surface: plain, gap: 0.0, angle: 0.0, bend: 0.0 });
    }
    let long = |i: usize, j: usize| (walked[i].length() + walked[j].length()) / 2.0;
    let size = [long(0, 2), long(1, 3)];
    // From here on u and v count in millimetres, nearly
    let mut plain = plain;
    for (knots, size) in [(&mut plain.knots_u, size[0]), (&mut plain.knots_v, size[1])] {
        knots.iter_mut().for_each(|knot| *knot *= size);
    }
    let energy = if sides.iter().any(is_curved) { Energy::Change } else { Energy::Bending };
    let mut cells = 8;
    loop {
        let grid = Grid::new([(0.0, size[0]), (0.0, size[1])], cells);
        let wants = around(&plain, sides, &grid, limits)?;
        let count = (grid.cells[0] + super::plate::DEGREE) * (grid.cells[1] + super::plate::DEGREE);
        let still = super::plate::Sheet { grid: grid.clone(), net: vec![Vec3::ZERO; count] };
        let added = Plate::new(grid, None, energy).exactly(&still, &wants)?.surface();
        let surface = Surface::Spline(Arc::new(plus(&plain, added)?));
        let mut fit = Fit::default();
        for (number, side) in sides.iter().enumerate() {
            for k in 0..=400 {
                let share = (f64::from(k) + 0.37 * f64::from(u8::from(k > 0 && k < 400))) / 400.0;
                let (at, into) = on_side(number, share, size);
                let d = surface.derivatives(at[0], at[1]);
                let there = plain.point(at[0], at[1]);
                fit.look(&surface, (at[0], at[1]), there, d.u * into[0] + d.v * into[1], side.beside.as_ref())?;
            }
        }
        if fit.keeps(limits) {
            let Surface::Spline(surface) = surface else { return Err(Error::broken("a spline that is none")) };
            let mut surface = Arc::unwrap_or_clone(surface);
            for (knots, size) in [(&mut surface.knots_u, size[0]), (&mut surface.knots_v, size[1])] {
                knots.iter_mut().for_each(|knot| *knot = if *knot == size { 1.0 } else { *knot / size });
            }
            return Ok(Filled { surface, gap: fit.gap, angle: fit.angle, bend: fit.bend });
        }
        if cells >= FINEST {
            return Err(fit.refusal());
        }
        cells *= 2;
    }
}

/// A place on a side of the rectangle, and the direction into it.
fn on_side(number: usize, share: f64, [a, b]: [f64; 2]) -> ([f64; 2], [f64; 2]) {
    match number {
        0 => ([a * share, 0.0], [0.0, 1.0]),
        1 => ([a, b * share], [-1.0, 0.0]),
        2 => ([a * share, b], [0.0, -1.0]),
        _ => ([0.0, b * share], [1.0, 0.0]),
    }
}

/// What has to be added to the points, each times its weight, so that the plain patch leaves its neighbours smoothly.
fn around(plain: &SplineSurface, sides: &[Side; 4], grid: &Grid, limits: &Limits) -> Result<Vec<Want>> {
    let size = grid.range.map(|(_, to)| to);
    let long = size[0].max(size[1]);
    let cell = grid.width(0).min(grid.width(1));
    // The weights as a surface of their own
    let weights = SplineSurface {
        points: plain.weights.iter().map(|&w| Vec3::X * w).collect(),
        weights: Vec::new(),
        ..plain.clone()
    };
    // The patch moves square to its two diagonals, where its neighbours are not too steep for it
    let corner = |a: f64, b: f64| plain.point(size[0] * a, size[1] * b);
    let up = (corner(1.0, 1.0) - corner(0.0, 0.0)).cross(corner(0.0, 1.0) - corner(1.0, 0.0));
    let up = up.unit().ok_or_else(|| Error::refused("the corners of the patch lie on a line"))?;
    let mut wants = Vec::new();
    for (number, side) in sides.iter().enumerate() {
        let own = size[number % 2];
        let count = (3.0 * own / cell).ceil() as usize;
        for k in 0..=count {
            let weight = own / count as f64 / long * if k == 0 || k == count { 0.5 } else { 1.0 };
            let (at, into) = on_side(number, k as f64 / count as f64, size);
            wants.push(Want { at, parts: vec![([0, 0], 1.0)], value: Vec3::ZERO, weight });
            let Some(neighbour) = &side.beside else { continue };
            let d = plain.derivatives(at[0], at[1]);
            // Across the side only one of the two parameters changes
            let sign = into[0] + into[1];
            let (one, two, along, order) =
                if number % 2 == 0 { (d.v * sign, d.vv, d.u, [0, 1]) } else { (d.u * sign, d.uu, d.v, [1, 0]) };
            let leaving = neighbour.leaving(d.point, along, one, up, limits.gap)?;
            let (w, slope) = if plain.weights.is_empty() {
                (1.0, 0.0)
            } else {
                let d = weights.derivatives(at[0], at[1]);
                (d.point.x, if number % 2 == 0 { d.v.x } else { d.u.x } * sign)
            };
            let first = (leaving.way - one) * w;
            wants.push(Want { at, parts: vec![(order, sign * long)], value: first * long, weight });
            if let Some(turn) = leaving.turn {
                let off = leaving.above * (turn - leaving.normal.dot(two));
                let second = off * w + first * (2.0 * slope / w);
                let parts = vec![(order.map(|n| 2 * n), long * long)];
                wants.push(Want { at, parts, value: second * (long * long), weight });
            }
        }
    }
    Ok(wants)
}

/// The plain patch and what was added to its points, with the borders of the plain one.
fn plus(plain: &SplineSurface, added: SplineSurface) -> Result<SplineSurface> {
    let (nu, nv) = (added.count_u(), added.count_v());
    let mut added = Mixed::of(&added);
    for i in 0..nu {
        for j in 0..nv {
            let point = &mut added.net[i * nv + j];
            let border = i == 0 || j == 0 || i + 1 == nu || j + 1 == nv;
            *point = if border { Weighted::ZERO } else { Weighted { w: 0.0, ..*point } };
        }
    }
    Mixed::sum(vec![(Mixed::of(plain), 1.0), (added, 1.0)]).surface(!plain.weights.is_empty())
}
