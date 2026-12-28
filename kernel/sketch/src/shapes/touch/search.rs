// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Circles that have to do with ellipses and splines.
//!
//! One curve leads: a circle that touches it at a given place is settled but for its radius, and one whose centre lies
//! there as well. A second demand gives a few radii for that place, because the circles through one place of the first
//! curve that touch a second one belong to the places of the second where the curvature of the circle through them is
//! largest or smallest. Newton's method goes from each of these circles to one that fulfils the third demand too. A
//! first step that looks long is no reason to leave a sample out: circles much larger than the curves have only such.
//! So no answer depends on a lucky start.

use super::{Place, Sampled, Thing, extent, flat, left};
use num::{Error, Result, Vec3, root_of_system};

/// How a circle lies beside another one: the radius is this many times the distance of the centres plus this many times
/// the other radius.
const SIDES: [(f64, f64); 3] = [(1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)];

/// Where a search begins: a circle, and for every demand the sample of its curve that belongs to it.
#[derive(Clone, Copy)]
struct Start {
    centre: Vec3,
    radius: f64,
    samples: [usize; 3],
}

/// The curve that leads, and what a place on it means.
struct Leader<'a> {
    number: usize,
    curve: &'a Sampled,
    /// The centre lies on it. Otherwise the circle touches it.
    centre: bool,
}

pub(super) fn circles(things: &[(usize, Thing)]) -> Result<Vec<(Vec3, f64)>> {
    let things: Vec<&Thing> = things.iter().map(|(_, thing)| thing).collect();
    let Ok(things) = <[&Thing; 3]>::try_from(things) else {
        return Err(Error::broken("a search for circles needs three demands"));
    };
    // A circle for the centre leads as a curve too: then it counts like an ellipse.
    let round = things.map(|thing| match thing {
        Thing::OnCircle(centre, radius) => Some(Thing::OnCurve(Box::new(ring(*centre, *radius)))),
        _ => None,
    });
    let things = [0, 1, 2].map(|i| round[i].as_ref().unwrap_or(things[i]));
    let lead = |number: usize| match things[number] {
        Thing::OnCurve(curve) => Some(Leader { number, curve, centre: true }),
        Thing::Curve(curve) => Some(Leader { number, curve, centre: false }),
        _ => None,
    };
    let leaders: Vec<Leader> = (0..3).filter_map(lead).collect();
    let Some(leader) = leaders.iter().find(|leader| leader.centre).or(leaders.first()) else {
        return Err(Error::broken("a search for circles needs a curve"));
    };
    let mut others: Vec<usize> = (0..3).filter(|&i| i != leader.number).collect();
    // The second demand has to say something about the radius.
    if let Thing::OnLine(..) | Thing::OnCurve(_) = things[others[0]] {
        others.swap(0, 1);
    }
    let limit = extent(things);
    let mut found: Vec<(Vec3, f64)> = Vec::new();
    for (number, place) in leader.curve.places.iter().enumerate() {
        for (second, bend) in choices(things[others[0]], leader, place) {
            let Some((centre, radius)) =
                circle(leader, place, bend).filter(|(_, radius)| *radius < super::HUGE * limit)
            else {
                continue;
            };
            for third in partners(things[others[1]], leader, place, centre) {
                let mut samples = [0; 3];
                samples[leader.number] = number;
                samples[others[0]] = second;
                samples[others[1]] = third;
                let start = Start { centre, radius, samples };
                let work = Work { things: &things, start, sides: sides(&things, &start) };
                if let Some(answer) = work.go(limit)
                    && !found.iter().any(|(p, r)| (*p - answer.0).length() + (r - answer.1).abs() <= 1e-9)
                {
                    found.push(answer);
                }
            }
        }
    }
    Ok(found)
}

