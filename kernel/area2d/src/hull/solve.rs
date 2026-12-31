// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Bridges that touch curves, and the check that nothing lies outside.

use super::OUTSIDE;
use super::samples::{Cloud, Source};
use crate::Border;
use crate::flat::flat;
use geom::Curve;
use num::{Result, Vec2};

/// The end of a bridge: a place on a curve where the bridge touches, or a fixed point.
#[derive(Clone, Copy)]
pub struct End {
    pub on: Option<(usize, f64)>,
    pub at: Vec2,
}

/// The straight piece of the hull from corner `from` to corner `to`, moved until it touches the curves at its ends.
pub fn bridge(cloud: &Cloud, from: usize, to: usize) -> [End; 2] {
    let options = |corner: usize| {
        let c = &cloud.corners[corner];
        let fixed = End { on: None, at: c.at };
        let curves = c.on.iter().filter(|w| !cloud.sources[w.0].is_line());
        let ends = curves.map(|&(s, i)| (End { on: Some((s, cloud.sources[s].stops[i])), at: c.at }, i));
        let mut all: Vec<(End, usize)> = ends.collect();
        all.push((fixed, 0));
        all
    };
    let mut best: Option<([End; 2], f64, usize)> = None;
    for &(a, i) in &options(from) {
        for &(b, j) in &options(to) {
            let start = [a, b];
            let steps = [(a, i), (b, j)].map(|(e, i)| e.on.map_or(0.0, |(s, _)| cloud.sources[s].step(i)));
            let Some(found) = newton(cloud, start, steps) else { continue };
            let free = found.iter().filter(|e| e.on.is_some()).count();
            let outside = violation(cloud, found);
            let better = match best {
                None => true,
                Some((_, o, f)) => {
                    let (now, before) = (outside <= OUTSIDE, o <= OUTSIDE);
                    if now != before {
                        now
                    } else if now {
                        free > f
                    } else {
                        outside < o
                    }
                }
            };
            if better {
                best = Some((found, outside, free));
            }
        }
    }
    // The fixed points at both ends are always among the options.
    best.map_or([from, to].map(|c| End { on: None, at: cloud.corners[c].at }), |b| b.0)
}

/// Both ends moved until the line between them touches their curves. `None` when this does not come to a place nearby.
fn newton(cloud: &Cloud, start: [End; 2], steps: [f64; 2]) -> Option<[End; 2]> {
    if start.iter().all(|e| e.on.is_none()) {
        return Some(start);
    }
    let mut ends = start;
    for _ in 0..60 {
        let d = ends[1].at - ends[0].at;
        if d.length() <= OUTSIDE {
            // A bridge of no length is right only where two curves touch: not where they cross, and not where both
            // ends run together on one curve.
            let touch = match ends.map(|e| e.on) {
                [Some((s, t)), Some((r, u))] if s != r => {
                    let (v, w) = (cloud.sources[s].derivatives(t)[1], cloud.sources[r].derivatives(u)[1]);
                    v.cross(w).abs() <= 1e-6 * v.length() * w.length()
                }
                _ => false,
            };
            return touch.then_some(ends);
        }
        let here = ends.map(|e| e.on.map(|(s, t)| cloud.sources[s].derivatives(t)));
        let mut f = [0.0; 2];
        let mut j = [[0.0; 2]; 2];
        for k in 0..2 {
            if let Some([_, v, a]) = here[k] {
                f[k] = d.cross(v);
                j[k][k] = d.cross(a);
                if let Some([_, w, _]) = here[1 - k] {
                    let sign = if k == 0 { 1.0 } else { -1.0 };
                    j[k][1 - k] = sign * w.cross(v);
                }
            }
        }
        let free = [here[0].is_some(), here[1].is_some()];
        let delta = match free {
            [true, true] => {
                let det = j[0][0] * j[1][1] - j[0][1] * j[1][0];
                [(-f[0] * j[1][1] + f[1] * j[0][1]) / det, (-f[1] * j[0][0] + f[0] * j[1][0]) / det]
            }
            [true, false] => [-f[0] / j[0][0], 0.0],
            _ => [0.0, -f[1] / j[1][1]],
        };
        if !delta.iter().all(|x| x.is_finite()) {
            return None;
        }
        let mut moved: f64 = 0.0;
        for k in 0..2 {
            let Some((s, t)) = ends[k].on else { continue };
            let source = &cloud.sources[s];
            let most = 1.5 * steps[k];
            let next = source.within(t + delta[k].clamp(-most, most));
            let speed = here[k].map_or(0.0, |h| h[1].length());
            moved = moved.max((next - t).abs() * speed);
            ends[k] = End { on: Some((s, next)), at: source.point(next) };
        }
        if moved <= 1e-11 {
            return settled(cloud, ends, start, steps);
        }
    }
    None
}

