// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Curves on the flat map of a surface (PCURVE): how an edge lies in the parameters u and v of its face.

use super::curve::{self, CLOSE, Whole};
use super::extra::Trace;
use super::surface::{Ground, Way, surface};
use super::text::{Part, Record};
use super::unit::Units;
use super::{Reader, extra::Spot};
use crate::Error;
use geom::{Curve, Segment, Spline, Surface};
use num::Vec3;
use std::f64::consts::{FRAC_1_SQRT_2, FRAC_PI_2, TAU};
use std::sync::Arc;

/// So many steps along an edge tell how often it runs around its surface.
const STEPS: usize = 12;
/// Where a surface shrinks to a point, u or v has no meaning there: a step of 1 along it is shorter than this, in
/// millimetres.
const POINT: f64 = 1e-6;
/// Two curves on one map this close are the same, as a part of the way around the surface.
const ON: f64 = 1e-3;

/// The curves on surfaces that a record of an edge names, each with the record of its surface.
pub fn named(reader: &mut Reader, record: &Record) -> Result<Vec<(u64, u64)>, Error> {
    const ON: [&str; 4] = ["SURFACE_CURVE", "SEAM_CURVE", "INTERSECTION_CURVE", "BOUNDED_SURFACE_CURVE"];
    let Some(part) = ON.iter().find_map(|kind| record.part(kind)) else { return Ok(Vec::new()) };
    let at = if record.parts.len() == 1 { 2 } else { 1 };
    let mut result = Vec::new();
    for id in part.references(at)? {
        let one = reader.record(id)?;
        // A surface may stand here, too, when nobody has worked out the curve on it
        if let Some(own) = one.part("PCURVE") {
            let at = if one.parts.len() == 1 { 1 } else { 0 };
            result.push((id, own.reference(at)?));
        }
    }
    Ok(result)
}

/// The flat curve of a PCURVE, in the parameters of the file.
fn drawing(reader: &mut Reader, id: u64, units: &Units, depth: usize) -> Result<(Whole, u64), Error> {
    let record = reader.record(id)?;
    let part = record.part("PCURVE").unwrap_or(&record.parts[0]);
    let at = if record.parts.len() == 1 { 1 } else { 0 };
    let ground = part.reference(at)?;
    let own = drawn(reader, part, at + 1)?;
    let was = std::mem::replace(&mut reader.flat, true);
    let found = curve::whole(reader, own, &units.flat(), depth + 1);
    reader.flat = was;
    Ok((found?, ground))
}

/// The record of the curve in a DEFINITIONAL_REPRESENTATION.
fn drawn(reader: &mut Reader, part: &Part, at: usize) -> Result<u64, Error> {
    let shown = reader.record(part.reference(at)?)?;
    let own = shown.part("REPRESENTATION").unwrap_or(&shown.parts[0]);
    let list = own.references(if shown.parts.len() == 1 { 1 } else { usize::from(own.count() > 2) })?;
    list.first().copied().ok_or_else(|| own.error("there is no curve here"))
}

/// A curve that stands for itself and is only drawn on its surface, as a curve in space.
pub fn alone(reader: &mut Reader, id: u64, units: &Units, depth: usize) -> Result<Curve, Error> {
    let record = reader.record(id)?;
    let part = record.part("PCURVE").unwrap_or(&record.parts[0]);
    let at = if record.parts.len() == 1 { 1 } else { 0 };
    let own = drawn(reader, part, at + 1)?;
    let ground = surface(reader, part.reference(at)?, units, &[], depth + 1)?;
    let was = std::mem::replace(&mut reader.flat, true);
    let pieces = curve::alone(reader, own, &units.flat(), depth + 1);
    reader.flat = was;
    let mut in_space = Vec::new();
    for piece in pieces? {
        let path = laid(&ground, &piece).ok_or_else(|| part.error("the map of this surface is not known here"))?;
        in_space.push(ground.surface.drawn(&path, CLOSE).map_err(|error| part.error(error.text))?);
    }
    if let [one] = &in_space[..] {
        return Ok(one.curve.clone());
    }
    let joined = Spline::joined(&in_space, 0.01).map_err(|error| part.error(error.text))?;
    Ok(Curve::Spline(Arc::new(joined)))
}

