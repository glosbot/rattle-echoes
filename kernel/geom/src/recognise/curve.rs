// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Which line, circle or ellipse a spline curve is.

use super::bound::{Local, Poly, beside_curve, farthest, never_below};
use super::{EXACT, Known, LARGEST, check, limits, round, settle};
use crate::spline::net::Piece;
use crate::{Curve, Frame, Segment, Spline};
use num::{Result, Vec3};
use std::f64::consts::TAU;
use std::sync::Arc;

/// Places that are looked at on each step between two knots, and altogether.
const PLACES: usize = 9;
const ALL: usize = 400;

/// The piece of a line, a circle or an ellipse that a piece of a spline is within a distance, walked the same way. `None`
/// when it is none of them. What is no spline comes back as it is.
///
/// - Its ends are the places of the shape nearest to the old ones, so they move by the gap at most. A closed spline that runs
///   once around becomes a whole turn.
/// - The parameter is another one: the length on a line, the angle on a circle.
/// - A spline that turns back on its way is none of them, although its points all lie on one, and neither is one that is
///   smaller than the distance.
///
/// Refused: a distance that is not above 0, and a spline that is none.
pub fn curve(segment: &Segment, within: f64) -> Result<Option<Known<Segment>>> {
    check(within)?;
    let Curve::Spline(spline) = &segment.curve else {
        return Ok(Some(Known { shape: segment.clone(), gap: 0.0 }));
    };
    spline.check().map_err(num::Error::refused)?;
    let (from, to) = (segment.start.min(segment.end), segment.start.max(segment.end));
    if !(from < to) {
        return Err(num::Error::refused("a piece of a curve without a length"));
    }
    let own: Arc<Spline> =
        if (from, to) == spline.domain() { spline.clone() } else { Arc::new(spline.piece(from, to)) };
    let found = rising(&own, within);
    if segment.start <= segment.end {
        return Ok(found);
    }
    Ok(found.map(|known| Known { shape: known.shape.reversed(), ..known }))
}

fn rising(spline: &Spline, within: f64) -> Option<Known<Segment>> {
    let pieces = spline.pieces();
    let step = (pieces.len() * PLACES).div_ceil(ALL).max(1);
    let mut places = Vec::new();
    for (number, piece) in pieces.iter().enumerate() {
        let [from, to, ..] = piece.window;
        let own = (0..PLACES).filter(|k| (number * PLACES + k).is_multiple_of(step));
        places.extend(own.map(|k| spline.point(from + (to - from) * k as f64 / PLACES as f64)));
    }
    places.push(spline.point(spline.domain().1));
    let middle = round::middle(&places);
    let size = places.iter().map(|p| (*p - middle).length()).fold(0.0, f64::max);
    if !(size > within) {
        return None;
    }
    let guesses = [lines(&places), circles(&places, spline), ellipses(&places, spline)];
    for within in limits(within) {
        for (curve, _) in guesses.iter().flatten().filter(|(_, far)| *far <= within) {
            if let Some(known) = shown(spline, &pieces, curve, within) {
                return Some(known);
            }
        }
    }
    None
}

type Guess = (Curve, f64);

fn lines(places: &[Vec3]) -> Vec<Guess> {
    let (first, last) = (places[0], places[places.len() - 1]);
    let middle = round::middle(places);
    let main = round::axes(places.iter().map(|p| *p - middle))[2];
    let main = if main.dot(last - first) < 0.0 { -main } else { main };
    // First the line that keeps both ends
    let both = [(last - first).unit().map(|way| (first, way)), Some((middle, main))];
    let line = |(origin, direction): (Vec3, Vec3)| {
        let far = places.iter().map(|p| (*p - origin).cross(direction).length()).fold(0.0, f64::max);
        (Curve::Line { origin, direction }, far)
    };
    both.into_iter().flatten().map(line).collect()
}

fn circles(places: &[Vec3], spline: &Spline) -> Vec<Guess> {
    let through = [0, places.len() / 3, places.len() * 2 / 3].map(|i| places[i]);
    let one = Curve::circle_through(through).ok();
    let other = round::circle(places).map(|(frame, radius)| Curve::Circle { frame, radius });
    let small = |curve: &Curve| matches!(curve, Curve::Circle { radius, .. } if *radius < LARGEST);
    let settled = |curve: Curve| settle::curve(curve, places);
    let guesses = [one, other].into_iter().flatten().filter(small).map(settled);
    guesses.filter(|(curve, _)| small(curve)).map(|(curve, far)| (begun(curve, spline), far)).collect()
}

