// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The pieces of a hull, from the hull of the dense points and the touching places of its bridges.

use super::samples::Cloud;
use super::solve::{End, bridge};
use super::{BRIDGE, OUTSIDE};
use crate::Border;
use geom::{Curve, Segment};
use num::{Error, Result, Vec2, Vec3};
use std::f64::consts::{PI, TAU};

/// A stretch of the hull along one curve, from one corner to another, rising (`sign` 1) or falling (-1).
struct Run {
    source: usize,
    sign: f64,
    from: usize,
    to: usize,
    /// How far the parameter goes over the dense points.
    over: f64,
}

/// What stands between two corners of the ring: a curve or nothing, for a bridge.
enum Part {
    Run(Run),
    Bridge(usize, usize),
}

pub fn border(cloud: &Cloud) -> Result<Border> {
    let parts = parts(cloud);
    let Some(first) = parts.iter().position(|p| matches!(p, Part::Bridge(..))) else {
        return whole(cloud, &parts);
    };
    // Each bridge with the runs that follow it.
    let mut groups: Vec<(usize, usize, Vec<&Run>)> = Vec::new();
    for k in 0..parts.len() {
        match &parts[(first + k) % parts.len()] {
            Part::Bridge(a, b) => groups.push((*a, *b, Vec::new())),
            Part::Run(run) => {
                if let Some(group) = groups.last_mut() {
                    group.2.push(run);
                }
            }
        }
    }
    let ends: Vec<[End; 2]> = groups.iter().map(|g| bridge(cloud, g.0, g.1)).collect();
    let mut border = Vec::new();
    for (k, (_, corner, runs)) in groups.iter().enumerate() {
        let [start, end] = ends[k];
        straight(cloud, start.at, end.at, &mut border)?;
        let next = ends[(k + 1) % ends.len()];
        let next_corner = groups[(k + 1) % groups.len()].0;
        between(
            cloud,
            (end, *corner, end.at - start.at),
            (next[0], next_corner, next[1].at - next[0].at),
            runs,
            &mut border,
        );
    }
    Ok(joined(border))
}

fn parts(cloud: &Cloud) -> Vec<Part> {
    let n = cloud.ring.len();
    let mut parts: Vec<Part> = Vec::new();
    let mut last = None;
    for k in 0..n {
        let (from, to) = (cloud.ring[k], cloud.ring[(k + 1) % n]);
        let found = cloud.along(from, to, last);
        last = found.map(|f| f.0);
        let Some((s, sign)) = found else {
            parts.push(Part::Bridge(from, to));
            continue;
        };
        let source = &cloud.sources[s];
        let place = |c: usize| source.stops[cloud.place_of(c, s).unwrap_or(0)];
        let mut over = (place(to) - place(from)) * sign;
        if source.periodic {
            over = over.rem_euclid(TAU);
        }
        match parts.last_mut() {
            Some(Part::Run(run)) if run.source == s && run.sign == sign && run.to == from => {
                run.to = to;
                run.over += over;
            }
            _ => parts.push(Part::Run(Run { source: s, sign, from, to, over })),
        }
    }
    // The first and the last run can be one.
    if parts.len() > 1 {
        let joins = match (parts.last(), parts.first()) {
            (Some(Part::Run(a)), Some(Part::Run(b))) => a.source == b.source && a.sign == b.sign && a.to == b.from,
            _ => false,
        };
        if joins
            && let Some(Part::Run(end)) = parts.pop()
            && let Some(Part::Run(start)) = parts.first_mut()
        {
            start.from = end.from;
            start.over += end.over;
        }
    }
    parts
}

/// A hull without bridges: curves alone go around.
fn whole(cloud: &Cloud, parts: &[Part]) -> Result<Border> {
    let mut border = Vec::new();
    for part in parts {
        let Part::Run(run) = part else { continue };
        let source = &cloud.sources[run.source];
        if source.periodic && parts.len() == 1 {
            let given = &source.segment;
            let same = (given.end - given.start) * run.sign > 0.0;
            border.push((source.number, if same { given.clone() } else { given.reversed() }));
            return Ok(border);
        }
        let start = source.stops[cloud.place_of(run.from, run.source).unwrap_or(0)];
        let segment = Segment { curve: source.segment.curve.clone(), start, end: start + run.sign * run.over };
        border.push((source.number, segment));
    }
    if border.is_empty() {
        return Err(Error::broken("a convex hull without pieces"));
    }
    Ok(joined(border))
}

