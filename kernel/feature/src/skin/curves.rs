// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Curves for the same piece of an outline in all sections: with one degree, one set of knots and one set of weights, so
//! that a surface can run through them.

use super::matching::{Stop, Track};
use super::ring::Side;
use geom::Spline;
use num::{Error, Result, Vec3};

/// Outlines that no common spline describes exactly are followed within this distance, in millimetres: a hundredth of
/// what facets may be off. The round corners in Fusion's lofted rings (see `skin`) are off by up to 0.0014 mm.
pub(crate) const FOLLOW: f64 = 1e-5;
/// Places where pieces of outlines begin that are closer together than this, in millimetres, get one node: so far beside
/// a jump of the curvature k a curve is off by k times the square of it.
const MARK: f64 = 1e-4;
/// Nodes between 0 and 1 closer than this are one.
const SAME_NODE: f64 = 1e-9;
/// After so many rounds the strips of a skin that comes back turned have to agree about their nodes.
const ROUNDS: usize = 32;

/// For each section the curve through all strips of a run, None where the skin is a point. `ends` are the places
/// between 0 and 1 where the strips begin and end. `whole` says that the last strip goes over into the first one.
/// `even` curves do not change their speed where one strip goes over into the next one.
pub(crate) fn curves(
    track: &Track,
    run: &[usize],
    whole: bool,
    ends: &[f64],
    even: bool,
) -> Result<Vec<Option<Spline>>> {
    let parts = match exact(track, run, whole).filter(|_| !even) {
        Some(parts) => parts,
        None => followed(track, run, whole, &[0.0, 1.0])?.0,
    };
    Ok((0..track.stops.len())
        .map(|section| parts.iter().map(|part| part[section].clone()).collect::<Option<Vec<Spline>>>())
        .map(|parts| parts.map(|parts| joined(&parts, ends)))
        .collect())
}

/// The curves of each strip for itself. Where the skin comes back turned, a strip goes on as another one, and then
/// both have the same curve there.
pub(super) fn single(track: &Track) -> Result<Vec<Vec<Option<Spline>>>> {
    let count = track.strips.len();
    let one = |mut parts: Vec<Vec<Option<Spline>>>| parts.remove(0);
    let own: Vec<Option<Vec<Option<Spline>>>> = (0..count).map(|k| exact(track, &[k], false).map(one)).collect();
    if track.turn.is_none() {
        let known = |(k, own): (usize, Option<_>)| {
            own.map_or_else(|| Ok(one(followed(track, &[k], false, &[0.0, 1.0])?.0)), Ok)
        };
        return own.into_iter().enumerate().map(known).collect();
    }
    if let Some(all) = own.into_iter().collect::<Option<Vec<_>>>() {
        return Ok(all);
    }
    let mut nodes = vec![0.0, 1.0];
    for _ in 0..ROUNDS {
        let mut needed = nodes.clone();
        let mut all = Vec::new();
        for k in 0..count {
            let (parts, own) = followed(track, &[k], false, &nodes)?;
            needed = merged(needed.into_iter().chain(own).collect(), SAME_NODE);
            all.push(one(parts));
        }
        if needed.len() == nodes.len() {
            return Ok(all);
        }
        nodes = needed;
    }
    Err(too_rough())
}

/// Do the pieces of a run meet smoothly behind piece k? The last one meets the first one when the outline is closed.
fn meets(run: &[usize], whole: bool, k: usize) -> bool {
    k + 1 < run.len() || whole
}

/// For each strip of a run and each section the curve itself, when the curves of all sections have the same degree,
/// knots and weights. None as well when the surface would get a crease: where one piece goes over into the next one,
/// both may run at different speeds, but in all sections with the same ratio.
fn exact(track: &Track, run: &[usize], whole: bool) -> Option<Vec<Vec<Option<Spline>>>> {
    let mut parts = Vec::new();
    for &strip in run {
        let mut curves: Vec<Option<Spline>> = Vec::new();
        for (section, stop) in track.stops.iter().enumerate() {
            let Stop::Ring(ring) = stop else {
                curves.push(None);
                continue;
            };
            if track.is_shut(section, strip) {
                curves.push(None);
                continue;
            }
            let (from, to) = track.strips[strip].ends[section];
            let mut curve = evened(&ring.stretch(from, to)?.to_spline());
            curve.points.iter_mut().for_each(|point| *point = ring.place.point(*point));
            if let Some(first) = curves.iter().flatten().next() {
                let near = |a: &[f64], b: &[f64], off: f64| {
                    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| (a - b).abs() <= off)
                };
                if first.degree != curve.degree
                    || !near(&first.knots, &curve.knots, 1e-9)
                    || !near(&first.weights, &curve.weights, 1e-12)
                {
                    return None;
                }
                (curve.knots, curve.weights) = (first.knots.clone(), first.weights.clone());
            }
            curves.push(Some(curve));
        }
        parts.push(curves);
    }
    for k in (0..run.len()).filter(|&k| meets(run, whole, k)) {
        let next = (k + 1) % run.len();
        let mut known: Option<f64> = None;
        for (one, two) in parts[k].iter().zip(&parts[next]) {
            if let (Some(one), Some(two)) = (one, two) {
                let ratio = one.derivatives(1.0)[1].length() / two.derivatives(0.0)[1].length();
                let first = *known.get_or_insert(ratio);
                let same = (ratio - first).abs() <= 1e-9 * first;
                if !same {
                    return None;
                }
            }
        }
    }
    Some(parts)
}