/// Are the free ends where the bridge touches, and near where they began?
fn settled(cloud: &Cloud, ends: [End; 2], start: [End; 2], steps: [f64; 2]) -> Option<[End; 2]> {
    let d = ends[1].at - ends[0].at;
    for k in 0..2 {
        let (Some((s, t)), Some((_, t0))) = (ends[k].on, start[k].on) else { continue };
        let source = &cloud.sources[s];
        let v = source.derivatives(t)[1];
        let sine = d.cross(v).abs() / (d.length() * v.length());
        if (t - t0).abs() > 4.0 * steps[k] || !(sine <= 1e-7) {
            return None;
        }
    }
    Some(ends)
}

/// How far the dense points lie outside the line through a bridge, to the right of its way.
fn violation(cloud: &Cloud, ends: [End; 2]) -> f64 {
    let d = ends[1].at - ends[0].at;
    let length = d.length();
    if length <= OUTSIDE {
        return 0.0;
    }
    let normal = Vec2::new(d.y, -d.x) / length;
    cloud.ring.iter().map(|&c| (cloud.corners[c].at - ends[0].at).dot(normal)).fold(0.0, f64::max)
}

/// The largest of `dot(p - from, normal)` over one curve: the dense points, then Newton around the best of them.
fn support(source: &Source, from: Vec2, normal: Vec2) -> f64 {
    let along = |t: f64| (source.point(t) - from).dot(normal);
    let (mut best, mut place) = (f64::NEG_INFINITY, 0);
    for (i, &t) in source.stops.iter().enumerate() {
        let value = along(t);
        if value > best {
            (best, place) = (value, i);
        }
    }
    if source.is_line() {
        return best;
    }
    let step = source.step(place);
    let mut t = source.stops[place];
    for _ in 0..40 {
        let [_, v, a] = source.derivatives(t);
        let next = -v.dot(normal) / a.dot(normal);
        if !next.is_finite() {
            break;
        }
        let next = source.within(t + next.clamp(-step, step));
        if next == t {
            break;
        }
        t = next;
        best = best.max(along(t));
    }
    best
}

/// Does nothing lie outside this border? Looked at in the middle and near the ends of every piece.
pub fn holds(cloud: &Cloud, border: &Border) -> Result<bool> {
    for (_, segment) in border {
        let places: &[f64] =
            if matches!(segment.curve, Curve::Line { .. }) { &[0.5] } else { &[0.01, 0.3, 0.5, 0.7, 0.99] };
        for &share in places {
            let t = segment.start + (segment.end - segment.start) * share;
            let [p, v, _] = segment.curve.derivatives(t).map(flat);
            let way = if segment.end >= segment.start { v } else { -v };
            let Some(way) = way.unit() else { continue };
            let normal = Vec2::new(way.y, -way.x);
            let outside = |q: Vec2| (q - p).dot(normal) > 2.0 * OUTSIDE;
            if cloud.corners.iter().any(|c| outside(c.at)) {
                return Ok(false);
            }
            if cloud.sources.iter().any(|s| support(s, p, normal) > 2.0 * OUTSIDE) {
                return Ok(false);
            }
        }
    }
    Ok(true)
}
