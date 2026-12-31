// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Lines, arcs and splines in the row of places that a walk through a pipe has found.

use super::pipe::Station;
use super::slice::Slicer;
use super::{MEETS, nearest_places};
use crate::outline::SAME;
use geom::crossing::curve_and_curve;
use geom::{Curve, Frame, Segment, Spline, Surface};
use num::{Error, Result, Vec3};
use std::collections::BTreeSet;
use std::f64::consts::{PI, TAU};

/// Places this near to a line or an arc lie on it, in millimetres.
const ON: f64 = 2e-5;

/// A line made of pieces, in walking order.
#[derive(Clone, Debug)]
pub(super) struct Found {
    pub pieces: Vec<Segment>,
    /// For each straight piece the walls between which it was found. Cuts that show others belong to its neighbours.
    pub walls: Vec<Option<BTreeSet<u32>>>,
    /// The largest distance from the true middle.
    pub far: f64,
}

/// Places in a row on one line or circle: the first and the last of them.
#[derive(Clone, Debug)]
struct Run {
    curve: Curve,
    from: usize,
    to: usize,
}

impl Found {
    /// How far a point lies from the line.
    pub fn distance(&self, p: Vec3) -> f64 {
        self.pieces.iter().map(|piece| (piece.curve.point(piece.nearest(p)) - p).length()).fold(f64::INFINITY, f64::min)
    }

    /// Where along the line a point lies: the number of the piece, and the share of it that lies before the point.
    pub fn place(&self, p: Vec3) -> f64 {
        let mut best = (f64::INFINITY, 0.0);
        for (number, piece) in self.pieces.iter().enumerate() {
            let t = piece.nearest(p);
            let distance = (piece.curve.point(t) - p).length();
            if distance < best.0 {
                best = (distance, number as f64 + (t - piece.start) / (piece.end - piece.start));
            }
        }
        best.1
    }

    /// The direction at a place on a spline; `None` on a line or an arc.
    pub fn free_direction(&self, place: f64) -> Option<Vec3> {
        let number = (place.floor() as usize).min(self.pieces.len() - 1);
        let piece = &self.pieces[number];
        if !matches!(piece.curve, Curve::Spline(_)) {
            return None;
        }
        piece.curve.tangent(piece.start + (piece.end - piece.start) * (place - number as f64))
    }

    /// Where the line is compared with the middle: on each piece close to both ends and evenly between them, on a spline
    /// halfway between the places that are known already.
    pub fn looks(&self, known: &[f64], wide: f64) -> Vec<Vec<f64>> {
        let looks = self.pieces.iter().enumerate().map(|(number, piece)| {
            let (long, whole) = (piece.length(), piece.end - piece.start);
            let mut shares: Vec<f64> = (1..8).map(|k| f64::from(k) / 8.0).collect();
            shares.extend([0.02, 0.1, 0.3, 0.6].iter().map(|part| part * wide / long).flat_map(|s| [s, 1.0 - s]));
            if matches!(piece.curve, Curve::Spline(_)) {
                let base = number as f64;
                let mut own: Vec<f64> =
                    known.iter().map(|place| place - base).filter(|share| (0.0..=1.0).contains(share)).collect();
                own.extend([0.0, 1.0]);
                own.sort_by(f64::total_cmp);
                shares = own.windows(2).map(|pair| (pair[0] + pair[1]) / 2.0).collect();
            }
            shares.retain(|share| *share > 0.0 && *share < 1.0);
            shares.sort_by(f64::total_cmp);
            shares.into_iter().map(|share| piece.start + whole * share).collect()
        });
        looks.collect()
    }
}

