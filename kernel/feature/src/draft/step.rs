// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Corners and edges where the surfaces are now.

use super::motion::Motion;
use super::net::{Net, ONE};
use super::place::{Hold, ON, settle};
use geom::crossing::{Area, surfaces as crossing};
use geom::{Curve, Segment, Spline, Surface, angle_near};
use num::{Error, Fault, Vec3};
use std::sync::Arc;

/// So many steps for an edge that is no line, circle or ellipse. The body reads its edges from its surfaces again, so
/// this one only has to lie close to them.
const STEPS: usize = 48;

/// A net at one moment of the motion.
#[derive(Clone)]
pub(super) struct Moment {
    pub part: f64,
    pub net: Net,
    pub surfaces: Vec<Surface>,
}

/// What stopped a step.
pub(super) enum Stop {
    /// The corner, or an edge at it, is nowhere any more.
    Lost { corner: Option<usize> },
    /// Nothing that another step could help.
    Error(Error),
}

impl From<Error> for Stop {
    fn from(error: Error) -> Stop {
        Stop::Error(error)
    }
}

/// The net at a later moment, with the numbers of the edges that would run backwards there.
pub(super) fn step(motion: &Motion, from: &Moment, part: f64) -> std::result::Result<(Moment, Vec<usize>), Stop> {
    let surfaces = motion.surfaces(part)?;
    let mut net = from.net.clone();
    let mut seams: Vec<Option<Curve>> = Vec::with_capacity(net.edges.len());
    for edge in 0..net.edges.len() {
        seams.push(if net.edges[edge].there { motion.seam(&from.net, edge, &surfaces, part)? } else { None });
    }
    let moves = |edge: usize| net.edges[edge].faces.iter().any(|face| motion.moves(*face));
    for (corner, edges) in from.net.at_corners().into_iter().enumerate() {
        if !edges.iter().any(|edge| moves(*edge)) {
            continue;
        }
        let mut holds = Vec::new();
        let mut faces: Vec<usize> = Vec::new();
        for edge in edges {
            match &seams[edge] {
                Some(curve) => holds.push(Hold::Along(curve)),
                None => faces.extend(from.net.edges[edge].faces),
            }
        }
        faces.sort_unstable();
        faces.dedup();
        holds.extend(faces.iter().map(|face| Hold::On(&surfaces[*face])));
        let place = settle(&holds, from.net.corners[corner]);
        let place = place.filter(|p| !faces.iter().any(|face| is_behind(&surfaces[*face], *p)));
        net.corners[corner] = place.ok_or(Stop::Lost { corner: Some(corner) })?;
    }
    let mut turned = Vec::new();
    for number in 0..net.edges.len() {
        let old = &from.net.edges[number];
        if !old.there {
            continue;
        }
        let stays = !old.faces.iter().any(|face| motion.moves(*face));
        let same = old.ends.is_none_or(|ends| ends.iter().all(|c| net.corners[*c] == from.net.corners[*c]));
        if stays && same {
            continue;
        }
        if let Some([a, b]) = old.ends {
            let before = from.net.corners[b] - from.net.corners[a];
            let now = net.corners[b] - net.corners[a];
            // Along less than half a turn, the ends of an edge pass each other where it vanishes
            let short = old.curve.length() < 1.5 * before.length();
            if !old.young && short && before.dot(now) < 0.0 && now.length() > ON {
                turned.push(number);
                continue;
            }
        }
        let ends = old.ends.map(|ends| ends.map(|corner| net.corners[corner]));
        let was = old.ends.map(|ends| ends.map(|corner| from.net.corners[corner]));
        let beside = old.faces.map(|face| &surfaces[face]);
        let curve = match &seams[number] {
            Some(curve) => trimmed(curve, &old.curve, ends, was),
            None if stays => stretched(&old.curve, ends, was).or_else(|| run(beside, &old.curve, ends, was)),
            None => run(beside, &old.curve, ends, was),
        };
        let behind = |curve: &Segment| {
            let middle = curve.curve.point((curve.start + curve.end) / 2.0);
            beside.iter().any(|surface| is_behind(surface, middle))
        };
        // A circle that has come out behind the tip runs the other way around
        let whole = |curve: &Segment| ends.is_some() || !is_through(&old.curve, curve);
        let curve = curve.filter(|curve| !behind(curve) && whole(curve));
        net.edges[number].curve = curve.ok_or(Stop::Lost { corner: None })?;
        net.edges[number].young = ends.is_some_and(|[a, b]| (a - b).length() < 10.0 * ON) && old.young;
    }
    Ok((Moment { part, net, surfaces }, turned))
}

/// Where a place of the old edge is by now, about: between its ends as before.
fn carried(old: &Segment, part: f64, ends: Option<[Vec3; 2]>, was: Option<[Vec3; 2]>) -> Vec3 {
    let p = old.curve.point(old.start + (old.end - old.start) * part);
    match (ends, was) {
        (Some([a, b]), Some([c, d])) => p + (a - c) * (1.0 - part) + (b - d) * part,
        _ => p,
    }
}

