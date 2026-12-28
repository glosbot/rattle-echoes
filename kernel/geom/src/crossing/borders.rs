// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What the borders of two areas have in common with the other surface: places, pieces that run along it, and the
//! places where a border leaves it.

use super::area::{GRAZE, Side, TOUCH};
use super::hits::{Thread, thread_and_side};
use super::meet::{Place, direction};
use super::pieces::{near, touch_point};
use super::{Crossing, Line, OnBoth};
use crate::Segment;
use num::Vec3;

/// How far beside a border on which the surfaces touch a crossing line counts as a part of it, in millimetres.
pub const WIDE: f64 = 3.0 * TOUCH / GRAZE;

/// What the borders of both sides have in common with the other side.
#[derive(Default)]
pub struct OnBorders {
    /// Places where a border goes through the other surface or touches it, ends of pieces along it included.
    pub places: Vec<Place>,
    /// Places from which a crossing line can be followed.
    pub seeds: Vec<Place>,
    /// Places where a border goes farther than `TOUCH` from the other surface, and how far beside them the line can run:
    /// from there on it runs outside of the borders, or comes back.
    pub leaves: Vec<(Place, f64)>,
    /// Pieces of borders that run along the other surface at an angle.
    pub along: Vec<Beside>,
    /// Pieces of borders along which the surfaces touch.
    pub touching: Vec<Segment>,
    /// The ends of these pieces, with the direction of the border.
    pub level: Vec<(Place, Vec3)>,
}

/// A piece of a border that lies on the other surface within `TOUCH`, where the two surfaces are not level, or not
/// everywhere. The true crossing line runs in it or close to it, perhaps outside of the borders.
#[derive(Clone)]
pub struct Beside {
    pub piece: Segment,
    /// Places in it, with the sine of the angle between the surfaces.
    pub places: Vec<(Place, f64)>,
    /// It goes from border to border. Otherwise the border itself leaves the other surface at a tiny angle.
    pub ends: bool,
}

pub fn sine(sides: (&Side, &Side), place: &Place) -> Option<f64> {
    let (da, db) =
        (sides.0.surface.derivatives(place.a.0, place.a.1), sides.1.surface.derivatives(place.b.0, place.b.1));
    Some(da.u.cross(da.v).unit()?.cross(db.u.cross(db.v).unit()?).length())
}

pub fn on_borders(sides: (&Side, &Side)) -> Result<OnBorders, &'static str> {
    let mut found = OnBorders::default();
    let on_both = |p: Vec3| Place { point: p, a: sides.0.find(p), b: sides.1.find(p) };
    for (own, other) in [(sides.0, sides.1), (sides.1, sides.0)] {
        for edge in &own.edges {
            let common = thread_and_side(&Thread::new(edge), other)?;
            for hit in common.places {
                let place = on_both(hit.point);
                found.places.push(place);
                found.seeds.push(place);
            }
            for (from, to) in common.along {
                let at = |share: f64| on_both(edge.curve.point(from + (to - from) * share));
                found.places.push(at(0.0));
                found.places.push(at(1.0));
                for place in [at(0.0), at(1.0)] {
                    let sine = sine(sides, &place).unwrap_or(0.0);
                    found.leaves.push((place, Beside::reach(&(place, sine))));
                }
                let places: Vec<(Place, f64)> = (0..16)
                    .map(|i| at((i as f64 + 0.5) / 16.0))
                    .map(|place| (place, sine(sides, &place).unwrap_or(0.0)))
                    .collect();
                let ends =
                    [(from, edge.start.min(edge.end)), (to, edge.start.max(edge.end))].iter().all(|&(t, end)| {
                        let p = edge.curve.point(t);
                        let far = |border: &Segment| (border.curve.point(border.nearest(p)) - p).length();
                        (edge.curve.point(end) - p).length() <= 10.0 * TOUCH
                            || other.edges.iter().any(|border| far(border) <= 10.0 * TOUCH)
                    });
                let steep = |place: &(Place, f64)| place.1 > GRAZE;
                if ends && places.iter().any(steep) {
                    let piece = Segment { curve: edge.curve.clone(), start: from, end: to };
                    found.along.push(Beside { piece, places, ends });
                    continue;
                }
                // The border leaves the other surface, or the surfaces are nearly level all along it
                let mut first = 0;
                for run in places.chunk_by(|a, b| steep(a) == steep(b)) {
                    let t = |i: usize| from + (to - from) * i as f64 / 16.0;
                    let piece = Segment { curve: edge.curve.clone(), start: t(first), end: t(first + run.len()) };
                    first += run.len();
                    if steep(&run[0]) {
                        found.along.push(Beside { piece, places: run.to_vec(), ends: false });
                        continue;
                    }
                    let known = |i: usize| {
                        let p = piece.curve.point(piece.start + (piece.end - piece.start) * i as f64 / 8.0);
                        let near = |other: &Segment| (other.curve.point(other.nearest(p)) - p).length() <= 3.0 * TOUCH;
                        found.touching.iter().any(near)
                    };
                    if !(1..8).all(known) {
                        for t in [piece.start, piece.end] {
                            let way = piece.curve.derivatives(t)[1].unit();
                            found.level.extend(way.map(|way| (on_both(piece.curve.point(t)), way)));
                        }
                        found.touching.push(piece);
                    }
                }
            }
        }
    }
    Ok(found)
}

