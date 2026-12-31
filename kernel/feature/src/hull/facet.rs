// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The flat sides of a hull: planes that rest on three places, on a circle, or on an edge and a place.

use super::carrier::Carrier;
use super::envelope::{Envelope, PLACE};
use area2d::BRIDGE;
use geom::{Curve, Frame, Segment};
use num::{Error, Result, Vec2, Vec3};

/// A flat side with its border, counter-clockwise seen from outside.
#[derive(Clone, Debug)]
pub(super) struct Facet {
    pub normal: Vec3,
    /// The carriers that touch it.
    pub ties: Vec<usize>,
    pub sides: Vec<Side>,
}

/// A piece of the border of a flat side.
#[derive(Clone, Copy, Debug)]
pub(super) enum Side {
    /// A straight line. `done` is set when it is known what lies behind it.
    Line { from: Vec3, to: Vec3, done: bool },
    /// A piece of a circle or an ellipse on which the side rests, between two parameters of `Round::point`.
    Arc { carrier: usize, from: f64, to: f64 },
}

/// The flat side with a normal, between the places where the carriers touch it. `None` when these make no area.
pub(super) fn facet(envelope: &Envelope, normal: Vec3, ties: &[usize]) -> Result<Option<Facet>> {
    let rests = |i: usize| envelope.carriers[i].round().filter(|round| round.is_flat_on(normal));
    let mut places: Vec<Vec3> = Vec::new();
    for &i in ties.iter().filter(|i| rests(**i).is_none()) {
        let place = envelope.carriers[i].place(normal);
        if places.iter().all(|known| (*known - place).length() > PLACE) {
            places.push(place);
        }
    }
    let round: Vec<usize> = ties.iter().copied().filter(|i| rests(*i).is_some()).collect();
    if round.is_empty() && lie_in_line(&places) {
        return Ok(None);
    }
    let origin = places.first().copied().or_else(|| Some(envelope.carriers[*round.first()?].place(normal)));
    let frame = origin.and_then(|origin| Frame::around(origin, normal));
    let frame = frame.ok_or_else(|| Error::broken("a hull: a flat side without a plane"))?;
    let flat = |p: Vec3| Vec3 { z: 0.0, ..frame.local(p) };
    let mut curves = Vec::new();
    for &i in &round {
        curves.push((i as u32, laid(&envelope.carriers[i], &frame, normal)?));
    }
    let points: Vec<Vec2> = places.iter().map(|p| flat(*p)).map(|p| Vec2::new(p.x, p.y)).collect();
    let border = area2d::hull(&curves, &points)?;
    // A corner is one of the places, or lies on a curve
    let corner = |p: Vec3| {
        let there = frame.point(p);
        let known = places.iter().copied().find(|place| (*place - there).length() <= PLACE);
        known.unwrap_or(there)
    };
    let mut sides = Vec::new();
    for (number, piece) in border {
        if number == BRIDGE {
            let (from, to) = (corner(piece.start_point()), corner(piece.end_point()));
            sides.push(Side::Line { from, to, done: false });
        } else {
            let carrier = number as usize;
            let round = envelope.carriers[carrier].round();
            let round = round.ok_or_else(|| Error::broken("a hull: a bent border that rests on nothing"))?;
            let less = round.curve().1;
            sides.push(Side::Arc { carrier, from: piece.start + less, to: piece.end + less });
        }
    }
    Ok(Some(Facet { normal, ties: ties.to_vec(), sides }))
}

/// A circle or an ellipse in the plane of a flat side, with the parameters that it has in space.
fn laid(carrier: &Carrier, frame: &Frame, normal: Vec3) -> Result<Segment> {
    let round = carrier.round().ok_or_else(|| Error::broken("a hull: no curve"))?;
    let (from, width) = round.range.filter(|_| carrier.limited).unwrap_or((0.0, std::f64::consts::TAU));
    let mut piece = round.segment(from, from + width);
    let level = |place: &Frame| {
        let origin = Vec3 { z: 0.0, ..frame.local(place.origin + normal * round.tube) };
        let way = |v: Vec3| Vec3::new(v.dot(frame.x), v.dot(frame.y), 0.0);
        let up = if place.z.dot(normal) > 0.0 { Vec3::Z } else { -Vec3::Z };
        Frame::new(origin, up, way(place.x)).ok_or_else(|| Error::broken("a hull: a curve that does not lie flat"))
    };
    match &mut piece.curve {
        Curve::Circle { frame, .. } | Curve::Ellipse { frame, .. } => *frame = level(frame)?,
        _ => return Err(Error::broken("a hull: a curve that is no circle")),
    }
    Ok(piece)
}

/// Whether places make no triangle: there are fewer than three, or all lie on one line.
fn lie_in_line(places: &[Vec3]) -> bool {
    let Some(first) = places.first() else { return true };
    let far = places.iter().copied().max_by(|a, b| (*a - *first).length().total_cmp(&(*b - *first).length()));
    let Some(way) = far.and_then(|far| (far - *first).unit()) else { return true };
    places.iter().all(|p| (*p - *first).cross(way).length() <= PLACE)
}

impl Facet {
    /// The number of the straight side between two places, walked from the first to the second.
    pub fn line(&self, start: Vec3, end: Vec3) -> Option<usize> {
        // A place of a ball or a circle moves fast with the normal
        let near = |a: Vec3, b: Vec3| (a - b).length() <= 10.0 * PLACE;
        self.sides.iter().position(|side| {
            if let Side::Line { from, to, .. } = side { near(*from, start) && near(*to, end) } else { false }
        })
    }
}