/// The pieces on which the places lie: lines and arcs where a row of places shows one, and splines between them.
pub(super) fn found(slicer: &Slicer, way: &[Station]) -> Result<Found> {
    let places: Vec<Vec3> = way.iter().map(|station| station.cut.centre).collect();
    let mut runs: Vec<Run> = Vec::new();
    let mut from = 0;
    while from + 1 < places.len() {
        match run(slicer, way, &places, from) {
            Some(run) => {
                from = run.to;
                runs.push(run);
            }
            None => from += 1,
        }
    }
    // Where two runs come close, both curves meet; elsewhere a spline leads from one to the other
    let joints: Vec<Option<Vec3>> = runs.windows(2).map(|pair| joint(&pair[0], &pair[1], way, &places)).collect();
    let end = places.len() - 1;
    let mut pieces: Vec<(Segment, Option<BTreeSet<u32>>)> = Vec::new();
    let mut open = (places[0], 0, None);
    for (number, run) in runs.iter().enumerate() {
        let met = number.checked_sub(1).and_then(|before| joints[before]);
        let start = met.unwrap_or_else(|| on(&run.curve, places[run.from]));
        let stop = joints.get(number).copied().flatten().unwrap_or_else(|| on(&run.curve, places[run.to]));
        let piece = run.piece(start, stop, &places)?;
        let ways = [piece.start, piece.end].map(|t| piece.curve.tangent(t));
        if met.is_none() {
            pieces.extend(free(open, (start, run.from, ways[0]), &places)?.map(|piece| (piece, None)));
        }
        let straight = matches!(run.curve, Curve::Line { .. });
        pieces.push((piece, straight.then(|| run.walls(way))));
        open = (stop, run.to, ways[1]);
    }
    if open.1 < end {
        pieces.extend(free(open, (places[end], end, None), &places)?.map(|piece| (piece, None)));
    }
    pieces.retain(|(piece, _)| piece.length() > SAME);
    if pieces.is_empty() {
        return Err(Error::broken("a middle line without length"));
    }
    let (pieces, walls) = pieces.into_iter().unzip();
    Ok(Found { pieces, walls, far: f64::INFINITY })
}

/// The point of a curve that is nearest to a point.
fn on(curve: &Curve, p: Vec3) -> Vec3 {
    curve.point(curve.nearest(p))
}

fn away(curve: &Curve, p: Vec3) -> f64 {
    (on(curve, p) - p).length()
}

/// A spline from one place, given with its number and its direction, to another one, through those between them.
fn free(
    (start, first, leaves): (Vec3, usize, Option<Vec3>),
    (stop, last, comes): (Vec3, usize, Option<Vec3>),
    places: &[Vec3],
) -> Result<Option<Segment>> {
    let mut points = vec![start];
    for place in places.get(first + 1..last).unwrap_or_default().iter().chain([&stop]) {
        if (*place - points[points.len() - 1]).length() > 1e-4 {
            points.push(*place);
        }
    }
    if points.len() < 2 {
        return Ok(None);
    }
    let count = points.len();
    if (points[count - 1] - stop).length() > 0.0 {
        points[count - 1] = stop;
    }
    let mut ways = vec![None; count];
    (ways[0], ways[count - 1]) = (leaves, comes);
    let spline = Spline::through_with(&points, false, &ways)?;
    let (start, end) = spline.domain();
    Ok(Some(Segment { curve: Curve::Spline(spline.into()), start, end }))
}

impl Run {
    /// All walls that the cuts of the run show.
    fn walls(&self, way: &[Station]) -> BTreeSet<u32> {
        way[self.from..=self.to].iter().flat_map(|station| station.cut.walls.iter().copied()).collect()
    }

