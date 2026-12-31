// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The surface that a rolling ball leaves behind.

use super::super::missing;
use super::ball::Place;
use super::bevelled::{self, plain};
use super::ring::Ring;
use super::roll::{Stretch, Way};
use geom::{Curve, Frame, Segment, Spline, SplineSurface, Surface};
use num::{Error, Result, Vec3};
use std::sync::Arc;

/// The surface of one stretch.
pub(super) struct Band {
    pub surface: Surface,
    /// The normal of the surface points into the body.
    pub flipped: bool,
    /// Where the ball touches on the left and on the right, along the whole way.
    pub lines: [Segment; 2],
}

/// Along a straight way the ball leaves a cylinder. One that grows does not touch the faces along two lines of the same
/// direction.
fn straight(ring: &Ring, stretch: &Stretch) -> Option<Band> {
    /// No place lies farther than this beside the straight way, in millimetres.
    const BESIDE: f64 = 1e-9;
    let (first, last) = (stretch.places.first()?, stretch.places.last()?);
    let way = last.centre - first.centre;
    let along = way.unit()?;
    let beside = |place: &Place| {
        let moved = along * (place.centre - first.centre).dot(along);
        (0..2).all(|side| (first.touch[side] + moved - place.touch[side]).length() < BESIDE)
            && (first.centre + moved - place.centre).length() < BESIDE
    };
    if !stretch.places.iter().all(beside) {
        return None;
    }
    let lines = first.touch.map(|origin| Segment {
        curve: Curve::Line { origin, direction: along },
        start: 0.0,
        end: way.length(),
    });
    let frame = Frame::new(first.centre, along, first.out[0])?;
    Some(Band { surface: Surface::Cylinder { frame, radius: first.radius }, flipped: !ring.outer, lines })
}

/// The surface follows the ball at least as closely as this, in millimetres. So its borders lie on the faces beside it as
/// exactly as edges of a body have to.
pub(super) const NEAR: f64 = 1e-6;

/// The surface goes through arcs of the ball. Between them it is not exact, so there its distance from the ball is
/// measured. Where it is not close enough it gets more arcs: a few are enough on a smooth way, but where the pieces of a
/// spline beside the ball meet, the way of the ball bends suddenly.
pub(super) fn band(way: &Way, stretch: &Stretch) -> Result<Band> {
    let ring = way.ring;
    let flat = ring.law.as_ref().filter(|law| law.bevel.is_some());
    if let Some(band) = flat.and_then(|law| plain(ring, law, &stretch.places, stretch.whole_ring() && ring.closed)) {
        return Ok(band);
    }
    let creased = stretch.creases.iter().any(Option::is_some);
    if let Some(band) = straight(ring, stretch).filter(|_| !creased && flat.is_none()) {
        return Ok(band);
    }
    const FIRST: usize = 16;
    const MOST: usize = 4000;
    // An arc of the surface, one that is only measured, an arc of the surface, and so on
    let mut parts: Vec<f64> = (0..=2 * FIRST).map(|part| part as f64 / (2 * FIRST) as f64).collect();
    let mut beside = f64::INFINITY;
    while parts.len() <= 2 * MOST {
        let places = stretch.spread(way, &parts)?;
        let wide = places.iter().any(|place| angle(place) > 1.7);
        let arcs: Result<Vec<Spline>> = places
            .iter()
            .step_by(2)
            .map(|place| if flat.is_some() { Ok(bevelled::section(place.touch)) } else { section(place, wide) })
            .collect();
        let mut arcs = arcs?;
        let surface = if ring.closed && stretch.whole_ring() {
            arcs.pop();
            SplineSurface::through_closed(&arcs)
        } else {
            SplineSurface::through(&arcs, false, None, None)
        };
        let surface = surface.map_err(|why| Error::broken(format!("rounding: {why}")))?;
        let off = measured(&surface, &places, flat.is_some());
        beside = off.iter().copied().fold(0.0, f64::max);
        if beside <= NEAR {
            // Behind a crease the surface may be turned over, but not between its ends where the ball touches the bend
            let across = stretch.creases.iter().flatten().next().map_or(0.5, |crease| crease.side as f64);
            let (middle, along) = (parts.len() / 2, surface.domain_v());
            let along = along.0 + (along.1 - along.0) * parts[middle];
            let normal = surface.normal(across, along).ok_or_else(|| Error::broken("a rounding has no direction"))?;
            let away = normal.dot(surface.point(across, along) - places[middle].centre) > 0.0;
            let lines = [0.0, 1.0].map(|u| {
                let line = surface.line_at_u(u);
                let (start, end) = line.domain();
                Segment { curve: Curve::Spline(line.into()), start, end }
            });
            let surface = Surface::Spline(Arc::new(surface));
            return Ok(Band { surface, flipped: away != ring.outer, lines });
        }
        let mut finer = Vec::new();
        for (between, off) in parts.windows(3).step_by(2).zip(off) {
            let [from, middle, to] = [between[0], between[1], between[2]];
            finer.push(from);
            if off > NEAR {
                finer.extend([(from + middle) / 2.0, middle, (middle + to) / 2.0]);
            } else {
                finer.push(middle);
            }
        }
        finer.push(1.0);
        parts = finer;
    }
    Err(missing(&format!("a rounding whose surface comes no closer to the ball than {beside:.1e} mm")))
}

