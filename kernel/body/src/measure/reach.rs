// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! How far a face reaches in the parameters of its surface.

use super::SAME;
use super::patch::{Patch, Side, Step};
use geom::{Curve, Surface};
use num::{Error, Matrix, Result, Vec3};
use std::collections::BTreeMap;
use std::f64::consts::{FRAC_PI_2, PI};

/// So many stretches of an edge are looked at before its outermost places are searched for.
const STRETCHES: u32 = 32;

/// This part of an edge that ends in a pole is left out, because the pole itself lies at every angle.
const BESIDE: f64 = 1e-6;

/// A gap between facets smaller than this part of a turn is none.
const GAP: f64 = 1e-9;

/// The smallest and the largest of some numbers.
#[derive(Clone, Copy)]
struct Range(f64, f64);

impl Range {
    const EMPTY: Range = Range(f64::INFINITY, f64::NEG_INFINITY);

    fn put(&mut self, value: f64) {
        *self = Range(self.0.min(value), self.1.max(value));
    }
}

/// A place where a whole line of the surface shrinks to a point: there one of the parameters can have any value.
pub(super) struct Pole {
    pub place: Vec3,
    pub at: [f64; 2],
    /// Which one: 0 for u, 1 for v.
    free: usize,
}

/// The part of a turn in which a face lies.
#[derive(Clone, Copy)]
struct Arc {
    middle: f64,
    period: f64,
}