    /// The piece of the curve from one of its points to another, the way the places go.
    fn piece(&self, start: Vec3, stop: Vec3, places: &[Vec3]) -> Result<Segment> {
        let (first, second) = (places[self.from], places[self.from + 1]);
        match &self.curve {
            // From corner to corner, so that the pieces hang together to the last digit. The corners lie on the curves within
            // `MEETS`, and mostly far nearer
            Curve::Line { direction, .. } => {
                let direction = if (second - first).dot(*direction) < 0.0 { -*direction } else { *direction };
                let way = stop - start;
                if way.dot(direction) < 0.0 {
                    return Err(Error::broken("a straight piece of a middle line runs backwards"));
                }
                let (direction, end) = (way.unit().unwrap_or(direction), way.length());
                Ok(Segment { curve: Curve::Line { origin: start, direction }, start: 0.0, end })
            }
            Curve::Circle { frame, radius } => {
                let turns = (first - frame.origin).cross(second - frame.origin).dot(frame.z);
                let axis = if turns < 0.0 { -frame.z } else { frame.z };
                let arc = |centre: Vec3, axis: Vec3, radius: f64| {
                    let frame = Frame::new(centre, axis, start - centre);
                    let frame = frame.ok_or_else(|| Error::broken("a bend without a plane"))?;
                    let local = frame.local(stop);
                    let angle = local.y.atan2(local.x).rem_euclid(TAU);
                    let end = if TAU - angle < 1e-6 { 0.0 } else { angle };
                    Ok(Segment { curve: Curve::Circle { frame, radius }, start: 0.0, end })
                };
                let own = arc(frame.origin, axis, *radius)?;
                if (own.start_point() - start).length().max((own.end_point() - stop).length()) < 1e-9 {
                    return Ok(own);
                }
                // A corner between two bends lies a little beside one of them
                let middle = own.curve.point(own.end / 2.0);
                match Curve::circle_through([start, middle, stop]) {
                    Ok(Curve::Circle { frame, radius }) => {
                        arc(frame.origin, if frame.z.dot(axis) < 0.0 { -frame.z } else { frame.z }, radius)
                    }
                    _ => Ok(own),
                }
            }
            _ => Err(Error::broken("a run on a free curve")),
        }
    }
}

/// The longest run that begins at a place.
fn run(slicer: &Slicer, way: &[Station], places: &[Vec3], from: usize) -> Option<Run> {
    let reach = |curve: &Curve| {
        let mut to = from;
        while to + 1 < places.len() && away(curve, places[to + 1]) <= ON {
            to += 1;
        }
        // On a circle the places go round, at most half a turn at a time
        to
    };
    let mut best: Option<Run> = None;
    let mut consider = |curve: Curve, to: usize| {
        if best.as_ref().is_none_or(|known| to > known.to) {
            best = Some(Run { curve, from, to });
        }
    };
    // The walls themselves know their axes and bends
    for wall in way[from].cut.walls.union(&way[from + 1].cut.walls) {
        if let Some(curve) = middle_of(slicer.wall(*wall))
            && away(&curve, places[from]) <= ON
        {
            let to = reach(&curve);
            if to > from {
                consider(curve, to);
            }
        }
    }
    if let Some((curve, to)) = grown(places, from, 2, &|to| line(places[from], places[to])) {
        let straight = |wall: &u32| {
            matches!(slicer.wall(*wall), Surface::Plane { .. } | Surface::Cylinder { .. } | Surface::Cone { .. })
        };
        let sure = way[from + 1..to].iter().all(|station| station.cut.walls.iter().all(straight));
        if sure || to - from >= 5 {
            consider(curve, to);
        }
    }
    let through = |to: usize| Curve::circle_through([places[from], places[(from + to) / 2], places[to]]).ok();
    if let Some((curve, to)) = grown(places, from, 3, &through) {
        let bend = way[from + 1..to]
            .iter()
            .find_map(|station| station.cut.walls.iter().find_map(|wall| around(&curve, slicer.wall(*wall))));
        match bend {
            Some(curve) if (from..=to).all(|k| away(&curve, places[k]) <= ON) => {
                let to = reach(&curve);
                consider(curve, to);
            }
            _ if to - from >= 7 => consider(curve, to),
            _ => {}
        }
    }
    best
}

/// A curve through a place and later ones, for as many places as lie on it, and more than `least` beside the first.
fn grown(
    places: &[Vec3],
    from: usize,
    least: usize,
    through: &dyn Fn(usize) -> Option<Curve>,
) -> Option<(Curve, usize)> {
    let mut best = None;
    for to in from + least..places.len() {
        match through(to) {
            Some(curve) if (from..=to).all(|k| away(&curve, places[k]) <= ON) => best = Some((curve, to)),
            _ => break,
        }
    }
    best
}

fn line(from: Vec3, to: Vec3) -> Option<Curve> {
    Some(Curve::Line { origin: from, direction: (to - from).unit()? })
}

/// The middle of a round pipe with this wall.
fn middle_of(wall: &Surface) -> Option<Curve> {
    match wall {
        Surface::Cylinder { frame, .. } | Surface::Cone { frame, .. } => {
            Some(Curve::Line { origin: frame.origin, direction: frame.z })
        }
        Surface::Torus { frame, major, .. } if *major > SAME => Some(Curve::Circle { frame: *frame, radius: *major }),
        _ => None,
    }
}