/// How far the two places are apart, seen from the centre.
fn angle(place: &Place) -> f64 {
    place.out[0].cross(place.out[1]).length().atan2(place.out[0].dot(place.out[1]))
}

/// The arc between the two places that the ball touches, as a spline from 0 to 1. A wide one has two pieces.
fn section(place: &Place, wide: bool) -> Result<Spline> {
    let radius = place.radius;
    let [from, to] = place.touch.map(|touch| touch - place.centre);
    let middle = (from + to).unit().map(|way| way * radius).filter(|_| angle(place) < 3.1);
    let middle = middle.ok_or_else(|| missing("a rounding that covers half of the ball"))?;
    let (ends, knots) = if wide {
        (vec![from, middle, to], vec![0.0, 0.0, 0.0, 0.5, 0.5, 1.0, 1.0, 1.0])
    } else {
        (vec![from, to], vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0])
    };
    let (mut points, mut weights) = (vec![place.centre + from], vec![1.0]);
    for pair in ends.windows(2) {
        // The tangents at both ends of a piece meet here.
        let cos = pair[0].dot(pair[1]) / (radius * radius);
        points.extend([place.centre + (pair[0] + pair[1]) / (1.0 + cos), place.centre + pair[1]]);
        weights.extend([((1.0 + cos) / 2.0).sqrt(), 1.0]);
    }
    Ok(Spline { degree: 2, knots, points, weights })
}

/// The distance of each arc that lies in the middle between two of those through which the surface goes.
pub(super) fn measured(surface: &SplineSurface, places: &[Place], flat: bool) -> Vec<f64> {
    let finder = surface.finder();
    let off = |place: &Place| {
        let (whole, [from, to]) = (angle(place), place.touch.map(|touch| touch - place.centre));
        let beside = [0.0, 0.25, 0.5, 0.75, 1.0].map(|part| {
            if flat {
                return finder.nearest(place.touch[0] + (place.touch[1] - place.touch[0]) * part).distance.abs();
            }
            let turned = from * ((1.0 - part) * whole).sin() + to * (part * whole).sin();
            finder.nearest(place.centre + turned / whole.sin()).distance.abs()
        });
        beside.into_iter().fold(0.0, f64::max)
    };
    places.iter().skip(1).step_by(2).map(off).collect()
}

/// The way across the band at one place, from the left to the right: an arc of the ball, or the line of a bevel.
pub(super) fn across(ring: &Ring, place: &Place) -> Result<Segment> {
    match &ring.law {
        Some(law) if law.bevel.is_some() => bevelled::across(place.touch),
        _ => arc(place.centre, place.touch, place.radius),
    }
}

/// The arc on a ball between two places, the short way.
pub(super) fn arc(centre: Vec3, [from, to]: [Vec3; 2], radius: f64) -> Result<Segment> {
    let (from, to) = (from - centre, to - centre);
    let across = from.cross(to);
    let frame = Frame::new(centre, across, from).ok_or_else(|| Error::broken("a rounding has no width"))?;
    let end = across.length().atan2(from.dot(to));
    Ok(Segment { curve: Curve::Circle { frame, radius }, start: 0.0, end })
}
