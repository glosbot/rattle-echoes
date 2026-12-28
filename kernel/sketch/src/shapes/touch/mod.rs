// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Circles and lines that touch curves: every answer, for all kinds of curves.
//!
//! Points, lines and circles alone lead to linear and square equations ([`closed`]). As soon as an ellipse or a spline
//! takes part, or the centre has to lie on a circle, the answers are searched ([`search`], [`lines`]).

mod centres;
mod closed;
mod lines;
mod search;

pub use centres::centres;
pub use lines::{LineDemand, Tangent, lines};

use crate::plane::{TOUCH, is_level};
use geom::{Curve, Segment};
use num::{Error, Result, Vec3};
use std::f64::consts::TAU;

/// Circles whose centres and radii differ by less than this, in millimetres, are one. Where two answers become one, as
/// for a circle that just touches from one side to the other, rounding leaves them about 1e-6 mm apart.
const MERGE: f64 = 2e-5;
/// The curve between two samples turns by less than this, in radians.
const BEND: f64 = 0.1;
/// At least so many steps along each smooth part of a curve.
const STEPS: usize = 24;
/// A circle that is so many times larger than everything it has to do with is a line.
const HUGE: f64 = 1e5;

/// What a circle has to do. A circle has three free numbers: `Centre` takes two of them, all others one.
#[derive(Clone, Copy, Debug)]
pub enum Demand<'a> {
    /// It touches the curve. A line, a circle and an ellipse count as a whole, beyond the ends of the piece;
    /// [`Touch::on_piece`] tells whether the place lies on the piece itself. A spline ends where it ends.
    Touches(&'a Segment),
    /// It goes through the point.
    Passes(Vec3),
    /// It has this radius, in millimetres.
    Radius(f64),
    /// Its centre is here.
    Centre(Vec3),
    /// Its centre lies on the curve, which counts as a whole like one that it touches.
    CentreOn(&'a Segment),
}

/// A place where a circle or a line touches a curve.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Touch {
    /// Which of the given demands it belongs to.
    pub demand: usize,
    /// The parameter of the curve. On a circle and an ellipse it lies in the piece when some turn of it does.
    pub t: f64,
    /// The place itself, in millimetres.
    pub point: Vec3,
    /// Whether it lies on the given piece and not only on the rest of its curve.
    pub on_piece: bool,
}

/// A circle that does all that was asked.
#[derive(Clone, Debug, PartialEq)]
pub struct Round {
    /// In millimetres, at the height of the curves.
    pub centre: Vec3,
    /// In millimetres, above 0.
    pub radius: f64,
    /// Where it touches: one place for each `Demand::Touches`, in their order.
    pub touches: Vec<Touch>,
}

/// All circles that fulfil the demands, from the smallest to the largest, equally large ones by x and y of their
/// centres. None is an empty list and no error. A circle does not touch itself, and one more than 100 000 times larger
/// than the figure counts as a line and is left out.
///
/// Refused: demands that do not settle three numbers, or that leave a whole family of circles, such as three times the
/// same line. Missing: curves that leave a plane parallel to that of the sketch, or lie at different heights.
pub fn circles(demands: &[Demand]) -> Result<Vec<Round>> {
    let settled: usize = demands.iter().map(|demand| if let Demand::Centre(_) = demand { 2 } else { 1 }).sum();
    if settled != 3 {
        return Err(Error::refused(format!("a circle needs three numbers, and the demands settle {settled}")));
    }
    let (things, z) = things(demands)?;
    let mut found =
        match things.iter().find_map(|(_, thing)| if let Thing::Middle(at) = thing { Some(*at) } else { None }) {
            Some(centre) => around(centre, &things),
            None if on_two(&things) => crossing_centres(demands, &things)?,
            None => match closed::circles(&things)? {
                Some(found) => found,
                None => search::circles(&things)?,
            },
        };
    let size = extent(things.iter().map(|(_, thing)| thing));
    found.retain(|(centre, radius)| *radius > 1e-9 * size && *radius < HUGE * size && centre.x.is_finite());
    found.retain(|(centre, radius)| !things.iter().any(|(_, thing)| thing.is(*centre, *radius)));
    sort(&mut found);
    let round = |(centre, radius): (Vec3, f64)| {
        let touches = things.iter().filter_map(|(demand, thing)| thing.touch(*demand, demands, centre, radius));
        Round {
            centre: Vec3 { z, ..centre },
            radius,
            touches: touches.map(|t| Touch { point: Vec3 { z, ..t.point }, ..t }).collect(),
        }
    };
    Ok(found.into_iter().map(round).collect())
}