/// The piece of a curve between two places that runs like the old edge; a closed one goes all around.
fn trimmed(curve: &Curve, old: &Segment, ends: Option<[Vec3; 2]>, was: Option<[Vec3; 2]>) -> Option<Segment> {
    let onwards = |at: Vec3, part: f64| {
        let t = old.start + (old.end - old.start) * part;
        let way = curve.tangent(curve.nearest(at))?;
        Some(way.dot(old.curve.tangent(t)?) * (old.end - old.start) >= 0.0)
    };
    let middle = carried(old, 0.5, ends, was);
    let Some([from, to]) = ends else {
        let period = curve.period()?;
        let start = curve.nearest(old.start_point());
        let forward = onwards(old.start_point(), 0.0)?;
        return Some(Segment {
            curve: curve.clone(),
            start,
            end: if forward { start + period } else { start - period },
        });
    };
    let on = |t: f64, p: Vec3| (curve.point(t) - p).length() <= 10.0 * ON;
    let (start, mut end) = (curve.nearest(from), curve.nearest(to));
    if !(on(start, from) && on(end, to)) {
        return None;
    }
    if let Some(period) = curve.period() {
        // Of the two ways around, the one through the middle
        let through = (curve.nearest(middle) - start).rem_euclid(period);
        end = start + (end - start).rem_euclid(period);
        if end - start < 1e-12 {
            end = start;
        } else if through > end - start && (from - to).length() > ONE {
            end -= period;
        } else if through > end - start {
            // Too short to tell: the shorter way
            end = angle_near(end, start);
        }
    }
    Some(Segment { curve: curve.clone(), start, end })
}

/// The same curve between other ends; none where it does not reach that far.
fn stretched(old: &Segment, ends: Option<[Vec3; 2]>, was: Option<[Vec3; 2]>) -> Option<Segment> {
    trimmed(&old.curve, old, ends, was)
}

/// The line in which two surfaces cross, beside the old edge.
fn run(beside: [&Surface; 2], old: &Segment, ends: Option<[Vec3; 2]>, was: Option<[Vec3; 2]>) -> Option<Segment> {
    if let ([Surface::Plane { .. }, Surface::Plane { .. }], Some([a, b])) = (beside, ends) {
        let length = (b - a).length();
        let direction = (b - a).unit().or_else(|| old.curve.tangent(old.start))?;
        return Some(Segment { curve: Curve::Line { origin: a, direction }, start: 0.0, end: length });
    }
    let simple = |surface: &Surface| !matches!(surface, Surface::Spline(_));
    let flat = |surface: &Surface| matches!(surface, Surface::Plane { .. });
    if beside.iter().all(|surface| simple(surface)) && (flat(beside[0]) || flat(beside[1]) || ends.is_none()) {
        let areas = beside.map(|surface| Area::whole(surface.clone()));
        if let Ok(found) = crossing(&areas[0], &areas[1], 1e-7) {
            let far = |curve: &Curve| {
                let places = [0.0, 0.2, 0.5, 0.8, 1.0].map(|part| carried(old, part, ends, was));
                places.iter().map(|p| (curve.point(curve.nearest(*p)) - *p).length()).sum::<f64>()
            };
            let lines = found.lines.into_iter().filter(|line| line.exact).map(|line| line.segment.curve);
            let best = lines.map(|curve| (far(&curve), curve)).min_by(|a, b| a.0.total_cmp(&b.0));
            if let Some(segment) = best.and_then(|(_, curve)| trimmed(&curve, old, ends, was)) {
                return Some(segment);
            }
        }
    }
    traced(beside, old, ends, was)
}

/// The line in which two surfaces cross, as a spline through places on both.
fn traced(beside: [&Surface; 2], old: &Segment, ends: Option<[Vec3; 2]>, was: Option<[Vec3; 2]>) -> Option<Segment> {
    if let Some([a, b]) = ends
        && (a - b).length() < 1e-5
        && old.length() < 1e-3
    {
        let direction = (b - a).unit().unwrap_or(Vec3::X);
        return Some(Segment { curve: Curve::Line { origin: a, direction }, start: 0.0, end: (b - a).length() });
    }
    let mut places = Vec::with_capacity(STEPS + 1);
    for i in 0..=STEPS {
        let part = i as f64 / STEPS as f64;
        match ends {
            Some([from, _]) if i == 0 => places.push(from),
            Some([_, to]) if i == STEPS => places.push(to),
            _ => {
                let near = carried(old, part, ends, was);
                let along = old.curve.tangent(old.start + (old.end - old.start) * part)?;
                let [a, b] = beside;
                places.push(settle(&[Hold::On(a), Hold::On(b), Hold::Across(near, along)], near)?);
            }
        }
    }
    let spline = if ends.is_some() {
        Spline::through(&places, None, None).ok()?
    } else {
        places.pop();
        Spline::through_closed(&places).ok()?
    };
    let (start, end) = spline.domain();
    Some(Segment { curve: Curve::Spline(Arc::new(spline)), start, end })
}

impl Stop {
    /// The error for a stop that nothing helped.
    pub fn error(self) -> Error {
        match self {
            Stop::Lost { .. } => crate::checks::missing("a slant with which neighbouring faces no longer meet"),
            Stop::Error(error) => error,
        }
    }

    /// Whether an earlier moment may be free of it.
    pub fn may_be_later(&self) -> bool {
        match self {
            Stop::Lost { .. } => true,
            Stop::Error(error) => error.fault == Fault::Refused,
        }
    }
}

/// Whether a place lies on the part of a cone behind its tip.
fn is_behind(surface: &Surface, p: Vec3) -> bool {
    let Surface::Cone { frame, radius, half_angle } = surface else { return false };
    let (sin, cos) = half_angle.sin_cos();
    radius * cos + (p - frame.origin).dot(frame.z) * sin < -ON
}

/// Whether a closed edge has shrunk to a point and grown again: its two sides have changed places.
fn is_through(old: &Segment, new: &Segment) -> bool {
    let across = |curve: &Segment| {
        let middle = curve.curve.point((curve.start + curve.end) / 2.0);
        curve.start_point() - middle
    };
    across(old).dot(across(new)) < 0.0
}
