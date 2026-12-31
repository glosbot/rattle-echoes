// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The faces that a rolling plane leaves: strips of straight lines between two carriers.

use super::carrier::{Round, Shape};
use super::envelope::{Envelope, PLACE, between};
use super::roll::Strip;
use geom::{Curve, Frame, Segment, Spline, SplineSurface, Surface, patches};
use num::{Error, Result, Vec3};
use std::f64::consts::TAU;
use std::sync::Arc;

/// Places and angles that change by less than this do not change.
const STILL: f64 = 1e-9;
/// Corners this close together, in millimetres, are one.
pub(super) const ONE: f64 = 2.0 * PLACE;
/// Fitted curves lie this close to the true ones, in millimetres.
const FIT: f64 = 3e-8;

/// Where a strip touches one of its two carriers.
#[derive(Clone, Debug)]
pub(super) enum Track {
    /// Always in the same place.
    Still(Vec3),
    /// Along a bare circle or ellipse, between two parameters of `Round::point`.
    On(f64, f64),
    /// Along a curve on a ball or a tube.
    Free(Segment),
}

/// The surface of a strip, with u along it, and its two long borders. Without a surface it is only an edge.
pub(super) struct Made {
    pub surface: Option<Surface>,
    pub tracks: [Track; 2],
}

/// The exact surface of a strip where it is one: a cylinder, a cone, or straight lines between two circles. Otherwise a
/// spline surface through lines between two fitted curves.
pub(super) fn made(envelope: &Envelope, strip: &Strip) -> Result<Made> {
    let rounds = strip.pair.map(|i| envelope.carriers[i].round().filter(|round| round.tube == 0.0));
    let turns = [0, 1].map(|side| rounds[side].map(|round| turns(round, strip, side)));
    let still = |side: usize| {
        let place = strip.first[side];
        let carrier = &envelope.carriers[strip.pair[side]];
        // On a circle both ends may be one corner, although it goes a little to and fro
        let most = if turns[side].is_some() { ONE } else { STILL };
        let rests = (strip.last[side] - place).length() <= most
            && match &turns[side] {
                Some(turns) => {
                    let size = rounds[side].map_or(1.0, Round::largest);
                    turns.iter().all(|t| between(turns[0], *t).abs() * size <= most) && !strip.closed
                }
                None => {
                    let inner = &strip.path[1..strip.path.len() - 1];
                    inner.iter().all(|n| (carrier.place(*n) - place).length() < STILL)
                }
            };
        rests.then_some(Track::Still(place))
    };
    let still = [still(0), still(1)];
    if let [Some(a), Some(b)] = still {
        return Ok(Made { surface: None, tracks: [a, b] });
    }
    if let Some(made) = around(envelope, strip, &turns) {
        return Ok(made);
    }
    let on = |side: usize| turns[side].as_ref().map(|turns| Track::On(turns[0], turns[turns.len() - 1]));
    let piece =
        |side: usize, round: &Round| turns[side].as_ref().map(|turns| round.segment(turns[0], turns[turns.len() - 1]));
    let refused = |why: Error| Error { text: format!("a hull: {}", why.text), ..why };
    // Straight lines between places with one parameter on both circles, or to a tip
    let exact = match (&still, rounds) {
        ([Some(Track::Still(tip)), None], [_, Some(round)]) => {
            piece(1, round).map(|curve| Ok(patches::ruled_to_point(&curve, *tip)?.reversed_v()))
        }
        ([None, Some(Track::Still(tip))], [Some(round), _]) => {
            piece(0, round).map(|curve| patches::ruled_to_point(&curve, *tip))
        }
        ([None, None], [Some(one), Some(two)]) if run_together(&turns) => {
            piece(0, one).zip(piece(1, two)).map(|(one, two)| patches::ruled(&one, &two, patches::Pairing::Parameter))
        }
        _ => None,
    };
    if let Some(surface) = exact {
        let tracks = [0, 1].map(|side| still[side].clone().or_else(|| on(side)));
        let [Some(a), Some(b)] = tracks else { return Err(Error::broken("a hull: a strip without a border")) };
        return Ok(Made { surface: Some(Surface::Spline(Arc::new(surface.map_err(refused)?))), tracks: [a, b] });
    }
    let normals = Normals::new(envelope, strip)?;
    let free = |side: usize| -> Result<Spline> {
        let carrier = &envelope.carriers[strip.pair[side]];
        let place = |s: f64| {
            // Exactly where the neighbours begin
            let near = |end: f64| (s - end).abs() <= 1e-14 * normals.last;
            if !strip.closed && near(0.0) {
                return Ok(strip.first[side]);
            }
            if !strip.closed && near(normals.last) {
                return Ok(strip.last[side]);
            }
            Ok(carrier.place(normals.at(s)?))
        };
        let mut spline = Spline::along(normals.last, &[], FIT, &place).map_err(refused)?;
        // Where the place on a circle turns back it stands still. Without the last digits the surface has a normal there
        let last = spline.points.len() - 1;
        for (end, beside, next) in [(0, 1, 2), (last, last - 1, last - 2)] {
            let far = |i: usize| (spline.points[i] - spline.points[end]).length();
            if rounds[side].is_some() && far(beside) < (10.0 * FIT).min(0.01 * far(next)) {
                spline.points[beside] = spline.points[end];
            }
        }
        Ok(spline)
    };
    let surface = |curves: [&Spline; 2]| SplineSurface::through(&curves.map(Spline::clone), true, None, None);
    let segment = |spline: &Spline| {
        let (start, end) = spline.domain();
        Segment { curve: Curve::Spline(Arc::new(spline.clone())), start, end }
    };
    let track = |side: usize, spline: &Spline| on(side).unwrap_or_else(|| Track::Free(segment(spline)));
    let (surface, tracks) = match still {
        [Some(tip), None] => {
            let spline = free(1)?;
            let Track::Still(place) = tip else { return Err(Error::broken("a hull: a tip that moves")) };
            let surface = patches::ruled_to_point(&segment(&spline), place).map_err(refused)?.reversed_v();
            (surface, [tip, track(1, &spline)])
        }
        [None, Some(tip)] => {
            let spline = free(0)?;
            let Track::Still(place) = tip else { return Err(Error::broken("a hull: a tip that moves")) };
            (patches::ruled_to_point(&segment(&spline), place).map_err(refused)?, [track(0, &spline), tip])
        }
        _ => {
            let (one, two) = (free(0)?, free(1)?);
            let made = surface([&one, &two]).map_err(|why| Error::broken(format!("a hull: {why}")))?;
            (made, [track(0, &one), track(1, &two)])
        }
    };
    Ok(Made { surface: Some(Surface::Spline(Arc::new(surface))), tracks })
}