/// The same curve with knots from 0 to 1, whole at both ends.
pub(crate) fn evened(curve: &Spline) -> Spline {
    let (first, last) = curve.domain();
    let mut result = curve.piece(first, last);
    for knot in &mut result.knots {
        *knot = (*knot - first) / (last - first);
    }
    result
}

/// For each section the curves of all strips, and the nodes that they have.
type Followed = (Vec<Vec<Option<Spline>>>, Vec<f64>);

/// The same with curves of degree 3 that follow the outlines and run on smoothly from piece to piece. Each of them has
/// at least the nodes of `least`, places between 0 and 1; the nodes of all of them come back, too.
///
/// Where a line of an outline goes over into an arc, its curvature jumps, and one cubic step over that place misses it by
/// as much as the square of the step. So the curves of all sections get a node where a piece begins in any of them, and
/// between two such nodes they have as many even steps as they need there.
fn followed(track: &Track, run: &[usize], whole: bool, least: &[f64]) -> Result<Followed> {
    let sections = track.stops.len();
    let long = |k: usize, section: usize| {
        let (from, to) = track.strips[run[k]].ends[section];
        to - from
    };
    // How fast the curves run where piece k ends, in millimetres per unit of u. At this speed both pieces beside the
    // place run forward all the way.
    let speed = |k: usize, section: usize| {
        let next = (k + 1) % run.len();
        let (one, two) =
            (long(k, section) / track.strips[run[k]].share, long(next, section) / track.strips[run[next]].share);
        2.0 * one * two / (one + two)
    };
    let mut parts = Vec::new();
    let mut all = least.to_vec();
    for (k, &strip) in run.iter().enumerate() {
        let share = track.strips[strip].share;
        let paces: Vec<Pace> = (0..sections)
            .map(|section| {
                let long = long(k, section);
                let before =
                    if k > 0 || whole { speed((k + run.len() - 1) % run.len(), section) * share } else { long };
                let behind = if meets(run, whole, k) { speed(k, section) * share } else { long };
                Pace { long, start: before, end: behind }
            })
            .collect();
        let has_curve =
            |section: usize| !matches!(track.stops[section], Stop::Point(_)) && !track.is_shut(section, strip);
        let mut marks = least.to_vec();
        let mut shortest = f64::INFINITY;
        for (section, pace) in paces.iter().enumerate().filter(|(section, _)| has_curve(*section)) {
            marks.extend(begins(track, section, strip).into_iter().map(|share| pace.when(share)));
            shortest = shortest.min(pace.long);
        }
        let marks = merged(marks, (MARK / shortest).clamp(SAME_NODE, 0.01));
        let mut nodes = vec![0.0];
        for ends in marks.windows(2) {
            let mut steps = 1;
            let place = |i: usize, steps: usize| {
                if i == steps { ends[1] } else { ends[0] + (ends[1] - ends[0]) * i as f64 / steps as f64 }
            };
            let fits = |steps: usize| {
                paces.iter().enumerate().filter(|(section, _)| has_curve(*section)).all(|(section, pace)| {
                    (0..steps)
                        .all(|i| step(track, section, strip, pace, [place(i, steps), place(i + 1, steps)]).is_some())
                })
            };
            while !fits(steps) {
                steps *= 2;
                if steps > 4096 {
                    return Err(too_rough());
                }
            }
            nodes.extend((1..=steps).map(|i| place(i, steps)));
        }
        let curve = |section: usize| match has_curve(section) {
            true => follow(track, section, strip, &paces[section], &nodes).map(Some).ok_or_else(too_rough),
            false => Ok(None),
        };
        parts.push((0..sections).map(curve).collect::<Result<Vec<_>>>()?);
        all = merged(all.into_iter().chain(nodes).collect(), SAME_NODE);
    }
    Ok((parts, all))
}

fn too_rough() -> Error {
    Error::limit(format!("an outline is too rough to be followed within {FOLLOW} mm"))
}

/// Places between 0 and 1 in their order, one for those closer together than `near`. The ends stay.
fn merged(mut places: Vec<f64>, near: f64) -> Vec<f64> {
    places.sort_by(f64::total_cmp);
    let mut result = vec![0.0];
    result.extend(places.into_iter().filter(|&place| place > near && place < 1.0 - near));
    result.dedup_by(|next, before| *next - *before <= near);
    result.push(1.0);
    result
}