fn sort(found: &mut Vec<(Vec3, f64)>) {
    let near = |a: f64, b: f64| (a - b).abs() <= MERGE;
    let same = |a: &(Vec3, f64), b: &(Vec3, f64)| (a.0 - b.0).length() <= MERGE && near(a.1, b.1);
    let mut kept: Vec<(Vec3, f64)> = Vec::new();
    for one in found.drain(..) {
        if !kept.iter().any(|other| same(other, &one)) {
            kept.push(one);
        }
    }
    let step = |x: f64| (x / MERGE).round();
    let by = |a: f64, b: f64| step(a).total_cmp(&step(b));
    kept.sort_by(|a, b| by(a.1, b.1).then(by(a.0.x, b.0.x)).then(by(a.0.y, b.0.y)));
    *found = kept;
}

/// A demand, ready for the work: everything lies in z = 0.
enum Thing {
    Point(Vec3),
    /// A line without ends: a point on it and the normal.
    Line(Vec3, Vec3),
    Circle(Vec3, f64),
    Curve(Box<Sampled>),
    Radius(f64),
    Middle(Vec3),
    /// The same three as places for the centre.
    OnLine(Vec3, Vec3),
    OnCircle(Vec3, f64),
    OnCurve(Box<Sampled>),
}

/// A curve with places so close together that nothing is missed between them.
struct Sampled {
    curve: Curve,
    low: f64,
    high: f64,
    /// It goes on at its start when it reaches its end.
    closed: bool,
    places: Vec<Place>,
}

#[derive(Clone, Copy)]
struct Place {
    t: f64,
    point: Vec3,
    /// To the left of the way, with length 1.
    normal: Vec3,
    /// How fast the curve runs, in millimetres for one step of its parameter.
    speed: f64,
}

/// The direction to the left, as long as the given one.
fn left(way: Vec3) -> Vec3 {
    Vec3::new(-way.y, way.x, 0.0)
}

fn flat(p: Vec3) -> Vec3 {
    Vec3 { z: 0.0, ..p }
}

/// The demands as things, each with its number, and their height.
fn things(demands: &[Demand]) -> Result<(Vec<(usize, Thing)>, f64)> {
    let mut height: Option<f64> = None;
    let mut things = Vec::new();
    for (number, demand) in demands.iter().enumerate() {
        let at = match demand {
            Demand::Touches(piece) | Demand::CentreOn(piece) => {
                check(piece)?;
                Some(piece.start_point())
            }
            Demand::Passes(p) | Demand::Centre(p) => Some(*p),
            Demand::Radius(radius) => {
                if !(*radius > 0.0 && radius.is_finite()) {
                    return Err(Error::refused(format!("a circle has the radius {radius}")));
                }
                None
            }
        };
        if let Some(p) = at {
            level(&mut height, p)?;
        }
        things.push((
            number,
            match demand {
                Demand::Touches(piece) => Thing::of(piece),
                Demand::CentreOn(piece) => match Thing::of(piece) {
                    Thing::Line(p, normal) => Thing::OnLine(p, normal),
                    Thing::Circle(centre, radius) => Thing::OnCircle(centre, radius),
                    Thing::Curve(curve) => Thing::OnCurve(curve),
                    other => other,
                },
                Demand::Passes(p) => Thing::Point(flat(*p)),
                Demand::Radius(radius) => Thing::Radius(*radius),
                Demand::Centre(p) => Thing::Middle(flat(*p)),
            },
        ));
    }
    Ok((things, height.unwrap_or(0.0)))
}

/// All things have to lie at one height.
fn level(height: &mut Option<f64>, p: Vec3) -> Result<()> {
    if !(p.x.is_finite() && p.y.is_finite() && p.z.is_finite()) {
        return Err(Error::refused("a place is not a number"));
    }
    if (p.z - *height.get_or_insert(p.z)).abs() > TOUCH {
        return Err(Error::missing("touching curves at different heights", "sketch"));
    }
    Ok(())
}

fn check(piece: &Segment) -> Result<()> {
    if !(piece.start.is_finite() && piece.end.is_finite() && piece.start != piece.end) {
        return Err(Error::refused("a curve to be touched has no length"));
    }
    if !is_level(piece) {
        return Err(Error::missing("touching curves that leave the plane of the sketch", "sketch"));
    }
    Ok(())
}

impl Thing {
    fn of(piece: &Segment) -> Thing {
        match &piece.curve {
            Curve::Line { origin, direction } => Thing::Line(flat(*origin), left(flat(*direction))),
            Curve::Circle { frame, radius } => Thing::Circle(flat(frame.origin), *radius),
            Curve::Ellipse { frame, major, minor } if major == minor => Thing::Circle(flat(frame.origin), *major),
            _ => Thing::Curve(Box::new(Sampled::of(piece))),
        }
    }