/// The parameters on a bare circle along a strip, without jumps.
pub(super) fn turns(round: &Round, strip: &Strip, side: usize) -> Vec<f64> {
    let last = strip.path.len() - 1;
    let end = |p: Vec3| {
        let local = round.frame.local(p);
        (local.y / round.radii[1]).atan2(local.x / round.radii[0])
    };
    let mut found: Vec<f64> = Vec::with_capacity(strip.path.len());
    for (i, n) in strip.path.iter().enumerate() {
        let t = match i {
            0 => end(strip.first[side]),
            _ if i == last => end(strip.last[side]),
            _ => round.angle(*n),
        };
        found.push(found.last().map_or(t, |before| before + between(*before, t)));
    }
    found
}

/// Whether two circles are touched at parameters that grow together, or one against the other.
fn run_together(turns: &[Option<Vec<f64>>; 2]) -> bool {
    let [Some(one), Some(two)] = turns else { return false };
    [1.0, -1.0].iter().any(|sign| {
        let gap = |i: usize| two[i] - sign * one[i];
        (0..one.len()).all(|i| (gap(i) - gap(0)).abs() < STILL)
    })
}

/// The cylinder or cone of a strip between carriers that are round about one axis.
fn around(envelope: &Envelope, strip: &Strip, turns: &[Option<Vec<f64>>; 2]) -> Option<Made> {
    let shapes = strip.pair.map(|i| &envelope.carriers[i].shape);
    let [from, to] = strip.pair.map(|i| envelope.carriers[i].centre());
    let round = shapes.iter().find_map(|shape| if let Shape::Round(round) = shape { Some(round) } else { None });
    let axis = match round {
        Some(round) if (to - from).dot(round.frame.z) < 0.0 => -round.frame.z,
        Some(round) => round.frame.z,
        None => (to - from).unit()?,
    };
    let fits = |shape: &Shape| match shape {
        Shape::Round(own) => own.is_circle() && own.frame.z.cross(axis).length() < 1e-12,
        _ => true,
    };
    if !shapes.iter().all(|shape| fits(shape)) || (to - from).cross(axis).length() > STILL {
        return None;
    }
    let frame = Frame::around(from, axis)?;
    // Distance from the axis and height, for both sides
    let at = |p: Vec3| {
        let local = frame.local(p);
        (local.x.hypot(local.y), local.z)
    };
    let places = strip.pair.map(|i| at(envelope.carriers[i].place(strip.path[strip.path.len() / 2])));
    let [(a, low), (b, high)] = places;
    if (high - low).abs() < STILL {
        return None;
    }
    let level = |height: f64| Frame { origin: frame.origin + frame.z * height, ..frame };
    let surface = if (a - b).abs() < STILL {
        Surface::Cylinder { frame, radius: a.max(b) }
    } else {
        let (radius, base) = if a > b { (a, low) } else { (b, high) };
        Surface::Cone { frame: level(base), radius, half_angle: ((b - a) / (high - low)).atan() }
    };
    let last = strip.path.len() - 1;
    let track = |side: usize| {
        let (radius, height) = places[side];
        if radius < STILL {
            return Track::Still(strip.first[side]);
        }
        if let Some(turns) = &turns[side] {
            return Track::On(turns[0], turns[last]);
        }
        let mut angles: Vec<f64> = Vec::new();
        for (i, n) in strip.path.iter().enumerate() {
            let p = match i {
                0 => strip.first[side],
                _ if i == last => strip.last[side],
                _ => envelope.carriers[strip.pair[side]].place(*n),
            };
            let local = frame.local(p);
            let t = local.y.atan2(local.x);
            angles.push(angles.last().map_or(t, |before| before + between(*before, t)));
        }
        let end = if strip.closed { angles[0] + TAU * (angles[last] - angles[0]).signum() } else { angles[last] };
        Track::Free(Segment { curve: Curve::Circle { frame: level(height), radius }, start: angles[0], end })
    };
    Some(Made { surface: Some(surface), tracks: [track(0), track(1)] })
}