fn ring(centre: Vec3, radius: f64) -> Sampled {
    let frame = geom::Frame { origin: centre, ..geom::Frame::WORLD };
    Sampled::of(&geom::Segment { curve: geom::Curve::Circle { frame, radius }, start: 0.0, end: std::f64::consts::TAU })
}

/// The circle at a place of the leading curve. `bend` is its curvature, above 0 on the left side, when it touches the
/// curve there, and its radius when its centre is there.
fn circle(leader: &Leader, place: &Place, bend: f64) -> Option<(Vec3, f64)> {
    let (centre, radius) =
        if leader.centre { (place.point, bend) } else { (place.point + place.normal / bend, 1.0 / bend.abs()) };
    (radius > 0.0 && radius.is_finite() && centre.x.is_finite() && centre.y.is_finite()).then_some((centre, radius))
}

/// All values of `bend` with which the circle at a place fulfils a demand, each with the sample of its curve.
fn choices(thing: &Thing, leader: &Leader, place: &Place) -> Vec<(usize, f64)> {
    let (p, n) = (place.point, place.normal);
    if leader.centre {
        return match thing {
            Thing::Point(q) => vec![(0, (p - *q).length())],
            Thing::Line(q, normal) => vec![(0, (p - *q).dot(*normal).abs())],
            Thing::Circle(q, radius) => {
                let far = (p - *q).length();
                vec![(0, (far - radius).abs()), (0, far + radius)]
            }
            Thing::Radius(radius) => vec![(0, *radius)],
            Thing::Curve(curve) => curve.turning(|own| (own.point - p).length()),
            _ => Vec::new(),
        };
    }
    let through = |q: Vec3| 2.0 * n.dot(q - p) / (q - p).dot(q - p);
    match thing {
        Thing::Point(q) => vec![(0, through(*q))],
        Thing::Line(q, normal) => {
            let (far, along) = ((p - *q).dot(*normal), normal.dot(n));
            [1.0, -1.0].map(|side| (0, (side - along) / far)).to_vec()
        }
        Thing::Circle(q, radius) => {
            let away = p - *q;
            let power = away.dot(away) - radius * radius;
            [1.0, -1.0].map(|side| (0, (side * 2.0 * radius - 2.0 * n.dot(away)) / power)).to_vec()
        }
        Thing::Radius(radius) => vec![(0, 1.0 / radius), (0, -1.0 / radius)],
        Thing::Curve(curve) => curve.turning(|own| through(own.point)),
        _ => Vec::new(),
    }
}

/// The samples of the third demand that may belong to a circle.
fn partners(thing: &Thing, leader: &Leader, place: &Place, centre: Vec3) -> Vec<usize> {
    match thing {
        Thing::Curve(_) => choices(thing, leader, place).into_iter().map(|(sample, _)| sample).collect(),
        Thing::OnCurve(curve) => {
            curve.turning(|own| -(own.point - centre).length()).into_iter().map(|(sample, _)| sample).collect()
        }
        _ => vec![0],
    }
}

/// On which side of each thing the circle lies.
fn sides(things: &[&Thing; 3], start: &Start) -> [(f64, f64); 3] {
    [0, 1, 2].map(|i| match things[i] {
        Thing::Line(p, normal) => ((start.centre - *p).dot(*normal).signum(), 0.0),
        Thing::Curve(curve) => {
            let place = &curve.places[start.samples[i]];
            ((start.centre - place.point).dot(place.normal).signum(), 0.0)
        }
        Thing::Circle(p, radius) => {
            let far = (start.centre - *p).length();
            let miss = |side: &(f64, f64)| (side.0 * far + side.1 * radius - start.radius).abs();
            SIDES.into_iter().min_by(|a, b| miss(a).total_cmp(&miss(b))).unwrap_or(SIDES[0])
        }
        _ => (0.0, 0.0),
    })
}

struct Work<'a> {
    things: &'a [&'a Thing; 3],
    start: Start,
    sides: [(f64, f64); 3],
}