/// An edge that is only drawn on its surface, from one point in space to another.
pub fn edge(reader: &mut Reader, id: u64, units: &Units, [a, b]: [Vec3; 2], forward: bool) -> Result<Segment, Error> {
    let (whole, record) = drawing(reader, id, units, 0)?;
    let ground = surface(reader, record, units, &[a, b], 1)?;
    let wrong = |reader: &Reader, text: &str| reader.file.error(id, text);
    let closed = around(&ground);
    // Each end may lie on any copy of the map. Those on the curve count, and of these the shortest way
    let ends = [a, b].map(|p| {
        let foot = ground.surface.nearest(p);
        copies(&ground, closed, [foot.u, foot.v], &whole)
    });
    let mut best: Option<(f64, Segment)> = None;
    for &from in &ends[0] {
        for &to in &ends[1] {
            let is_round = (from - to).length() < 1e-12;
            let Ok(path) = whole.between(from, to, forward, is_round) else { continue };
            let size = path.length();
            let ends_right = (path.start_point() - from).length() + (path.end_point() - to).length() < 1e-3 * size;
            if ends_right && size > 1e-12 && best.as_ref().is_none_or(|(least, _)| size < *least) {
                best = Some((size, path));
            }
        }
    }
    let Some((_, path)) = best else {
        return Err(wrong(reader, "this edge does not run along its curve on the surface"));
    };
    let path = laid(&ground, &path).ok_or_else(|| wrong(reader, "the map of this surface is not known here"))?;
    ground.surface.drawn(&path, CLOSE).map_err(|error| wrong(reader, &error.text))
}

/// After how much u and v of a surface come back, in its parameters here.
fn around(ground: &Ground) -> [Option<f64>; 2] {
    let domain = |(low, high): (f64, f64), closed: bool| closed.then_some(high - low);
    match &ground.surface {
        Surface::Plane { .. } => [None; 2],
        Surface::Cylinder { .. } | Surface::Cone { .. } | Surface::Sphere { .. } => [Some(TAU), None],
        Surface::Torus { .. } => [Some(TAU); 2],
        Surface::Spline(spline) => {
            [domain(spline.domain_u(), spline.is_closed_u()), domain(spline.domain_v(), spline.is_closed_v())]
        }
    }
}

/// The places of a point on the map of the file that lie on a curve there, or the one nearest to it.
fn copies(ground: &Ground, closed: [Option<f64>; 2], at: [f64; 2], whole: &Whole) -> Vec<Vec3> {
    let Some(ways) = ground.ways else { return Vec::new() };
    let shifts = |turn: Option<f64>| if turn.is_some() { -3..=3 } else { 0..=0 };
    let mut found: Vec<(f64, Vec3)> = Vec::new();
    for i in shifts(closed[0]) {
        for j in shifts(closed[1]) {
            let moved = |k: usize, i: i32| ways[k].back(at[k] + f64::from(i) * closed[k].unwrap_or(0.0));
            let p = Vec3::new(moved(0, i), moved(1, j), 0.0);
            found.push(((whole.point(whole.nearest(p)) - p).length(), p));
        }
    }
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    let least = found.first().map_or(0.0, |one| one.0);
    let room = closed.iter().zip(ways).filter_map(|(turn, way)| turn.map(|turn| way.back_by(turn)));
    let room = ON * room.fold(f64::INFINITY, f64::min);
    found.into_iter().filter(|one| one.0 <= least + room.min(1e9)).map(|one| one.1).collect()
}

