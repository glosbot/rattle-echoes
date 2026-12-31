// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What the balls inside an area touch: smooth pieces of its border, and corners that point into it.

use super::super::left;
use super::super::near::{Reach, way_at};
use super::super::parallel::smooth_parts;
use geom::{Curve, Segment};
use num::{Error, Result, Vec3, root};
use std::f64::consts::{PI, TAU};
use std::sync::Arc;

/// Pieces that turn by less than this from one to the next, in radians, go on smoothly.
const SMOOTH: f64 = 1e-9;
/// So much deeper than this, in millimetres, has a ball to reach into a side before it counts.
const DEEP: f64 = 1e-11;
/// What two ways of working out the same distance may differ by.
const NOISE: f64 = 1e-13;
/// A place that is this near to the next side, in millimetres, may lie at the joint with it.
const NEAR: f64 = 1e-3;
/// So many places between two knots are asked how sharply the curve bends there.
const LOOKS: usize = 24;
/// So near to a knot, as a part of the span, the curve is asked once more whether it bends more or less than at the knot:
/// a highest or lowest place between a knot and the first look after it would be missed.
const BY_KNOT: f64 = 1e-6;
/// Into so many parts a piece is divided for a first guess at the size of a ball.
const MARKS: u32 = 4;

/// What a border does where one piece ends and the next begins.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Joint {
    Smooth,
    /// The corner points away from the area. The axis ends in it.
    Outer,
    /// The corner points into the area. The number is that of its own site.
    Inner(usize),
}

pub(super) enum Shape {
    /// The area lies to its left. Its bend rises or falls all the way, so no ball touches it twice.
    Piece(Segment),
    /// A corner that points into the area: the directions out of it that no side meets at a right angle, from an angle
    /// on, and by how far it turns.
    Corner { at: Vec3, from: f64, turn: f64 },
}

/// Something that a ball can touch. Its places have numbers from 0 to 1 along the walk.
pub(super) struct Site {
    pub shape: Shape,
    reach: Reach,
    /// Some of its places. No ball may hold one of them.
    marks: Vec<Vec3>,
    /// The number of the given piece, and for a corner that of the piece before it.
    pub piece: usize,
    /// At both ends of a piece.
    pub joints: [Joint; 2],
    /// The sites before and after it.
    pub beside: [usize; 2],
}

/// The largest ball inside the area that touches the border at a place.
#[derive(Clone, Copy)]
pub(super) struct Ball {
    pub centre: Vec3,
    pub radius: f64,
    /// The other site that it touches. None where it lies in an arc of its own size.
    pub partner: Option<usize>,
}

impl Site {
    /// A place and the direction into the area there.
    pub fn at(&self, u: f64) -> (Vec3, Vec3) {
        match &self.shape {
            Shape::Piece(segment) => {
                let t = parameter(segment, u);
                (segment.curve.point(t), left(way_at(segment, t).unwrap_or(Vec3::ZERO)))
            }
            Shape::Corner { at, from, turn } => {
                let (sin, cos) = (from + turn * u).sin_cos();
                (*at, Vec3::new(cos, sin, 0.0))
            }
        }
    }

    /// The place that lies nearest to a point, and its number.
    pub fn nearest(&self, p: Vec3) -> (Vec3, f64) {
        match &self.shape {
            Shape::Piece(segment) => {
                let t = segment.nearest(p);
                (segment.curve.point(t), (t - segment.start) / (segment.end - segment.start))
            }
            Shape::Corner { at, from, turn } => {
                let away = p - *at;
                let angle = (away.y.atan2(away.x) - from - turn / 2.0 + PI).rem_euclid(TAU) - PI + turn / 2.0;
                (*at, (angle / turn).clamp(0.0, 1.0))
            }
        }
    }

    /// The radius of the largest ball that touches this piece from inside, and to which end the piece bends more.
    fn bend(&self, u: f64) -> Option<(f64, Option<usize>)> {
        let Shape::Piece(segment) = &self.shape else { return None };
        match &segment.curve {
            Curve::Line { .. } => None,
            Curve::Circle { radius, .. } => (bend(segment, u) > 0.0).then_some((*radius, None)),
            _ => {
                let here = bend(segment, u);
                let end = usize::from(bend(segment, 1.0) > bend(segment, 0.0));
                (here > 0.0).then(|| (1.0 / here, Some(self.beside[end])))
            }
        }
    }
}