impl Beside {
    /// How far beside a place of the piece the true line can run.
    pub fn reach((_, sine): &(Place, f64)) -> f64 {
        3.0 * TOUCH / sine.max(GRAZE)
    }

    /// Does a line run in the piece or right beside it, over its whole length?
    pub fn holds(&self, line: &Line) -> bool {
        let reach = self.places.iter().map(Beside::reach).fold(0.0, f64::max);
        line.on.iter().all(|on| self.passes(on.point, reach))
    }

    pub fn passes(&self, p: Vec3, reach: f64) -> bool {
        let (low, high) = (self.piece.start.min(self.piece.end), self.piece.start.max(self.piece.end));
        let near = |t: f64| (self.piece.curve.point(t) - p).length() <= reach;
        let t = self.piece.curve.nearest(p);
        near(low) || near(high) || (t >= low && t <= high && near(t))
    }

    /// Adds what no line covers yet. The piece itself is a line, if it goes from border to border. Otherwise the
    /// surfaces only touch there.
    pub fn add_to(&self, sides: (&Side, &Side), known: &mut Vec<Beside>, result: &mut Crossing) {
        let covered: Vec<bool> = self
            .places
            .iter()
            .map(|place| {
                let reach = Beside::reach(place);
                known.iter().any(|other| other.passes(place.0.point, reach))
                    || result.lines.iter().any(|line| close_to(line, place.0.point, reach))
            })
            .collect();
        if covered.iter().all(|&covered| covered) {
            return;
        }
        let on_both = |t: f64| {
            let point = self.piece.curve.point(t);
            OnBoth { t, point, a: sides.0.find(point), b: sides.1.find(point) }
        };
        let (start, end) = (self.piece.start, self.piece.end);
        let mut on: Vec<OnBoth> = (0..=16).map(|i| on_both(start + (end - start) * i as f64 / 16.0)).collect();
        let long: f64 = on.windows(2).map(|pair| (pair[1].point - pair[0].point).length()).sum();
        let least = self.places.iter().map(|place| place.1).fold(1.0, f64::min);
        let short = 10.0 * TOUCH / self.places.iter().map(|place| place.1).fold(GRAZE, f64::max);
        let middle = on[8];
        if !self.ends || long <= short {
            for run in covered.chunk_by(|a, b| a == b).scan(0, |at, run| {
                *at += run.len();
                Some((*at - run.len(), run))
            }) {
                if let (first, [false, ..]) = run {
                    touch_point(&mut result.touches, self.places[first + run.1.len() / 2].0.point);
                }
            }
            return;
        }
        result.lines.retain(|line| !self.holds(line));
        let along = |line: Vec3| line.dot(self.piece.curve.derivatives(middle.t)[1]) * (end - start) >= 0.0;
        let parts = (sides.0.part(middle.a), sides.1.part(middle.b));
        let place = Place { point: middle.point, a: middle.a, b: middle.b };
        let mut segment = self.piece.clone();
        if direction(sides, &parts, &place).is_some_and(|(line, _)| !along(line)) {
            segment = segment.reversed();
            on.reverse();
            for (i, place) in on.iter_mut().enumerate() {
                place.t = segment.start + (segment.end - segment.start) * i as f64 / 16.0;
            }
        }
        let closed = (on[0].point - on[16].point).length() <= TOUCH;
        result.lines.push(Line { segment, closed, exact: false, on, least_angle: least.min(1.0).asin() });
        known.push(self.clone());
    }
}

/// Does a line that was traced come as near to p as `reach`?
pub fn close_to(line: &Line, p: Vec3, reach: f64) -> bool {
    let points: Vec<Vec3> = line.on.iter().map(|on| on.point).collect();
    let longest = points.windows(2).map(|pair| (pair[1] - pair[0]).length()).fold(0.0, f64::max);
    if near(&points, p) > reach + 0.2 * longest {
        return false;
    }
    let t = line.segment.curve.nearest(p).clamp(line.segment.start, line.segment.end);
    (line.segment.curve.point(t) - p).length() <= reach
}

/// Places at the borders near which a line has to run, each with a direction across which it lies and how far away it
/// can be.
pub fn beside_borders(sides: (&Side, &Side), borders: &OnBorders) -> Vec<(Place, Vec3, f64)> {
    let (a, b) = sides;
    let mut starts = Vec::new();
    // Where a border runs along the other surface at an angle, there is a line in it or close to it
    for (at, reach) in borders.along.iter().flat_map(|beside| &beside.places).map(|at| (at.0, Beside::reach(at))) {
        starts.extend(direction(sides, &(a.part(at.a), b.part(at.b)), &at).map(|(way, _)| (at, way, reach)));
    }
    // Where the surfaces touch along a border and that border leaves the other surface, their true crossing runs beside
    // it: at sqrt(2 e / k), when they are e apart and curve away from each other with k
    for (at, way) in &borders.level {
        let Some(across) = a.surface.normal(at.a.0, at.a.1).map(|normal| normal.cross(*way)) else {
            continue;
        };
        for out in [WIDE, -WIDE] {
            let point = at.point + across * out;
            starts.push((Place { point, a: a.foot(point, at.a), b: b.foot(point, at.b) }, *way, 2.0 * WIDE));
        }
    }
    starts
}