fn ellipses(places: &[Vec3], spline: &Spline) -> Vec<Guess> {
    let mut found: Vec<(Frame, f64, f64)> = round::ellipse(places).into_iter().collect();
    if spline.degree == 2 {
        // The first and the longest piece name their conic themselves
        for Piece { net, .. } in spline.pieces().into_iter().take(1) {
            let k = net[1].w * net[1].w / (net[0].w * net[2].w);
            found.extend(round::of_three([net[0], net[1], net[2]].map(|q| q.point()), k));
        }
    }
    let small = |(_, major, minor): &(Frame, f64, f64)| *major < LARGEST && *minor > 1e-9 * major;
    let settled =
        |(frame, major, minor): (Frame, f64, f64)| settle::curve(Curve::Ellipse { frame, major, minor }, places);
    found.into_iter().filter(small).map(settled).map(|(curve, far)| (begun(curve, spline), far)).collect()
}

/// The same curve, turned over where the spline runs the other way around, and a circle with its angle 0 where the spline
/// begins.
fn begun(curve: Curve, spline: &Spline) -> Curve {
    let (first, last) = spline.domain();
    let (Curve::Circle { frame, .. } | Curve::Ellipse { frame, .. }) = &curve else { return curve };
    let way: f64 = (0..32)
        .map(|k| {
            let [p, d, _] = spline.derivatives(first + (last - first) * (k as f64 + 0.5) / 32.0);
            let (arm, d) = (frame.local(p), Vec3::new(d.dot(frame.x), d.dot(frame.y), 0.0));
            let turn = arm.x * d.y - arm.y * d.x;
            turn.signum()
        })
        .sum();
    let turned = |frame: &Frame| if way < 0.0 { Frame { y: -frame.y, z: -frame.z, ..*frame } } else { *frame };
    match &curve {
        Curve::Circle { frame, radius } => {
            let frame = turned(frame);
            let start = frame.local(spline.point(first));
            let x = frame.x * start.x + frame.y * start.y;
            Curve::Circle { frame: Frame::new(frame.origin, frame.z, x).unwrap_or(frame), radius: *radius }
        }
        Curve::Ellipse { frame, major, minor } => Curve::Ellipse { frame: turned(frame), major: *major, minor: *minor },
        _ => curve,
    }
}

/// The piece of the curve, once it is shown that the spline stays beside it and never turns back.
fn shown(spline: &Spline, pieces: &[Piece], curve: &Curve, within: f64) -> Option<Known<Segment>> {
    let at = |p: Vec3| (curve.point(curve.nearest(p)) - p).length();
    let gap = farthest(pieces.to_vec(), within, &|piece| beside_curve(curve, piece), &at)?;
    let onwards = |piece: &Piece| -> Poly {
        match curve {
            Curve::Line { origin, direction } => {
                let frame = Frame::around(*origin, *direction).unwrap_or(Frame::WORLD);
                let Local { z, w, .. } = Local::new(piece, &frame);
                z.slope().times(&w).plus(&z.times(&w.slope()), -1.0)
            }
            Curve::Circle { frame, .. } | Curve::Ellipse { frame, .. } => {
                let Local { x, y, .. } = Local::new(piece, frame);
                x.times(&y.slope()).plus(&y.times(&x.slope()), -1.0)
            }
            Curve::Spline(_) => Local::new(piece, &Frame::WORLD).w,
        }
    };
    if !never_below(pieces.to_vec(), &onwards) {
        return None;
    }
    let (first, last) = spline.domain();
    let ends = [spline.point(first), spline.point(last)];
    let start = curve.nearest(ends[0]);
    let end = match curve {
        Curve::Line { .. } => curve.nearest(ends[1]),
        _ => {
            // How far around, summed up over steps that are each less than half a turn
            let (mut angle, mut before) = (0.0, start);
            for piece in pieces {
                let [from, to, ..] = piece.window;
                for k in 1..=PLACES {
                    let there = curve.nearest(spline.point(from + (to - from) * k as f64 / PLACES as f64));
                    angle += (there - before + TAU / 2.0).rem_euclid(TAU) - TAU / 2.0;
                    before = there;
                }
            }
            let turns = (angle / TAU).round();
            let closed = (ends[0] - ends[1]).length() <= EXACT.max(2.0 * gap) && turns >= 1.0;
            start + if closed && (angle - turns * TAU).abs() < 1e-3 { turns * TAU } else { angle }
        }
    };
    let shape = Segment { curve: curve.clone(), start, end };
    (shape.start < shape.end).then_some(Known { shape, gap })
}