fn parameter(segment: &Segment, u: f64) -> f64 {
    if u >= 1.0 { segment.end } else { segment.start + (segment.end - segment.start) * u }
}

/// 1 divided by the radius with which a piece bends to the left of its walk.
fn bend(segment: &Segment, u: f64) -> f64 {
    let [_, way, second] = segment.curve.derivatives(parameter(segment, u));
    let speed = way.length();
    let bend = way.cross(second).z / (speed * speed * speed);
    if segment.end < segment.start { -bend } else { bend }
}

/// All sites of the borders of an area, which lies to their left.
pub(super) fn sites(borders: &[Vec<Segment>]) -> Result<Vec<Site>> {
    let mut found: Vec<Site> = Vec::new();
    let mut pieces = 0;
    for border in borders {
        let mut parts = Vec::new();
        for piece in border {
            for part in smooth_parts(piece) {
                parts.extend(evenly_bent(part).into_iter().map(|part| (pieces, part)));
            }
            pieces += 1;
        }
        let first = found.len();
        // A corner that points inwards stands after its piece.
        let mut places = Vec::new();
        let mut corners = Vec::new();
        let mut place = first;
        for (i, (_, part)) in parts.iter().enumerate() {
            let next = &parts[(i + 1) % parts.len()].1;
            let way = |segment, t| way_at(segment, t).ok_or_else(|| Error::refused("a curve stands still at its end"));
            let (before, after) = (way(part, part.end)?, way(next, next.start)?);
            let turn = before.cross(after).z.atan2(before.dot(after));
            if turn.abs() > PI - 1e-6 {
                return Err(Error::refused(
                    "two sides come straight back on each other, so the area has no middle there",
                ));
            }
            places.push(place);
            place += 1;
            let normal = left(before);
            corners.push(if turn.abs() <= SMOOTH {
                (Joint::Smooth, None)
            } else if turn > 0.0 {
                (Joint::Outer, None)
            } else {
                place += 1;
                (Joint::Inner(place - 1), Some((part.end_point(), normal.y.atan2(normal.x), turn)))
            });
        }
        let count = parts.len();
        for (i, (piece, segment)) in parts.into_iter().enumerate() {
            let (before, after) = ((i + count - 1) % count, (i + 1) % count);
            let joints = [corners[before].0, corners[i].0];
            let reach = Reach::of(&segment);
            let beside = [places[before], places[after]];
            let marks = (0..=MARKS).map(|i| segment.curve.point(parameter(&segment, f64::from(i) / f64::from(MARKS))));
            let marks = marks.collect();
            found.push(Site { shape: Shape::Piece(segment), reach, marks, piece, joints, beside });
            if let Some((at, from, turn)) = corners[i].1 {
                let shape = Shape::Corner { at, from, turn };
                let beside = [places[i], places[after]];
                found.push(Site {
                    shape,
                    reach: Reach::at(at),
                    marks: vec![at],
                    piece,
                    joints: [Joint::Smooth; 2],
                    beside,
                });
            }
        }
    }
    Ok(found)
}

/// Cuts a smooth curve where it bends most and least. By the theorem of Kneser no circle touches such a part from inside
/// in two places.
fn evenly_bent(segment: Segment) -> Vec<Segment> {
    let mut stops = vec![0.0];
    let across = segment.end - segment.start;
    match &segment.curve {
        Curve::Line { .. } => {}
        // Halves, so that the axis around a hole is seen from the same places on both of its sides.
        Curve::Circle { .. } => stops.extend((across.abs() > TAU - 1e-6).then_some(0.5)),
        curve => {
            match curve {
                Curve::Spline(spline) => {
                    let inner = spline.knots.iter().map(|t| (t - segment.start) / across);
                    stops.extend(inner.filter(|&u| u > 1e-9 && u < 1.0 - 1e-9));
                }
                _ => {
                    let quarter = PI / 2.0 / across.abs();
                    let first = (segment.start / (PI / 2.0) * across.signum()).ceil() * (PI / 2.0);
                    let first = (first - segment.start * across.signum()) / across.abs();
                    stops
                        .extend((0..5).map(|i| first + quarter * f64::from(i)).filter(|&u| u > 1e-9 && u < 1.0 - 1e-9));
                }
            }
            stops.sort_by(f64::total_cmp);
            stops.dedup_by(|a, b| *a - *b < 1e-9);
            stops.push(1.0);
            let spans: Vec<[f64; 2]> = stops.windows(2).map(|pair| [pair[0], pair[1]]).collect();
            stops.pop();
            if matches!(segment.curve, Curve::Spline(_)) {
                stops.extend(spans.into_iter().flat_map(|span| extremes(&segment, span)));
            }
            stops.sort_by(f64::total_cmp);
        }
    }
    stops.push(1.0);
    let at = |u| parameter(&segment, u);
    let part = |pair: &[f64]| {
        let (start, end) = (at(pair[0]), at(pair[1]));
        // Only its own piece of a spline, so that the nearest place is not looked for along all of it.
        let curve = match &segment.curve {
            Curve::Spline(spline) => Curve::Spline(Arc::new(spline.piece(start.min(end), start.max(end)))),
            curve => curve.clone(),
        };
        Segment { curve, start, end }
    };
    stops.windows(2).map(part).collect()
}

