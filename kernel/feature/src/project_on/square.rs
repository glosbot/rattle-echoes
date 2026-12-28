// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Square to the faces.

use super::{ONE, stands, unbroken, unfollowed};
use body::{Look, Piece, Trimmed, by_parameter};
use geom::{Curve, Frame, Segment, SplineSurface, Surface};
use num::{Error, Matrix, Result, Vec3};

/// So many places of a curve are looked at to find where its feet are on a spline surface.
const LOOKS: usize = 64;
/// A way shorter than this, in millimetres, is only rounding and leads nowhere.
const NO_WAY: f64 = 1e-9;
/// The cosine between a way to a spline surface and the surface, below which the way is square to it.
const SQUARE: f64 = 1e-6;

pub fn thrown(trimmed: &Trimmed, curve: &Segment) -> Result<(Vec<Piece>, Vec<Vec3>)> {
    let (mut pieces, mut points) = (Vec::new(), Vec::new());
    for face in trimmed.numbers() {
        let mut add = |found: Found| -> Result<()> {
            match found {
                Found::Curve(own) => {
                    let parts = trimmed.on_face(face, &own)?;
                    pieces.extend(parts.into_iter().map(|curve| Piece {
                        curve,
                        faces: vec![face],
                        others: Vec::new(),
                    }));
                }
                Found::Point(p) if trimmed.has(face, p)? => points.push(p),
                Found::Point(_) => {}
            }
            Ok(())
        };
        match trimmed.surface(face) {
            Surface::Plane { frame } => {
                let put = Matrix { x: frame.x, y: frame.y, z: frame.z, origin: frame.origin };
                let flat = Look::Along(-frame.z).throw(frame, curve)?;
                if flat.is_empty() {
                    let local = frame.local(curve.start_point());
                    add(Found::Point(frame.point(Vec3::new(local.x, local.y, 0.0))))?;
                }
                for own in flat.iter().filter_map(|own| own.moved(&put)) {
                    add(Found::Curve(own))?;
                }
            }
            Surface::Spline(spline) => {
                for found in on_spline(spline, curve)? {
                    add(found)?;
                }
            }
            round => {
                let at = |t: f64| foot(round, curve.curve.point(t));
                let stretches = unbroken(&at, curve, curve.start, curve.end);
                if stretches.is_empty() {
                    return Err(Error::refused("a curve in the axis of a round face has no nearest place on it"));
                }
                for [start, end] in stretches {
                    add(followed(&at, start, end)?)?;
                }
            }
        }
    }
    Ok((pieces, points))
}

enum Found {
    Curve(Segment),
    Point(Vec3),
}

fn followed(at: &dyn Fn(f64) -> Option<Vec3>, start: f64, end: f64) -> Result<Found> {
    if let Some(p) = stands(at, start, end) {
        return Ok(Found::Point(p));
    }
    let middle = at((start + end) / 2.0).unwrap_or(Vec3::ZERO);
    by_parameter(at, start, end).map(Found::Curve).ok_or_else(|| unfollowed(middle))
}

/// A direction, where the way is long enough to have one.
fn away(way: Vec3) -> Option<Vec3> {
    way.unit().filter(|_| way.length() > NO_WAY)
}

/// The nearest place of a round surface. `None` on the axis, where a whole circle is as near, and in the middle of a ball
/// and of a tube.
pub fn foot(surface: &Surface, p: Vec3) -> Option<Vec3> {
    let out = |frame: &Frame| {
        let local = frame.local(p);
        away(frame.x * local.x + frame.y * local.y).map(|out| (out, local.z))
    };
    match surface {
        Surface::Cylinder { frame, radius } => out(frame).map(|(out, z)| frame.origin + frame.z * z + out * *radius),
        Surface::Cone { frame, radius, half_angle } => {
            let (out, _) = out(frame)?;
            let tip = frame.origin - frame.z * (radius / half_angle.tan());
            // One of the two lines in the plane through the axis, on this side of the tip or behind it
            let side = if (p - tip).dot(frame.z) * half_angle.tan() < 0.0 { -1.0 } else { 1.0 };
            let line = out * (half_angle.sin() * side) + frame.z * half_angle.cos();
            Some(tip + line * (p - tip).dot(line))
        }
        Surface::Sphere { frame, radius } => away(p - frame.origin).map(|out| frame.origin + out * *radius),
        Surface::Torus { frame, major, minor } => {
            let (out, _) = out(frame)?;
            let centre = frame.origin + out * *major;
            away(p - centre).map(|way| centre + way * *minor)
        }
        Surface::Plane { .. } | Surface::Spline(_) => None,
    }
}