    /// Whether the circle is the given one itself.
    fn is(&self, centre: Vec3, radius: f64) -> bool {
        match self {
            Thing::Circle(own, size) => (*own - centre).length() <= MERGE && (size - radius).abs() <= MERGE,
            _ => false,
        }
    }

    fn touch(&self, demand: usize, demands: &[Demand], centre: Vec3, radius: f64) -> Option<Touch> {
        let point = match self {
            Thing::Line(p, normal) => centre - *normal * (centre - *p).dot(*normal),
            Thing::Circle(own, size) => {
                let away = centre - *own;
                let out = away.unit()?;
                // The circle lies outside, inside, or around the other one.
                let far = away.length();
                let (outside, inside, around) = (far - size - radius, size - far - radius, far + size - radius);
                let turned = around.abs() < outside.abs().min(inside.abs());
                *own + out * if turned { -*size } else { *size }
            }
            Thing::Curve(curve) => {
                let gap = |p: Vec3| ((centre - p).length() - radius).abs();
                curve.feet(centre).into_iter().min_by(|a, b| gap(a.1).total_cmp(&gap(b.1)))?.1
            }
            _ => return None,
        };
        let Demand::Touches(piece) = demands[demand] else { return None };
        Some(touch_at(demand, piece, point))
    }
}

/// The place on a piece, or on the rest of its curve, at a point in z = 0.
fn touch_at(demand: usize, piece: &Segment, point: Vec3) -> Touch {
    let point = Vec3 { z: piece.start_point().z, ..point };
    let near = piece.nearest(point);
    let on_piece = (piece.curve.point(near) - point).length() <= TOUCH;
    Touch { demand, t: if on_piece { near } else { piece.curve.nearest(point) }, point, on_piece }
}

impl Sampled {
    /// Ellipses and circles as a whole, splines from end to end.
    fn of(piece: &Segment) -> Sampled {
        let mut knots = Vec::new();
        let (low, high) = match &piece.curve {
            Curve::Spline(spline) => {
                let range = (piece.start.min(piece.end), piece.start.max(piece.end));
                knots.extend(spline.knots.iter().copied().filter(|&knot| range.0 < knot && knot < range.1));
                knots.dedup();
                range
            }
            Curve::Line { .. } => (piece.start.min(piece.end), piece.start.max(piece.end)),
            _ => (0.0, TAU),
        };
        knots.insert(0, low);
        knots.push(high);
        let curve = piece.curve.clone();
        let at = |t: f64| {
            let [point, way, _] = curve.derivatives(t);
            // Where the curve stands still, a little beside is as good.
            let way = if way.length() > 0.0 {
                way
            } else {
                curve.derivatives(t + 1e-7 * (high - low) * if t < (low + high) / 2.0 { 1.0 } else { -1.0 })[1]
            };
            let normal = left(flat(way)).unit().unwrap_or(Vec3::ZERO);
            Place { t, point: flat(point), normal, speed: way.length() }
        };
        let steps = if knots.len() > 2 { (4 * STEPS / knots.len()).max(6) } else { 4 * STEPS };
        let mut places = vec![at(low)];
        for ends in knots.windows(2) {
            for step in 1..=steps {
                let t =
                    if step == steps { ends[1] } else { ends[0] + (ends[1] - ends[0]) * step as f64 / steps as f64 };
                let from = places[places.len() - 1];
                finer(&at, from, at(t), 0, &mut places);
            }
        }
        let closed = (places[0].point - places[places.len() - 1].point).length() <= 1e-7
            && places[0].normal.dot(places[places.len() - 1].normal) > 1.0 - 1e-9;
        Sampled { curve, low, high, closed, places }
    }

    /// The places where a function of the samples is largest or smallest among its neighbours.
    fn turning(&self, value: impl Fn(&Place) -> f64) -> Vec<(usize, f64)> {
        // A closed curve has its first place twice.
        let count = self.places.len() - usize::from(self.closed);
        let values: Vec<f64> = self.places[..count].iter().map(value).collect();
        let beside = |i: usize, step: isize| {
            let next = i as isize + step;
            let inside = (0..count as isize).contains(&next);
            if self.closed || inside { Some(values[next.rem_euclid(count as isize) as usize]) } else { None }
        };
        let turns = |&i: &usize| {
            let (a, own, b) = (beside(i, -1), values[i], beside(i, 1));
            let (a, b) = (a.or(b).unwrap_or(own), b.or(a).unwrap_or(own));
            own.is_finite() && (own - a) * (own - b) >= 0.0
        };
        (0..count).filter(turns).map(|i| (i, values[i])).collect()
    }