/// The places between two knots where a curve bends more, or less, than on both sides.
fn extremes(segment: &Segment, [low, high]: [f64; 2]) -> Vec<f64> {
    let parts = (1..LOOKS).map(|i| i as f64 / LOOKS as f64);
    let places: Vec<f64> = [0.0, BY_KNOT]
        .into_iter()
        .chain(parts)
        .chain([1.0 - BY_KNOT, 1.0])
        .map(|part| low + (high - low) * part)
        .collect();
    let looks: Vec<f64> = places.iter().map(|&u| bend(segment, u)).collect();
    let mut found = Vec::new();
    for i in 1..places.len() - 1 {
        let (before, after) = (looks[i] - looks[i - 1], looks[i + 1] - looks[i]);
        if before * after > 0.0 || (before == 0.0 && after == 0.0) {
            continue;
        }
        let sign = if before > after { 1.0 } else { -1.0 };
        let (mut a, mut b) = (places[i - 1], places[i + 1]);
        for _ in 0..100 {
            let (one, other) = (a + (b - a) / 3.0, b - (b - a) / 3.0);
            if one >= other {
                break;
            }
            if bend(segment, one) * sign < bend(segment, other) * sign { a = one } else { b = other }
        }
        found.push((a + b) / 2.0);
    }
    found.dedup_by(|a, b| *a - *b < 1e-9);
    found.retain(|u| u - low > 1e-9 && high - u > 1e-9);
    found
}

/// The largest ball inside of all sites that touches one of them at a place. No ball is larger than `most`.
pub(super) fn ball(sites: &[Site], site: usize, u: f64, most: f64) -> Ball {
    let own = &sites[site];
    let (at, normal) = own.at(u);
    // A ball that holds a place of another site is too large. A little more than the largest that holds none is enough.
    let mut guess = most;
    for (i, other) in sites.iter().enumerate() {
        if i == site || own.beside.contains(&i) {
            continue;
        }
        for mark in &other.marks {
            let to = *mark - at;
            let height = to.dot(normal);
            if height > 0.0 {
                guess = guess.min(to.dot(to) / (2.0 * height));
            }
        }
    }
    let found = smaller(sites, site, u, (guess * 1.001 + 1e-3).min(most));
    // Nothing met in a ball that was only guessed: then the guess was too small.
    if found.partner.is_none() && own.bend(u).is_none_or(|(radius, _)| found.radius < radius) {
        return smaller(sites, site, u, most);
    }
    found
}

/// The same with a ball that is known to be no larger than `most`.
fn smaller(sites: &[Site], site: usize, u: f64, most: f64) -> Ball {
    let own = &sites[site];
    let (at, normal) = own.at(u);
    let mut ball = Ball { centre: at + normal * most, radius: most, partner: None };
    if let Some((radius, partner)) = own.bend(u).filter(|bend| bend.0 < most) {
        ball = Ball { centre: at + normal * radius, radius, partner };
    }
    // The neighbours come last. A large ball reaches into them close to a joint, and a small one only just.
    let is_beside = |i: usize| own.beside.contains(&i);
    let order = (0..sites.len()).filter(|&i| !is_beside(i)).chain((0..sites.len()).filter(|&i| is_beside(i)));
    for i in order {
        let other = &sites[i];
        if i == site || other.reach.distance(ball.centre) >= ball.radius {
            continue;
        }
        let place = at + normal * ball.radius;
        if (place - other.nearest(place).0).length() < ball.radius - DEEP {
            ball = Ball { partner: Some(i), ..other.touched(at, normal, ball.radius) };
        }
    }
    // Where a side goes on into the next one, or ends in a corner that points inwards, the ball comes from one to the
    // other so gently that only the place where it touches says which of them it is.
    for _ in 0..2 {
        let Some(partner) = ball.partner else { break };
        let place = sites[partner].beyond(ball.centre);
        let end = if place < 0.0 {
            0
        } else if place > 1.0 {
            1
        } else {
            break;
        };
        let next = match (&sites[partner].shape, sites[partner].joints[end]) {
            (Shape::Corner { .. }, _) | (_, Joint::Smooth) => sites[partner].beside[end],
            (_, Joint::Inner(corner)) => corner,
            (_, Joint::Outer) => break,
        };
        let there = sites[next].beyond(ball.centre);
        if next == site || (end == 1 && there < 0.0) || (end == 0 && there > 1.0) {
            break;
        }
        ball = Ball { partner: Some(next), ..sites[next].touched(at, normal, ball.radius) };
    }
    ball
}