/// The circle again, exactly around the axis of a wall, when it runs around that axis.
fn around(circle: &Curve, wall: &Surface) -> Option<Curve> {
    let Curve::Circle { frame, radius } = circle else { return None };
    let (Surface::Cylinder { frame: axis, .. }
    | Surface::Cone { frame: axis, .. }
    | Surface::Torus { frame: axis, .. }) = wall
    else {
        return None;
    };
    let local = axis.local(frame.origin);
    if frame.z.cross(axis.z).length() > 1e-3 || local.x.hypot(local.y) > 1e-3 * radius {
        return None;
    }
    let from = axis.local(frame.point(Vec3::X * *radius));
    let centre = axis.point(Vec3::Z * local.z);
    Some(Curve::Circle { frame: Frame { origin: centre, ..*axis }, radius: from.x.hypot(from.y) })
}

/// Where the curve of one run goes over into that of the next one: where they touch, or cross in a corner. `None` when they
/// do neither near the places between them.
fn joint(one: &Run, other: &Run, way: &[Station], places: &[Vec3]) -> Option<Vec3> {
    if other.from > one.to + 2 {
        // In a corner between round walls the cuts show some of both legs, and their centres lie beside both lines
        let walls = [one.walls(way), other.walls(way)];
        let corner = way[one.to + 1..other.from].iter().all(|station| {
            let seen = &station.cut.walls;
            let known = seen.iter().all(|wall| walls.iter().any(|walls| walls.contains(wall)));
            known && !walls.iter().any(|walls| seen.is_subset(walls))
        });
        let lines = [one, other].iter().all(|run| matches!(run.curve, Curve::Line { .. }));
        if !(corner && lines) {
            return None;
        }
    }
    let (p, q) = (places[one.to], places[other.from]);
    let steps = (places[one.to - 1] - p).length() + (places[other.from + 1] - q).length();
    let room = 3.0 * (p - q).length() + 0.5 * steps;
    let fits = |at: &Vec3| {
        let holds = [&one.curve, &other.curve].iter().all(|curve| away(curve, *at) <= MEETS);
        holds && (*at - p).length() + (*at - q).length() <= room
    };
    let near = |a: &Vec3, b: &Vec3| {
        ((*a - p).length() + (*a - q).length()).total_cmp(&((*b - p).length() + (*b - q).length()))
    };
    let touching: Vec<Vec3> = match (&one.curve, &other.curve) {
        (Curve::Line { origin: a, direction: v }, Curve::Line { origin: b, direction: w }) => {
            nearest_places([*a, *v], [*b, *w]).map(|[a, b]| (a + b) * 0.5).into_iter().collect()
        }
        (line @ Curve::Line { .. }, circle @ Curve::Circle { frame, .. })
        | (circle @ Curve::Circle { frame, .. }, line @ Curve::Line { .. }) => {
            vec![on(circle, on(line, frame.origin))]
        }
        (Curve::Circle { frame: a, radius: r }, Curve::Circle { frame: b, .. }) => {
            // In the touching place the shared direction is square to both axes, or in one plane it lies between the centres
            let shared = a.z.cross(b.z).unit().map(|way| way.cross(a.z));
            let out = shared.filter(|_| a.z.cross(b.z).length() > 1e-9).or_else(|| (b.origin - a.origin).unit());
            out.map_or(Vec::new(), |out| vec![a.origin + out * *r, a.origin - out * *r])
        }
        _ => Vec::new(),
    };
    if let Some(at) = touching.into_iter().filter(fits).min_by(near) {
        return Some(at);
    }
    let long = 2.0 * room + 1.0;
    let whole = |curve: &Curve| match curve {
        Curve::Line { .. } => {
            let middle = curve.nearest(p);
            Segment { curve: curve.clone(), start: middle - long, end: middle + long }
        }
        _ => Segment { curve: curve.clone(), start: -PI, end: PI },
    };
    let common = curve_and_curve(&whole(&one.curve), &whole(&other.curve)).ok()?;
    let crossing = common.places.iter().map(|place| place.point).filter(fits).min_by(near);
    crossing.or_else(|| (one.to == other.from).then_some(p))
}