/// A flat curve of the file in the parameters of the surface here. `None` where these are not known.
fn laid(ground: &Ground, path: &Segment) -> Option<Segment> {
    let ways = ground.ways?;
    let put = |p: Vec3| Vec3::new(ways[0].at(p.x), ways[1].at(p.y), 0.0);
    let (from, to) = (path.start_point(), path.end_point());
    let line = |from: Vec3, to: Vec3| {
        let direction = (to - from).unit()?;
        let end = (to - from).length();
        Some(Segment { curve: Curve::Line { origin: from, direction }, start: 0.0, end })
    };
    let is_even = |k: usize| matches!(ways[k], Way::Even { .. });
    let is_line = matches!(path.curve, Curve::Line { .. });
    let stays = |a: f64, b: f64| (a - b).abs() < 1e-14 * (1.0 + a.abs());
    if is_line && (is_even(0) && is_even(1) || stays(from.x, to.x) || stays(from.y, to.y)) {
        return line(put(from), put(to));
    }
    let spline = path.to_spline();
    let (first, last) = spline.domain();
    if is_even(0) && is_even(1) {
        let points = spline.points.iter().map(|p| put(*p)).collect();
        return Some(Segment { curve: Curve::Spline(Arc::new(Spline { points, ..spline })), start: first, end: last });
    }
    // At the quarters of a turn the new curve has a small bend
    let mut stops: Vec<f64> =
        spline.knots.iter().map(|t| t - first).filter(|t| *t > 0.0 && *t < last - first).collect();
    stops.dedup();
    let place = |t: f64| Ok(put(spline.point(first + t)));
    let moved = Spline::along(last - first, &stops, 1e-7, &place).ok()?;
    let (start, end) = moved.domain();
    Some(Segment { curve: Curve::Spline(Arc::new(moved)), start, end })
}