/// Where pieces of an outline begin inside a strip, as parts of its length.
fn begins(track: &Track, section: usize, strip: usize) -> Vec<f64> {
    let Stop::Ring(ring) = &track.stops[section] else { return Vec::new() };
    let (from, to) = track.strips[strip].ends[section];
    let part = |piece: &super::ring::Piece| {
        let place = if ring.closed { from + (piece.from - from).rem_euclid(ring.length) } else { piece.from };
        (place - from) / (to - from)
    };
    ring.pieces.iter().map(part).filter(|part| *part > 0.0 && *part < 1.0).collect()
}

/// How a curve runs along a piece of an outline: its length, and the speed at both ends when the whole takes one unit.
struct Pace {
    long: f64,
    start: f64,
    end: f64,
}

impl Pace {
    /// The share of the length behind the place t between 0 and 1, and the speed there.
    fn at(&self, t: f64) -> (f64, f64) {
        let (start, end) = (self.start / self.long, self.end / self.long);
        let bend = start + end - 2.0;
        let share = t * (start + t * (3.0 - 2.0 * start - end + t * bend));
        let speed = start + t * (2.0 * (3.0 - 2.0 * start - end) + 3.0 * t * bend);
        (share.clamp(0.0, 1.0), speed.max(0.0))
    }

    /// The place t at which a share of the length lies behind.
    fn when(&self, share: f64) -> f64 {
        if self.start == self.long && self.end == self.long {
            return share;
        }
        let (mut low, mut high) = (0.0, 1.0);
        for _ in 0..50 {
            let half = (low + high) / 2.0;
            if self.at(half).0 < share { low = half } else { high = half }
        }
        (low + high) / 2.0
    }
}

/// The point at t between 0 and 1 of a curve with four control points.
pub(crate) fn cubic(points: &[Vec3; 4], t: f64) -> Vec3 {
    let s = 1.0 - t;
    points[0] * (s * s * s) + points[1] * (3.0 * s * s * t) + points[2] * (3.0 * s * t * t) + points[3] * (t * t * t)
}

/// One cubic step of a curve from one place to another one, with the right direction at both. None when it is too far
/// from the outline.
fn step(track: &Track, section: usize, strip: usize, pace: &Pace, [from, to]: [f64; 2]) -> Option<[Vec3; 4]> {
    let at = |t: f64, side: Side| {
        let (share, speed) = pace.at(t);
        let (point, way) = track.beside(section, strip, share, side);
        (point, way * speed)
    };
    let (one, two) = (at(from, Side::Ahead), at(to, Side::Behind));
    let third = (to - from) / 3.0;
    let piece = [one.0, one.0 + one.1 * third, two.0 - two.1 * third, two.0];
    for quarter in 1..4 {
        let t = quarter as f64 / 4.0;
        let near = cubic(&piece, t);
        let (point, way) = at(from + (to - from) * t, Side::Ahead);
        let off = near - point;
        let along = way.unit().map_or(0.0, |way| off.dot(way));
        // Beside the outline it must be exact; to run a little ahead of it changes nothing
        if (off.dot(off) - along * along).max(0.0).sqrt() > FOLLOW || along.abs() > 100.0 * FOLLOW {
            return None;
        }
    }
    Some(piece)
}

/// The curve through the nodes with the right direction at each. None when it is too far from the outline.
fn follow(track: &Track, section: usize, strip: usize, pace: &Pace, nodes: &[f64]) -> Option<Spline> {
    let mut points = vec![track.at(section, strip, 0.0).0];
    let mut knots = vec![0.0; 4];
    for ends in nodes.windows(2) {
        let [_, one, two, last] = step(track, section, strip, pace, [ends[0], ends[1]])?;
        points.extend([one, two]);
        if ends[1] < 1.0 {
            knots.extend([ends[1]; 2]);
        } else {
            points.push(last);
        }
    }
    knots.extend([1.0; 4]);
    Some(Spline { degree: 3, knots, points, weights: Vec::new() })
}

/// Curves with knots from 0 to 1, one behind the other between the ends of their pieces.
fn joined(parts: &[Spline], ends: &[f64]) -> Spline {
    let degree = parts.iter().map(|part| part.degree).max().unwrap_or(1);
    let weighted = parts.iter().any(|part| !part.weights.is_empty());
    let mut result = Spline { degree, knots: vec![ends[0]; degree + 1], points: Vec::new(), weights: Vec::new() };
    for (k, part) in parts.iter().enumerate() {
        let part = part.raised(degree);
        let (from, to) = (ends[k], ends[k + 1]);
        let inner = &part.knots[degree + 1..part.knots.len() - degree - 1];
        result.knots.extend(inner.iter().map(|knot| from + (to - from) * knot));
        result.knots.extend(vec![to; if k + 1 < parts.len() { degree } else { degree + 1 }]);
        // The first point is the last one of the part before
        let skip = if k == 0 { 0 } else { 1 };
        result.points.extend_from_slice(&part.points[skip..]);
        if weighted {
            let own = if part.weights.is_empty() { vec![1.0; part.points.len()] } else { part.weights.clone() };
            let factor = result.weights.last().map_or(1.0, |last| last / own[0]);
            result.weights.extend(own[skip..].iter().map(|weight| weight * factor));
        }
    }
    result
}