/// The curves from the end of one bridge to the start of the next.
fn between(
    cloud: &Cloud,
    (from, corner, way): (End, usize, Vec2),
    (to, next, next_way): (End, usize, Vec2),
    runs: &[&Run],
    border: &mut Border,
) {
    let stop = |s: usize, c: usize| cloud.place_of(c, s).map(|i| cloud.sources[s].stops[i]);
    // A piece of curve `s` with no dense points between: the way is that of the bridge there.
    let short = |s: usize, a: f64, b: f64, along: Vec2, border: &mut Border| {
        let source = &cloud.sources[s];
        let at = if source.derivatives(a)[1].dot(along) >= 0.0 { 1.0 } else { -1.0 };
        let mut over = (b - a) * at;
        if source.periodic {
            over = (over + 0.5).rem_euclid(TAU) - 0.5;
        }
        push(cloud, s, a, a + at * over, border);
    };
    if runs.is_empty() {
        match (from.on, to.on) {
            (Some((s, a)), Some((t, b))) if s == t => short(s, a, b, way, border),
            _ => {
                if let Some((s, a)) = from.on
                    && let Some(b) = stop(s, corner)
                {
                    short(s, a, b, way, border);
                }
                if let Some((s, b)) = to.on
                    && let Some(a) = stop(s, next)
                {
                    short(s, a, b, next_way, border);
                }
            }
        }
        return;
    }
    let last = runs.len() - 1;
    if let Some((s, a)) = from.on
        && runs[0].source != s
        && let Some(b) = stop(s, corner)
    {
        short(s, a, b, way, border);
    }
    for (k, run) in runs.iter().enumerate() {
        let source = &cloud.sources[run.source];
        let mut start = stop(run.source, run.from).unwrap_or(source.low);
        let mut over = run.over;
        // How far a touching place lies from the dense point, the short way round.
        let off = |t: f64, at: f64| if source.periodic { (t - at + PI).rem_euclid(TAU) - PI } else { t - at };
        if k == 0
            && let Some((s, a)) = from.on
            && s == run.source
        {
            let by = off(a, start);
            start += by;
            over -= by * run.sign;
        }
        if k == last
            && let Some((s, b)) = to.on
            && s == run.source
        {
            let end = stop(s, run.to).unwrap_or(source.high);
            over += off(b, end) * run.sign;
        }
        push(cloud, run.source, start, start + run.sign * over, border);
    }
    if let Some((s, b)) = to.on
        && runs[last].source != s
        && let Some(a) = stop(s, next)
    {
        short(s, a, b, next_way, border);
    }
}

fn push(cloud: &Cloud, source: usize, start: f64, end: f64, border: &mut Border) {
    let source = &cloud.sources[source];
    let segment = Segment { curve: source.segment.curve.clone(), start, end };
    if (segment.end_point() - segment.start_point()).length() > 1e-9 || segment.length() > 1e-6 {
        border.push((source.number, segment));
    }
}

/// A straight piece of the hull. Given lines that lie on it keep their numbers.
fn straight(cloud: &Cloud, a: Vec2, b: Vec2, border: &mut Border) -> Result<()> {
    let way = b - a;
    let length = way.length();
    if length <= 1e-9 {
        return Ok(());
    }
    let unit = way / length;
    // Where along the bridge a point lies, when it lies on it.
    let on = |p: Vec2| {
        let (s, off) = ((p - a).dot(unit), unit.cross(p - a));
        (off.abs() <= OUTSIDE && s >= -OUTSIDE && s <= length + OUTSIDE).then_some(s.clamp(0.0, length))
    };
    let mut lines: Vec<(f64, f64, u32, Segment)> = Vec::new();
    for source in cloud.sources.iter().filter(|s| s.is_line()) {
        let (p, q) = (source.point(source.segment.start), source.point(source.segment.end));
        let (Some(s), Some(t)) = (on(p), on(q)) else { continue };
        let segment = if s <= t { source.segment.clone() } else { source.segment.reversed() };
        lines.push((s.min(t), s.max(t), source.number, segment));
    }
    lines.sort_by(|x, y| x.0.total_cmp(&y.0).then(y.1.total_cmp(&x.1)));
    let mut here = 0.0;
    let bridge = |from: f64, to: f64, border: &mut Border| {
        let (p, q) = (a + unit * from, a + unit * to);
        let (p, q) = (Vec3::new(p.x, p.y, 0.0), Vec3::new(q.x, q.y, 0.0));
        if let Some(direction) = (q - p).unit() {
            let curve = Curve::Line { origin: p, direction };
            border.push((BRIDGE, Segment { curve, start: 0.0, end: (q - p).length() }));
        }
    };
    for (s, t, number, segment) in lines {
        if s < here - OUTSIDE || t - s <= OUTSIDE {
            continue;
        }
        if s - here > OUTSIDE {
            bridge(here, s, border);
        }
        border.push((number, segment));
        here = t;
    }
    if length - here > OUTSIDE {
        bridge(here, length, border);
    }
    Ok(())
}

/// Neighbouring pieces of one curve become one.
fn joined(border: Border) -> Border {
    let mut out: Border = Vec::new();
    let goes_on = |a: &(u32, Segment), b: &(u32, Segment)| {
        let (s, t) = (&a.1, &b.1);
        let way = (s.end - s.start) * (t.end - t.start) > 0.0;
        let period = s.curve.period().is_some();
        let gap = if period { (t.start - s.end + PI).rem_euclid(TAU) - PI } else { t.start - s.end };
        a.0 == b.0
            && s.curve == t.curve
            && !matches!(s.curve, Curve::Line { .. })
            && way
            && gap.abs() < 1e-9
            && (!period || (s.end - s.start + t.end - t.start).abs() <= TAU + 1e-9)
    };
    for piece in border {
        match out.last_mut() {
            Some(last) if goes_on(last, &piece) => last.1.end += piece.1.end - piece.1.start,
            _ => out.push(piece),
        }
    }
    if out.len() > 1 && goes_on(&out[out.len() - 1], &out[0]) {
        let end = out.pop().map(|p| p.1.end - p.1.start).unwrap_or(0.0);
        out[0].1.start -= end;
    }
    out
}