/// How an edge that is known in space lies on the map of its face.
pub fn trace(
    reader: &mut Reader,
    id: u64,
    units: &Units,
    ground: &Ground,
    edge: &Segment,
    spot: Spot,
) -> Result<Trace, Error> {
    let (whole, _) = drawing(reader, id, units, 0)?;
    let missing = || reader.file.error(id, "how this curve lies in the parameters of its surface is not known");
    let ways = ground.ways.ok_or_else(missing)?;
    let closed = around(ground);
    // The way of the edge over the map, without jumps where the surface comes back to its beginning
    let mut places: Vec<[f64; 2]> = Vec::with_capacity(STEPS + 1);
    let mut lost = [[false; 2]; STEPS + 1];
    for (i, lost) in lost.iter_mut().enumerate() {
        let t = edge.start + (edge.end - edge.start) * i as f64 / STEPS as f64;
        let foot = ground.surface.nearest(edge.curve.point(t));
        let mut at = [foot.u, foot.v];
        let on = ground.surface.derivatives(foot.u, foot.v);
        *lost = [on.u.length() < POINT, on.v.length() < POINT];
        for k in 0..2 {
            if let (Some(turn), Some(last)) = (closed[k], places.last()) {
                at[k] += ((last[k] - at[k]) / turn).round() * turn;
            }
        }
        places.push(at);
    }
    for (end, beside) in [(0, 1), (STEPS, STEPS - 1)] {
        for k in 0..2 {
            if lost[end][k] {
                places[end][k] = places[beside][k];
            }
        }
    }
    let on_file =
        |at: [f64; 2], shift: [f64; 2]| Vec3::new(ways[0].back(at[0] + shift[0]), ways[1].back(at[1] + shift[1]), 0.0);
    let shifts = |turn: Option<f64>| if turn.is_some() { -3..=3 } else { 0..=0 };
    let far = |shift: [f64; 2]| {
        let one = |at: &[f64; 2]| {
            let p = on_file(*at, shift);
            (whole.point(whole.nearest(p)) - p).length()
        };
        places.iter().skip(1).step_by(2).map(one).fold(0.0, f64::max)
    };
    let mut best: Option<(f64, [f64; 2])> = None;
    for i in shifts(closed[0]) {
        for j in shifts(closed[1]) {
            let shift = [f64::from(i) * closed[0].unwrap_or(0.0), f64::from(j) * closed[1].unwrap_or(0.0)];
            // On a seam two copies fit, and the first PCURVE is not known to be the left one: the nearer to 0 counts
            let off = far(shift) + 1e-9 * (shift[0].abs() + shift[1].abs());
            if best.is_none_or(|(least, _)| off < least) {
                best = Some((off, shift));
            }
        }
    }
    let shift = best.map_or([0.0; 2], |(_, shift)| shift);
    let (from, to) = (on_file(places[0], shift), on_file(places[STEPS], shift));
    // Which way the flat curve runs beside the edge
    let middle = on_file(places[STEPS / 2], shift);
    let is_round = (from - to).length() < 1e-9 * (1.0 + from.length());
    let near = |path: &Segment| {
        (0..=8)
            .map(|i| {
                let t = path.start + (path.end - path.start) * f64::from(i) / 8.0;
                (path.curve.point(t) - middle).length()
            })
            .fold(f64::INFINITY, f64::min)
    };
    let tried = [true, false].map(|forward| whole.between(from, to, forward, is_round).ok());
    let path = match tried {
        [Some(a), Some(b)] if !is_round => {
            if near(&b) < near(&a) {
                b
            } else {
                a
            }
        }
        [Some(a), Some(b)] => {
            let first = on_file(places[1], shift);
            let along = |path: &Segment| {
                let t = path.start + (path.end - path.start) / STEPS as f64;
                (path.curve.point(t) - first).length()
            };
            if along(&b) < along(&a) { b } else { a }
        }
        [one, other] => {
            let found = one.or(other);
            found.ok_or_else(|| reader.file.error(id, "this curve on a surface does not run beside its edge"))?
        }
    };
    let path = laid(ground, &path).ok_or_else(missing)?;
    let off = |i: usize| {
        let at = path.curve.point(path.start + (path.end - path.start) * i as f64 / STEPS as f64);
        let p = ground.surface.point(at.x, at.y);
        (p - edge.curve.point(edge.nearest(p))).length()
    };
    let gap = (0..=STEPS).map(off).fold(0.0, f64::max);
    Ok(Trace { spot, edge: 0, path, gap })
}

impl Way {
    /// The parameter of the file for one here.
    pub fn back(&self, at: f64) -> f64 {
        match self {
            Way::Even { shift, scale } => (at - shift) / scale,
            Way::Quarters { shift, scale } => {
                let quarter = (at / FRAC_PI_2).floor();
                let part = at / FRAC_PI_2 - quarter;
                // The angle for which the two sines of `at` have this ratio
                let half = (part * FRAC_1_SQRT_2).atan2(1.0 - part + part * FRAC_1_SQRT_2);
                (quarter * FRAC_PI_2 + 2.0 * half - shift) / scale
            }
        }
    }

    /// The same for a whole number of turns.
    fn back_by(&self, turn: f64) -> f64 {
        match self {
            Way::Even { scale, .. } | Way::Quarters { scale, .. } => (turn / scale).abs(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn angles_of_a_turn_come_back() {
        // The point of the spline at the new parameter lies at the angle
        let circle = super::super::spline::ellipse(&geom::Frame::WORLD, 1.0, 1.0);
        for scale in [1.0, TAU / 360.0] {
            let way = Way::Quarters { shift: 0.0, scale };
            for i in 0..100 {
                let angle = 0.001 + TAU * f64::from(i) / 100.0;
                let p = circle.point(way.at(angle / scale));
                assert!((p - Vec3::new(angle.cos(), angle.sin(), 0.0)).length() < 1e-14, "{angle}");
                assert!((way.back(way.at(angle / scale)) * scale - angle).abs() < 1e-14, "{angle}");
            }
        }
    }
}