    /// The places where the way to a point leaves the curve at a right angle, with their parameters.
    fn feet(&self, p: Vec3) -> Vec<(f64, Vec3)> {
        let mut found: Vec<(f64, Vec3)> = Vec::new();
        for (i, _) in self.turning(|place| (place.point - p).length()) {
            let mut t = self.places[i].t;
            for _ in 0..50 {
                let [point, way, bend] = self.curve.derivatives(t);
                let away = flat(point) - p;
                let slope = away.dot(way);
                let steep = way.dot(way) + away.dot(bend);
                let step = if steep != 0.0 { -slope / steep } else { 0.0 };
                let next = self.keep(t + step.clamp(-self.reach(i), self.reach(i)));
                let done = (next - t).abs() * way.length() <= 1e-15 * (1.0 + p.length());
                t = next;
                if done {
                    break;
                }
            }
            let [point, way, _] = self.curve.derivatives(t);
            let point = flat(point);
            let off = way.unit().map_or(0.0, |way| (point - p).dot(way).abs());
            if off <= 1e-7 * (1.0 + 1e-3 * p.length())
                && found.iter().all(|(_, other)| (*other - point).length() > 1e-9)
            {
                found.push((t, point));
            }
        }
        found
    }

    /// How far the parameter may go in one step from a sample.
    fn reach(&self, i: usize) -> f64 {
        let last = self.places.len() - 1;
        self.places[(i + 1).min(last)].t - self.places[i.max(1) - 1].t
    }

    /// Back into the curve: around it when it is closed.
    fn keep(&self, t: f64) -> f64 {
        if self.closed {
            self.low + (t - self.low).rem_euclid(self.high - self.low)
        } else {
            t.clamp(self.low, self.high)
        }
    }
}

/// Adds the places after `from` up to `to`, close enough for the bends of the curve.
fn finer(at: &impl Fn(f64) -> Place, from: Place, to: Place, depth: usize, places: &mut Vec<Place>) {
    if depth < 12 && from.normal.dot(to.normal) < BEND.cos() {
        let middle = at((from.t + to.t) / 2.0);
        finer(at, from, middle, depth + 1, places);
        finer(at, middle, to, depth + 1, places);
    } else {
        places.push(to);
    }
}

/// How large the figure is: the farthest place from the first one, or the largest radius.
fn extent<'a>(things: impl IntoIterator<Item = &'a Thing>) -> f64 {
    let mut first: Option<Vec3> = None;
    let mut size = 0f64;
    for thing in things {
        let mut reach = |p: Vec3| size = size.max((p - *first.get_or_insert(p)).length());
        match thing {
            Thing::Point(p) | Thing::Middle(p) | Thing::Line(p, _) | Thing::OnLine(p, _) => reach(*p),
            Thing::Circle(p, radius) | Thing::OnCircle(p, radius) => {
                reach(*p);
                size = size.max(*radius);
            }
            Thing::Radius(radius) => size = size.max(*radius),
            Thing::Curve(curve) | Thing::OnCurve(curve) => curve.places.iter().for_each(|place| reach(place.point)),
        }
    }
    size
}

/// The circles around a given centre.
fn around(centre: Vec3, things: &[(usize, Thing)]) -> Vec<(Vec3, f64)> {
    let radii = things.iter().flat_map(|(_, thing)| match thing {
        Thing::Point(p) => vec![(*p - centre).length()],
        Thing::Line(p, normal) => vec![(centre - *p).dot(*normal).abs()],
        Thing::Circle(own, radius) => {
            let far = (centre - *own).length();
            // Around one centre two circles never touch.
            if far <= 1e-12 * radius { Vec::new() } else { vec![(far - radius).abs(), far + radius] }
        }
        Thing::Curve(curve) => curve.feet(centre).into_iter().map(|(_, p)| (p - centre).length()).collect(),
        Thing::Radius(radius) => vec![*radius],
        _ => Vec::new(),
    });
    radii.map(|radius| (centre, radius)).collect()
}

/// Whether two curves settle the centre.
fn on_two(things: &[(usize, Thing)]) -> bool {
    let on = |thing: &Thing| matches!(thing, Thing::OnLine(..) | Thing::OnCircle(..) | Thing::OnCurve(_));
    things.iter().filter(|(_, thing)| on(thing)).count() == 2
}

/// Circles whose centres lie where two curves cross; these count from end to end only.
fn crossing_centres(demands: &[Demand], things: &[(usize, Thing)]) -> Result<Vec<(Vec3, f64)>> {
    let curves: Vec<&Segment> = demands
        .iter()
        .filter_map(|demand| if let Demand::CentreOn(piece) = demand { Some(*piece) } else { None })
        .collect();
    let meet = geom::crossing::curve_and_curve(curves[0], curves[1]).map_err(Error::refused)?;
    if !meet.along.is_empty() {
        return Err(Error::refused("two curves for the centre of a circle lie on each other"));
    }
    Ok(meet.places.iter().flat_map(|place| around(flat(place.point), things)).collect())
}