impl Site {
    /// The number of the place nearest to a point, below 0 or above 1 when that lies beyond the ends.
    fn beyond(&self, p: Vec3) -> f64 {
        let place = match &self.shape {
            Shape::Piece(_) => self.nearest(p).1,
            Shape::Corner { at, from, turn } => {
                let away = p - *at;
                let middle = from + turn / 2.0;
                let angle = (away.y.atan2(away.x) - middle + PI).rem_euclid(TAU) - PI + turn / 2.0;
                return angle / turn;
            }
        };
        if place > 0.0 && place < 1.0 {
            return place;
        }
        // At an end the point can lie straight beside it, or beyond.
        let end = if place <= 0.0 { 0.0 } else { 1.0 };
        let (at, normal) = self.at(end);
        let over = -left(normal).dot(p - at);
        let is_beyond = if end == 0.0 { over < 0.0 } else { over > 0.0 };
        if is_beyond { 3.0 * end - 1.0 } else { end }
    }

    /// The ball that touches a place and this site, no larger than `most`.
    fn touched(&self, at: Vec3, normal: Vec3, most: f64) -> Ball {
        let away = |radius: f64| {
            let centre = at + normal * radius;
            (centre - self.nearest(centre).0).length()
        };
        let ball = |radius: f64| Ball { centre: at + normal * radius, radius, partner: None };
        let is_right =
            |&radius: &f64| radius >= 0.0 && radius <= most && (away(radius) - radius).abs() <= 1e-12 * (1.0 + radius);
        // A place on the side itself, as a corner is on the side beside it, has a whole row of balls that touch both as
        // far as they go along the normal there. The formula gives any of them; only the search finds the largest.
        let on = away(0.0) <= NOISE;
        if let Some(radius) = self.between(at, normal).filter(|radius| !on && is_right(radius)) {
            return ball(radius);
        }
        // Close to a joint small balls touch both sides, as far as numbers can tell. The search must not stop there.
        let slack = if away(0.0) <= NEAR { NOISE } else { 0.0 };
        // The way to a side never falls faster than the radius rises, so there is one place where they are equal.
        let function = |radius: f64| {
            let centre = at + normal * radius;
            let to = centre - self.nearest(centre).0;
            let length = to.length();
            (length - radius + slack, if length > 0.0 { to.dot(normal) / length - 1.0 } else { -1.0 })
        };
        // None: the ball does not reach the site.
        ball(root(function, 0.0, most).unwrap_or(most))
    }

    /// The radius of the ball that touches a place and this site too, if the site went on in both directions.
    fn between(&self, at: Vec3, normal: Vec3) -> Option<f64> {
        let point = |p: Vec3| {
            let to = p - at;
            to.dot(to) / (2.0 * normal.dot(to))
        };
        match &self.shape {
            Shape::Corner { at, .. } => Some(point(*at)),
            Shape::Piece(segment) => match &segment.curve {
                Curve::Line { .. } => {
                    let (on, inwards) = self.at(0.0);
                    Some((at - on).dot(inwards) / (1.0 - normal.dot(inwards)))
                }
                Curve::Circle { frame, radius } => {
                    let away = at - frame.origin;
                    let square = away.dot(away) - radius * radius;
                    Some(if bend(segment, 0.0) > 0.0 {
                        -square / (2.0 * (away.dot(normal) + radius))
                    } else {
                        square / (2.0 * (radius - away.dot(normal)))
                    })
                }
                _ => None,
            },
        }
        .filter(|radius| radius.is_finite())
    }
}