impl Patch<'_> {
    /// The smallest and the largest u of the face, then those of v. The corners of this box may lie beside the face.
    ///
    /// Where the face goes all the way around, that is everything from the beginning of the surface to its end, for
    /// angles from 0 to 2π. Otherwise an angle begins between -π and π, and the range may go on beyond π, and on a
    /// closed spline beyond its last knot. The ends are right to about 1e-7 mm on the surface.
    pub fn range(&self) -> Result<[(f64, f64); 2]> {
        let poles = self.poles();
        let inside: Vec<&Pole> =
            poles.iter().filter(|pole| self.side(pole.at[0], pole.at[1]) == Side::Inside).collect();
        let mut result = [(0.0, 0.0); 2];
        for (way, result) in result.iter_mut().enumerate() {
            let whole = self.whole()[way];
            let endless = || Error::broken("a face has no border, but its surface has no end");
            // Without a border, a face ends in poles or nowhere.
            if self.loops.is_empty() && inside.is_empty() || inside.iter().any(|pole| pole.free == way) {
                *result = whole.ok_or_else(endless)?;
                continue;
            }
            let arc = match whole.filter(|_| self.is_closed()[way]) {
                Some((first, last)) => match self.arc(way, first, last - first, &poles) {
                    Some(arc) => Some(arc),
                    None => {
                        *result = (first, last);
                        continue;
                    }
                },
                None => None,
            };
            let mut range = match (self.surface, way) {
                (Surface::Plane { .. }, _) => self.along_axes()?[way],
                (Surface::Cylinder { .. } | Surface::Cone { .. }, 1) => self.along_axes()?[2],
                _ => self.along_edges(way, arc, &poles),
            };
            for pole in &inside {
                range.put(near(pole.at[way], arc));
            }
            *result = (range.0, range.1);
        }
        Ok(result)
    }

    pub(super) fn poles(&self) -> Vec<Pole> {
        let pole = |u: f64, v: f64, free: usize| Pole { place: self.surface.point(u, v), at: [u, v], free };
        match self.surface {
            Surface::Plane { .. } | Surface::Cylinder { .. } => Vec::new(),
            Surface::Cone { radius, half_angle, .. } => vec![pole(0.0, -radius / half_angle.tan(), 0)],
            Surface::Sphere { .. } => vec![pole(0.0, -FRAC_PI_2, 0), pole(0.0, FRAC_PI_2, 0)],
            // The tube reaches the axis.
            Surface::Torus { major, minor, .. } if minor > major => {
                let v = (-major / minor).acos();
                vec![pole(0.0, -v, 0), pole(0.0, v, 0)]
            }
            Surface::Torus { .. } => Vec::new(),
            Surface::Spline(spline) => {
                let ways = [spline.domain_u(), spline.domain_v()];
                let mut poles = Vec::new();
                for free in 0..2 {
                    let (first, last) = ways[free];
                    for end in [ways[1 - free].0, ways[1 - free].1] {
                        let at = |i: u32| {
                            let value = first + (last - first) * f64::from(i) / 8.0;
                            if free == 0 { (value, end) } else { (end, value) }
                        };
                        let place = |i: u32| spline.point(at(i).0, at(i).1);
                        if (1..=8).all(|i| (place(i) - place(0)).length() <= SAME) {
                            poles.push(pole(at(4).0, at(4).1, free));
                        }
                    }
                }
                poles
            }
        }
    }

    /// A parameter of the place that is nearest to a point.
    fn value(&self, p: Vec3, way: usize) -> f64 {
        let foot = self.ground().nearest(p);
        [foot.u, foot.v][way]
    }

    /// Where the face lies on a way that goes around, told by the corners of its facets. `None` when it lies all the
    /// way around.
    fn arc(&self, way: usize, first: f64, period: f64, poles: &[Pole]) -> Option<Arc> {
        let mut values = BTreeMap::new();
        // Of each facet where it begins, from 0 on, and how long it is.
        let mut parts = Vec::new();
        for corners in self.triangles() {
            let own = corners.map(|corner| {
                *values.entry(corner).or_insert_with(|| {
                    let p = self.corner(corner);
                    let is_pole = poles.iter().any(|pole| pole.free == way && (p - pole.place).length() <= SAME);
                    (!is_pole).then(|| self.value(p, way))
                })
            });
            let mut own = own.into_iter().flatten();
            let Some(one) = own.next() else { continue };
            let mut range = Range(one, one);
            own.for_each(|other| range.put(near(other, Some(Arc { middle: one, period }))));
            parts.push(((range.0 - first).rem_euclid(period), range.1 - range.0));
        }
        parts.sort_by(|a: &(f64, f64), b| a.0.total_cmp(&b.0));
        // The face lies outside of the widest gap.
        let mut end = parts.iter().fold(f64::NEG_INFINITY, |end, (from, long)| end.max(from + long)) - period;
        let mut widest = (GAP * period, None);
        for (from, long) in parts {
            if from - end > widest.0 {
                widest = (from - end, Some((from, end + period)));
            }
            end = end.max(from + long);
        }
        let (from, to) = widest.1?;
        // A spline counts from its first knot, an angle from the middle of a turn.
        let back = if matches!(self.surface, Surface::Spline(_)) || from < PI { 0.0 } else { period };
        Some(Arc { middle: first + 0.5 * (from + to) - back, period })
    }

    /// The bounds of the loops along x, y and z of the surface's frame.
    fn along_axes(&self) -> Result<[Range; 3]> {
        let strange = || Error::broken("a face has a border that cannot be turned");
        let (Surface::Plane { frame } | Surface::Cylinder { frame, .. } | Surface::Cone { frame, .. }) = self.surface
        else {
            return Err(strange());
        };
        let turned = |axis: Vec3| Vec3::new(frame.x.dot(axis), frame.y.dot(axis), frame.z.dot(axis));
        let matrix =
            Matrix { x: turned(Vec3::X), y: turned(Vec3::Y), z: turned(Vec3::Z), origin: frame.local(Vec3::ZERO) };
        let mut sides = [Range::EMPTY; 3];
        for step in self.loops.iter().flatten() {
            let (low, high) = step.segment.moved(&matrix).ok_or_else(strange)?.bounds();
            for corner in [low, high] {
                sides[0].put(corner.x);
                sides[1].put(corner.y);
                sides[2].put(corner.z);
            }
        }
        Ok(sides)
    }

    /// How far the loops reach in one parameter.
    fn along_edges(&self, way: usize, arc: Option<Arc>, poles: &[Pole]) -> Range {
        let mut range = Range::EMPTY;
        for step in self.loops.iter().flatten() {
            let [from, to] = step.ends();
            // An edge may run through a pole. Its two parts lie at different angles.
            let is_at = |t: f64| {
                let place = step.segment.curve.point(t);
                poles.iter().any(|pole| pole.free == way && (place - pole.place).length() <= SAME)
            };
            let mut cuts = vec![from, to];
            cuts.extend(poles.iter().map(|pole| step.segment.nearest(pole.place)).filter(|&t| is_at(t)));
            cuts.sort_by(f64::total_cmp);
            for pair in cuts.windows(2) {
                let (low, high) = (pair[0], pair[1]);
                if high - low <= BESIDE * (to - from).abs() {
                    continue;
                }
                let least = if is_at(low) { BESIDE } else { 0.0 };
                let most = if is_at(high) { 1.0 - BESIDE } else { 1.0 };
                let value = |part: f64| {
                    let t = low + (high - low) * part.clamp(least, most);
                    near(self.value(step.segment.curve.point(t), way), arc)
                };
                if way == 0 && self.is_straight(step) {
                    range.put(value(0.5));
                } else {
                    outermost(value, &mut range);
                }
            }
        }
        range
    }

    /// A line on a cylinder or a cone lies at one angle.
    fn is_straight(&self, step: &Step) -> bool {
        matches!(
            (self.surface, &step.segment.curve),
            (Surface::Cylinder { .. } | Surface::Cone { .. }, Curve::Line { .. })
        )
    }
}

/// The value so many turns away that it lies closest to the middle of the arc.
fn near(value: f64, arc: Option<Arc>) -> f64 {
    arc.map_or(value, |Arc { middle, period }| value - ((value - middle) / period).round() * period)
}

/// Puts in the smallest and the largest value that a function takes from 0 to 1.
fn outermost(value: impl Fn(f64) -> f64, range: &mut Range) {
    let part = |i: usize| i as f64 / f64::from(STRETCHES);
    let values: Vec<f64> = (0..=STRETCHES as usize).map(|i| value(part(i))).collect();
    for sign in [-1.0, 1.0] {
        let best = (1..values.len()).fold(0, |best, i| if sign * values[i] > sign * values[best] { i } else { best });
        range.put(values[best]);
        if best == 0 || best + 1 == values.len() {
            continue;
        }
        // Between its neighbours the function has one hill.
        let (mut low, mut high) = (part(best - 1), part(best + 1));
        for _ in 0..60 {
            let third = (high - low) / 3.0;
            if sign * value(low + third) < sign * value(high - third) {
                low += third;
            } else {
                high -= third;
            }
        }
        range.put(value(0.5 * (low + high)));
    }
}