/// The nearest places of a spline surface, as curves that end where the nearest place lies on its border or jumps.
fn on_spline(spline: &SplineSurface, curve: &Segment) -> Result<Vec<Found>> {
    let finder = spline.finder();
    let part = |i: usize| curve.start + (curve.end - curve.start) * i as f64 / LOOKS as f64;
    let is_square = |p: Vec3, (u, v): (f64, f64)| {
        let d = spline.derivatives(u, v);
        let way = p - d.point;
        let off = |along: Vec3| along.unit().map_or(0.0, |along| way.dot(along).abs());
        way.length() <= ONE || off(d.u).max(off(d.v)) <= SQUARE * way.length().max(1e-3)
    };
    let closed = [spline.is_closed_u(), spline.is_closed_v()];
    let ends = [spline.domain_u(), spline.domain_v()];
    // From a place near by; a closed surface goes on behind its seam
    let walk = |p: Vec3, (u, v): (f64, f64)| {
        let first = spline.nearest_from(p, u, v);
        let mut best = first;
        for (k, (low, high)) in ends.into_iter().enumerate() {
            let own = if k == 0 { first.u } else { first.v };
            if closed[k] && (own <= low || own >= high) {
                let other = if own <= low { high } else { low };
                let at = if k == 0 { (other, first.v) } else { (first.u, other) };
                let next = spline.nearest_from(p, at.0, at.1);
                if next.distance.abs() < best.distance.abs() {
                    best = next;
                }
            }
        }
        (best.u, best.v)
    };
    let mut tracks: Vec<Vec<(usize, (f64, f64))>> = Vec::new();
    for i in 0..=LOOKS {
        let p = curve.curve.point(part(i));
        let foot = finder.nearest(p);
        let at = (foot.u, foot.v);
        if !is_square(p, at) {
            continue;
        }
        let here = spline.point(at.0, at.1);
        let goes_on = |track: &Vec<(usize, (f64, f64))>| {
            track.last().is_some_and(|&(k, last)| {
                let next = walk(p, last);
                k + 1 == i && (spline.point(next.0, next.1) - here).length() <= ONE
            })
        };
        match tracks.last_mut().filter(|track| goes_on(track)) {
            Some(track) => track.push((i, at)),
            None => tracks.push(vec![(i, at)]),
        }
    }
    let mut found = Vec::new();
    for track in tracks {
        let at = |t: f64| {
            let i = ((t - curve.start) / (curve.end - curve.start) * LOOKS as f64).round();
            let (_, from) = track.iter().min_by(|a, b| (a.0 as f64 - i).abs().total_cmp(&(b.0 as f64 - i).abs()))?;
            let p = curve.curve.point(t);
            let (u, v) = walk(p, *from);
            is_square(p, (u, v)).then(|| spline.point(u, v))
        };
        // How far the track goes on beyond the last look that found it
        let border = |inside: usize, outside: Option<usize>| {
            let Some(outside) = outside.filter(|&i| i <= LOOKS) else { return part(inside) };
            let (mut a, mut b) = (part(inside), part(outside));
            for _ in 0..60 {
                let half = (a + b) / 2.0;
                let p = curve.curve.point(half);
                let is_nearest = |q: Vec3| (q - p).length() <= finder.nearest(p).distance.abs() + 1e-9;
                if at(half).is_some_and(is_nearest) { a = half } else { b = half }
            }
            a
        };
        let (first, last) = (track[0].0, track[track.len() - 1].0);
        let (start, end) = (border(first, first.checked_sub(1)), border(last, Some(last + 1)));
        let whole = Curve::clone(&curve.curve);
        if ((end - start) * whole.derivatives(start)[1].length()).abs() > ONE {
            found.push(followed(&at, start, end)?);
        }
    }
    Ok(found)
}