impl Work<'_> {
    /// The circle that Newton's method reaches from the start.
    fn go(&self, size: f64) -> Option<(Vec3, f64)> {
        let start = [self.start.centre.x, self.start.centre.y, self.start.radius, 0.0, 0.0, 0.0];
        let free = (f64::NEG_INFINITY, f64::INFINITY);
        let mut bounds = [free, free, (0.0, f64::INFINITY), free, free, free];
        for i in 0..3 {
            if let Thing::Curve(curve) | Thing::OnCurve(curve) = self.things[i] {
                let place = &curve.places[self.start.samples[i]];
                bounds[3 + i] = if curve.closed {
                    let half = (curve.high - curve.low) / 2.0 * place.speed;
                    (-half, half)
                } else {
                    ((curve.low - place.t) * place.speed, (curve.high - place.t) * place.speed)
                };
            }
        }
        let close = 1e-10 * (1.0 + size + self.start.centre.length() * 1e-3);
        let answer = root_of_system(|x| self.functions(x), start, bounds, close)?;
        Some((Vec3::new(answer[0], answer[1], 0.0), answer[2]))
    }

    /// What the circle still misses, and the slopes. The unknowns are the centre, the radius and for each demand the way
    /// along its curve from its sample, all in millimetres.
    fn functions(&self, x: [f64; 6]) -> ([f64; 6], [[f64; 6]; 6]) {
        let (mut values, mut slopes) = ([0.0; 6], [[0.0; 6]; 6]);
        let (centre, radius) = (Vec3::new(x[0], x[1], 0.0), x[2]);
        for i in 0..3 {
            let side = self.sides[i];
            let (row, own) = (i, 3 + i);
            // Without a curve this unknown stays 0.
            values[own] = x[own];
            slopes[own][own] = 1.0;
            let mut set = |value: f64, away: Vec3, by_radius: f64| {
                values[row] = value;
                slopes[row][..3].copy_from_slice(&[away.x, away.y, by_radius]);
            };
            match self.things[i] {
                Thing::Point(p) => {
                    let away = centre - *p;
                    set(away.length() - radius, away.unit().unwrap_or(Vec3::ZERO), -1.0);
                }
                Thing::Line(p, normal) => set(side.0 * (centre - *p).dot(*normal) - radius, *normal * side.0, -1.0),
                Thing::OnLine(p, normal) => set((centre - *p).dot(*normal), *normal, 0.0),
                Thing::Circle(p, size) => {
                    let away = centre - *p;
                    let out = away.unit().unwrap_or(Vec3::ZERO);
                    set(side.0 * away.length() + side.1 * size - radius, out * side.0, -1.0);
                }
                Thing::Radius(size) => set(radius - size, Vec3::ZERO, 1.0),
                Thing::Curve(curve) | Thing::OnCurve(curve) => {
                    let place = &curve.places[self.start.samples[i]];
                    let t = curve.keep(place.t + x[own] / place.speed);
                    let [point, way, bend] = curve.curve.derivatives(t);
                    let (way, bend) = (flat(way), flat(bend));
                    let speed = way.length();
                    let along = way.unit().unwrap_or(Vec3::ZERO);
                    let normal = left(along);
                    let away = centre - flat(point);
                    // How the direction turns, and how far the place moves, with one step of this unknown.
                    let turn = way.cross(bend).z / (speed * speed) / place.speed;
                    let moved = speed / place.speed;
                    let touches = if let Thing::Curve(_) = self.things[i] { side.0 } else { 0.0 };
                    set(away.dot(normal) - touches * radius, normal, -touches);
                    values[own] = away.dot(along);
                    slopes[row][own] = -turn * away.dot(along);
                    slopes[own] = [along.x, along.y, 0.0, 0.0, 0.0, 0.0];
                    slopes[own][own] = turn * away.dot(normal) - moved;
                }
                _ => {}
            }
        }
        (values, slopes)
    }
}