/// The normals along a strip as a smooth function.
struct Normals<'a> {
    envelope: &'a Envelope,
    pair: [usize; 2],
    guess: Spline,
    last: f64,
}

impl<'a> Normals<'a> {
    fn new(envelope: &'a Envelope, strip: &Strip) -> Result<Normals<'a>> {
        // Far enough apart for a smooth curve through them, and the ends as they are
        let mut path: Vec<Vec3> = vec![strip.path[0]];
        let end = strip.path[strip.path.len() - 1];
        let whole: f64 = strip.path.windows(2).map(|pair| (pair[1] - pair[0]).length()).sum();
        let least = (whole / 12.0).min(0.02);
        for n in &strip.path[1..strip.path.len() - 1] {
            // Beside the axis of a circle little steps count as well
            let far = |other: Vec3| (*n - other).length() >= least || envelope.turn(strip.pair, *n, other) > 0.1;
            if far(path[path.len() - 1]) && far(end) {
                path.push(*n);
            }
        }
        let guess = if strip.closed {
            Spline::through_closed(&path)
        } else {
            path.push(end);
            Spline::through(&path, None, None)
        };
        let guess = guess.map_err(|why| Error::broken(format!("a hull: {why}")))?;
        let (from, to) = guess.domain();
        Ok(Normals { envelope, pair: strip.pair, guess, last: to - from })
    }

    fn at(&self, s: f64) -> Result<Vec3> {
        let start = self.guess.domain().0;
        let n = self.guess.point(start + s).unit();
        let n = n.and_then(|n| self.envelope.level(n, self.pair));
        n.ok_or_else(|| Error::broken("a hull: a strip that loses its carriers"))
    }
}
