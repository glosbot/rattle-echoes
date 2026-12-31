// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Faces divided by size, by angle or where a surface has a mark of its own.

use super::extent::Laid;
use super::grid::{Cuts, NEAR, at_tips, cut};
use super::plan::{Plan, sides};
use crate::exact::{Body, Loop, Side};
use crate::faces::borders;
use geom::{Curve, Frame, Segment, SplineSurface, Surface};
use num::{Error, Result, Vec3};
use std::sync::Arc;

/// A cut that would pass a corner nearer than this, in millimetres, goes through it.
const BESIDE: f64 = 0.02;
/// Cuts that make an edge shorter than this, in millimetres, are moved a little: by `STEP`, back and forth and farther each
/// time, `NUDGES` times at most.
const SHORT: f64 = 0.01;
const STEP: f64 = 0.03;
const NUDGES: usize = 7;
/// No face gets more parts than this along one direction, and all faces of a body together no more than `MOST` squared.
const MOST: usize = 2000;
/// So many times a finer grid is tried for a face whose parts are still too large.
const TRIALS: usize = 60;
/// How many lines along one parameter tell what a spline surface does along the other one.
const LINES: usize = 17;

/// What faces are divided by.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Division {
    /// No part turns by more than this angle, in radians, neither along u nor along v: a whole cylinder makes four parts for
    /// a quarter of a turn. Flat faces stay whole. A spline surface is divided evenly by how far its normal turns, and at
    /// kinks that are sharper.
    Angle(f64),
    /// No part is larger than this, in mm². The parts lie in rows and are about as wide as long.
    Area(f64),
    /// So many equal steps along u and along v, over the part of the surface that the face reaches. On a plane u runs along
    /// the longest straight edge.
    Parts([usize; 2]),
    /// Faces that go all around, such as the wall of a hole, get so many parts, from 2 on; no part has a seam. Others stay
    /// whole.
    Closed(usize),
    /// Where a spline surface or a curve bends in a kink of more than this angle, in radians.
    Kink(f64),
    /// At every knot of a spline surface: each part lies on one Bezier patch.
    Knots,
}

/// A body with divided faces.
#[derive(Clone, Debug)]
pub struct Divided {
    /// The new faces with their edges. Give it to `convert::body`: `faces::body` would join them again.
    pub body: Body,
    /// For each of its faces the number of the old face.
    pub from: Vec<u32>,
}

/// Divides the faces of a body. The parts of a face lie on the same surface, and those beside each other, on one face or on
/// two, share their edges and corners.
///
/// - Faces are cut along lines of a fixed u or v. Where such a line would pass a corner of the face, or a cut of its neighbour,
///   at less than 0.02 mm, it goes through it; and where lines would leave an edge shorter than 0.01 mm, they move by up to
///   0.2 mm. A part can turn more by as much. No part gets an area above the one that was asked for by more than a millionth.
/// - What one face needs shows on its neighbour as a corner in their common edge, and nothing else.
/// - Refused: an angle or an area that is not above 0, an area for which one face would need more than 2000 steps along one
///   direction, fewer than 2 parts for closed faces.
/// - `Missing`: a border that follows a line of the division for a part of one edge only, and rings that go through their own
///   middle.
pub fn divided(body: &Body, division: Division) -> Result<Divided> {
    check(division)?;
    check_surfaces(body)?;
    let mut body = body.clone();
    if matches!(division, Division::Area(_) | Division::Parts(_)) {
        align(&mut body);
    }
    let body = at_all_tips(&body)?;
    let loops = borders(&body)?;
    let stops: Vec<Vec<f64>> = match division {
        Division::Kink(angle) => body.edges.iter().map(|edge| bends(&edge.curve, angle)).collect(),
        _ => vec![Vec::new(); body.edges.len()],
    };
    let is_free = matches!(division, Division::Angle(_) | Division::Area(_) | Division::Parts(_) | Division::Closed(_));
    let mut nudges = vec![0.0; body.faces.len()];
    let mut best: Option<(f64, Divided)> = None;
    for trial in 1..=NUDGES {
        let cuts = cuts(&body, &loops, division, &nudges)?;
        let (parts, from) = cut(&body, &cuts, &stops)?;
        // Edges that were short before are none of ours
        let least = body.edges.iter().map(|edge| edge.curve.length()).fold(SHORT, f64::min);
        let lengths: Vec<f64> = parts.edges.iter().map(|edge| edge.curve.length()).collect();
        let shortest = lengths.iter().copied().fold(f64::INFINITY, f64::min);
        for (face, &old) in parts.faces.iter().zip(&from) {
            if sides(face).any(|side| lengths[side.edge as usize] < least) {
                nudges[old as usize] = if trial % 2 == 1 { STEP * trial as f64 } else { -STEP * trial as f64 };
            }
        }
        if best.as_ref().is_none_or(|(known, _)| shortest > *known) {
            best = Some((shortest, Divided { body: parts, from }));
        }
        if shortest >= least || !is_free {
            break;
        }
    }
    best.map(|(_, divided)| divided).ok_or_else(|| Error::broken("a division without a trial"))
}

/// Where each face is cut. One after the other: what a face does to its edges, its neighbours take over where they would cut
/// them close by.
fn cuts(body: &Body, loops: &[Vec<Vec<Side>>], division: Division, nudges: &[f64]) -> Result<Cuts> {
    let near = NEAR.max(2.0 * body.gap);
    // Faces whose corners lead come first, so that the others follow them
    let mut order: Vec<usize> = (0..body.faces.len()).collect();
    if matches!(division, Division::Angle(_) | Division::Area(_) | Division::Parts(_)) {
        let is_led = |&number: &usize| -> Result<bool> {
            let laid = Laid::new(body, &body.faces[number], &loops[number])?;
            match division {
                Division::Angle(most) => drop(by_angle(&laid, most)),
                Division::Area(most) => drop(by_area(body, number, &laid, most)?),
                Division::Parts(counts) => drop(even(&laid, counts)),
                _ => {}
            }
            Ok(laid.is_led.get())
        };
        let led: Vec<bool> = order.iter().map(is_led).collect::<Result<_>>()?;
        order.sort_by_key(|&number| !led[number]);
    }
    let mut marks: Vec<Vec<Vec3>> = vec![Vec::new(); body.edges.len()];
    let mut cuts: Cuts = vec![[Vec::new(), Vec::new()]; body.faces.len()];
    for number in order {
        let face = &body.faces[number];
        let named = |error: Error| Error { text: format!("face {number}: {}", error.text), ..error };
        let mut laid = Laid::new(body, face, &loops[number]).map_err(named)?;
        laid.nudge = nudges[number];
        let own = loops[number].iter().flatten().flat_map(|side| &marks[side.edge as usize]);
        laid.marks = own.map(|p| laid.chart.place(*p, None)).collect();
        let found = match division {
            Division::Angle(most) => by_angle(&laid, most),
            Division::Area(most) => by_area(body, number, &laid, most).map_err(named)?,
            Division::Parts(counts) => even(&laid, counts),
            Division::Closed(count) => even(&laid, laid.full.map(|full| if full { count } else { 1 })),
            Division::Kink(angle) => kinks(&laid, angle),
            Division::Knots => [0, 1].map(|axis| inner_knots(&laid, axis, 1)),
        };
        if found.iter().any(|own| !own.is_empty()) {
            let plan = Plan::new(&laid.chart, body, &laid.loops, &found, near);
            for walk in laid.loops.iter().flatten() {
                let points = plan.crossings(body, walk).map_err(named)?.into_iter().map(|t| walk.curve.point(t));
                marks[walk.side.edge as usize].extend(points);
            }
        }
        cuts[number] = found;
    }
    Ok(cuts)
}

fn check(division: Division) -> Result<()> {
    let is_size = |x: f64| x.is_finite() && x > 0.0;
    let why = match division {
        Division::Angle(angle) if !(is_size(angle) && angle >= 1e-3) => "the angle has to be 0.001 or more, in radians",
        Division::Area(area) if !is_size(area) => "the area has to be above 0",
        Division::Parts(counts) if counts.iter().any(|count| !(1..=MOST).contains(count)) => "from 1 to 2000 parts",
        Division::Closed(count) if !(2..=MOST).contains(&count) => "a closed face needs from 2 to 2000 parts",
        Division::Kink(angle) if !(angle.is_finite() && angle >= 0.0) => "the angle of a kink can not be below 0",
        _ => return Ok(()),
    };
    Err(Error::refused(format!("divided: {why}")))
}

/// Refuses surfaces on which a place does not say on which part of the surface it lies.
pub(super) fn check_surfaces(body: &Body) -> Result<()> {
    for face in &body.faces {
        if let Surface::Torus { major, minor, .. } = face.surface
            && major <= minor
        {
            return Err(Error::missing("dividing or laying out a ring that goes through its own middle", "body"));
        }
        if let Surface::Spline(spline) = &face.surface {
            spline.check().map_err(Error::refused)?;
        }
    }
    let (edges, corners) = (body.edges.len() as u32, body.corners.len() as u32);
    let is_there = |border: &Loop| match border {
        Loop::Edges(sides) => !sides.is_empty() && sides.iter().all(|side| side.edge < edges),
        Loop::Corner(corner) => *corner < corners,
    };
    let fits = body.faces.iter().flat_map(|face| &face.loops).all(is_there)
        && body.edges.iter().all(|edge| edge.start < corners && edge.end < corners);
    if fits { Ok(()) } else { Err(Error::broken("a face or an edge names something that is not there")) }
}

/// The body with corners where edges go through tips.
pub(super) fn at_all_tips(body: &Body) -> Result<Body> {
    let surfaces: Vec<Surface> = body.faces.iter().map(|face| face.surface.clone()).collect();
    let charts: Vec<_> = surfaces.iter().map(|surface| Some(super::chart::Chart::new(surface))).collect();
    at_tips(body, &charts, NEAR.max(2.0 * body.gap))
}

/// Turns the u of planes along their longest straight edge, or along x where there is none.
fn align(body: &mut Body) {
    let Body { faces, edges, .. } = body;
    for face in faces {
        let Surface::Plane { frame } = &face.surface else { continue };
        let sides = face.loops.iter().flat_map(|border| if let Loop::Edges(sides) = border { &sides[..] } else { &[] });
        let mut longest = (0.0, None);
        for side in sides {
            let edge = &edges[side.edge as usize].curve;
            if let Curve::Line { direction, .. } = edge.curve
                && edge.length() > longest.0 * (1.0 + 1e-9)
            {
                longest = (edge.length(), Some(direction));
            }
        }
        let flat = |way: Vec3| (way - frame.z * way.dot(frame.z)).unit().filter(|_| way.cross(frame.z).length() > 0.1);
        let along = longest.1.and_then(flat).or_else(|| flat(Vec3::X)).or_else(|| flat(Vec3::Y));
        if let Some(turned) = along.and_then(|x| Frame::new(frame.origin, frame.z, x)) {
            face.surface = Surface::Plane { frame: turned };
        }
    }
}

/// Values that divide a range into parts for which `reach`, a function that rises from 0, grows by the same.
fn steps(laid: &Laid, axis: usize, count: usize, reach: &dyn Fn(f64) -> f64) -> Vec<f64> {
    let [low, high] = laid.range[axis];
    let whole = reach(high);
    let first = usize::from(!laid.full[axis]);
    if count < 2 || whole <= 0.0 {
        return Vec::new();
    }
    let at = |k: usize| {
        let wanted = whole * k as f64 / count as f64;
        let (mut a, mut b) = (low, high);
        for _ in 0..60 {
            let middle = (a + b) * 0.5;
            (a, b) = if reach(middle) < wanted { (middle, b) } else { (a, middle) };
        }
        (a + b) * 0.5
    };
    (first..count).map(|k| settled(laid, axis, if k == 0 { low } else { at(k) })).collect()
}

fn even(laid: &Laid, counts: [usize; 2]) -> [Vec<f64>; 2] {
    [0, 1].map(|axis| {
        let [low, high] = laid.range[axis];
        let count = counts[axis];
        let at = |k: usize| low + (high - low) * k as f64 / count as f64;
        let first = usize::from(!laid.full[axis]);
        if count < 2 { Vec::new() } else { (first..count).map(|k| settled(laid, axis, at(k))).collect() }
    })
}

/// A cut that passes a corner of the face, or a cut of its neighbour, closely goes through it, and one that would only just touch a border keeps away from it.
fn settled(laid: &Laid, axis: usize, at: f64) -> f64 {
    let chart = &laid.chart;
    let off = |place: [f64; 2]| {
        let scale = chart.scale(place)[axis];
        (chart.beside(axis, place[axis] - at, 0.0), scale)
    };
    let middle = laid.range.map(|own| (own[0] + own[1]) * 0.5);
    let scale = chart.scale(middle)[axis].max(1e-9);
    // On a tiny face everything is close
    let width = (laid.range[axis][1] - laid.range[axis][0]) * scale;
    let beside = BESIDE.min(0.01 * width);
    let is_tip = |tip: Option<usize>| tip.is_some();
    let walks = || laid.loops.iter().flatten();
    let corners = walks().filter(|walk| !is_tip(walk.tips[0])).map(|walk| off(walk.places[0].1));
    let corners = corners.chain(laid.marks.iter().map(|place| off(*place)));
    let near = corners.filter(|(off, scale)| (off * scale).abs() < beside);
    if let Some((off, size)) = near.min_by(|a, b| a.0.abs().total_cmp(&b.0.abs())) {
        laid.is_led.set(laid.is_led.get() || (off * size).abs() > NEAR);
        return at + off;
    }
    for walk in walks() {
        for three in walk.places.windows(3) {
            let [a, b, c] = [three[0].1, three[1].1, three[2].1];
            let is_turn = (b[axis] - a[axis]) * (c[axis] - b[axis]) < 0.0;
            let (off, scale) = off(b);
            if is_turn && (off * scale).abs() < 2.0 * beside {
                let away = if off > 0.0 { -3.0 } else { 3.0 };
                return at + off + away * beside / scale;
            }
        }
    }
    at + laid.nudge.clamp(-0.05 * width, 0.05 * width) / scale
}

fn by_angle(laid: &Laid, most: f64) -> [Vec<f64>; 2] {
    let count = |turn: f64| (turn / most - 1e-9).ceil().max(1.0) as usize;
    let width = |axis: usize| laid.range[axis][1] - laid.range[axis][0];
    match laid.chart.surface() {
        Surface::Plane { .. } => [Vec::new(), Vec::new()],
        Surface::Cylinder { .. } | Surface::Cone { .. } => even(laid, [count(width(0)), 1]),
        Surface::Sphere { .. } | Surface::Torus { .. } => even(laid, [count(width(0)), count(width(1))]),
        Surface::Spline(spline) => {
            let bent = kinks(laid, most);
            [0, 1].map(|axis| {
                let mut result = bent[axis].clone();
                let [low, high] = laid.range[axis];
                let mut stops = vec![low];
                stops.extend(bent[axis].iter().copied().filter(|at| *at > low && *at < high));
                stops.push(high);
                for pair in stops.windows(2) {
                    let table = turning(laid, spline, axis, pair[0], pair[1]);
                    let turn = table[table.len() - 1].1;
                    let count = count(turn);
                    let first = usize::from(!(laid.full[axis] && pair[0] == low) || count < 2);
                    result.extend(
                        (first..count).map(|k| settled(laid, axis, place_in(&table, turn * k as f64 / count as f64))),
                    );
                }
                result
            })
        }
    }
}

/// Where a table of rising values reaches one.
fn place_in(table: &[(f64, f64)], wanted: f64) -> f64 {
    let next = table.partition_point(|(_, value)| *value < wanted).clamp(1, table.len() - 1);
    let ((a, low), (b, high)) = (table[next - 1], table[next]);
    if high > low { a + (b - a) * ((wanted - low) / (high - low)).clamp(0.0, 1.0) } else { a }
}

/// How far the normal has turned at most since the start of a range, on lines along a parameter. Between two places the
/// line counts that turns most there, so no line turns more than the table says.
fn turning(laid: &Laid, spline: &SplineSurface, axis: usize, from: f64, to: f64) -> Vec<(f64, f64)> {
    let across = laid.range[1 - axis];
    let knots = if axis == 0 { &spline.knots_u } else { &spline.knots_v };
    let count = 32 + 8 * knots.len();
    let inset = 1e-9 * (to - from);
    let normal = |at: f64, line: usize| {
        let mut place = [0.0; 2];
        // Not the borders themselves: there the surface can be a point
        let share = (line as f64 + 0.02) / (LINES as f64 - 0.96);
        (place[axis], place[1 - axis]) =
            (at.clamp(from + inset, to - inset), across[0] + (across[1] - across[0]) * share);
        let [u, v] = laid.chart.inside(place);
        spline.normal(u, v)
    };
    let mut table = vec![(from, 0.0)];
    let mut before: Vec<Option<Vec3>> = (0..LINES).map(|line| normal(from, line)).collect();
    for k in 1..=count {
        let at = from + (to - from) * k as f64 / count as f64;
        let now: Vec<Option<Vec3>> = (0..LINES).map(|line| normal(at, line)).collect();
        let turn = before.iter().zip(&now).filter_map(|(a, b)| Some(angle((*a)?, (*b)?))).fold(0.0, f64::max);
        table.push((at, table[k - 1].1 + turn));
        before = now;
    }
    table
}

fn angle(a: Vec3, b: Vec3) -> f64 {
    a.cross(b).length().atan2(a.dot(b))
}

fn by_area(body: &Body, number: usize, laid: &Laid, most: f64) -> Result<[Vec<f64>; 2]> {
    let area = laid.area()?;
    if area <= most * (1.0 + 1e-9) {
        return Ok([Vec::new(), Vec::new()]);
    }
    // How wide and how high the face is, in the middle
    let middle = [0, 1].map(|axis| (laid.range[axis][0] + laid.range[axis][1]) * 0.5);
    let scale = laid.chart.scale(middle);
    let size = [0, 1].map(|axis| (laid.range[axis][1] - laid.range[axis][0]) * scale[axis]);
    let tables = [0, 1].map(|axis| strips(laid, axis));
    let mut count = (area / most * (1.0 - 1e-9)).ceil() as usize;
    for _ in 0..TRIALS {
        let counts = grid(count, size);
        if counts.iter().any(|count| *count > MOST) {
            break;
        }
        let cuts = [0, 1].map(|axis| {
            let table = &tables[axis];
            let reach = |at: f64| {
                let next = table.partition_point(|(place, _)| *place < at).clamp(1, table.len() - 1);
                let ((a, low), (b, high)) = (table[next - 1], table[next]);
                low + (high - low) * (at - a) / (b - a)
            };
            steps(laid, axis, counts[axis], &reach)
        });
        if largest(body, number, &cuts)? <= most * (1.0 + 1e-6) {
            return Ok(cuts);
        }
        count = (count + 1).max(count + count / 10);
    }
    Err(Error::limit(format!(
        "a face of {area:.3} mm² is not divided into parts of {most} mm²: they would be too many"
    )))
}

/// How many steps along u and v make at least `count` parts that are about as wide as long.
fn grid(count: usize, size: [f64; 2]) -> [usize; 2] {
    let mut best = ([1, count], f64::INFINITY);
    for one in 1..=count.min(MOST + 1) {
        let two = count.div_ceil(one);
        let ratio = (size[0] / one as f64 / (size[1] / two as f64)).ln().abs();
        // A part too many costs as much as parts that are a tenth longer
        let cost = ratio + 3.0 * ((one * two) as f64 / count as f64 - 1.0);
        if cost < best.1 - 1e-9 {
            best = ([one, two], cost);
        }
    }
    best.0
}

/// The area up to each of many values of a parameter, over the whole width that the face reaches.
fn strips(laid: &Laid, axis: usize) -> Vec<(f64, f64)> {
    let [low, high] = laid.range[axis];
    let across = laid.range[1 - axis];
    let count = 256;
    let size = |at: f64| {
        let one = |k: usize| {
            let mut place = [0.0; 2];
            (place[axis], place[1 - axis]) = (at, across[0] + (across[1] - across[0]) * (k as f64 + 0.5) / 16.0);
            let [u, v] = laid.chart.inside(place);
            let there = laid.chart.surface().derivatives(u, v);
            there.u.cross(there.v).length()
        };
        (0..16).map(one).sum::<f64>()
    };
    let mut table = vec![(low, 0.0)];
    for k in 0..count {
        let at = |k: f64| low + (high - low) * k / count as f64;
        table.push((at(k as f64 + 1.0), table[k].1 + size(at(k as f64 + 0.5)).max(1e-300)));
    }
    table
}

/// The area of the largest part of a face with these cuts.
fn largest(body: &Body, number: usize, cuts: &[Vec<f64>; 2]) -> Result<f64> {
    let alone = Body { faces: vec![body.faces[number].clone()], shells: Vec::new(), solid: false, ..body.clone() };
    let (parts, _) = cut(&alone, &vec![cuts.clone()], &vec![Vec::new(); body.edges.len()])?;
    let loops = borders(&parts)?;
    let mut most: f64 = 0.0;
    for (face, loops) in parts.faces.iter().zip(&loops) {
        most = most.max(Laid::new(&parts, face, loops)?.area()?);
    }
    Ok(most)
}

/// The knots inside of the range of a face that count at least `times`. Where the surface closes, its beginning is one.
fn inner_knots(laid: &Laid, axis: usize, times: usize) -> Vec<f64> {
    let Surface::Spline(spline) = laid.chart.surface() else { return Vec::new() };
    let (knots, (first, last)) =
        if axis == 0 { (&spline.knots_u, spline.domain_u()) } else { (&spline.knots_v, spline.domain_v()) };
    let period = laid.chart.period[axis];
    let [low, high] = laid.range[axis];
    let mut found: Vec<f64> = distinct(knots, times).into_iter().filter(|at| *at > first && *at < last).collect();
    if period > 0.0 {
        found.push(first);
    }
    let slack = 1e-9 * (last - first);
    let is_inside = |at: f64| {
        let copies = if period > 0.0 { [-1.0, 0.0, 1.0].map(|copy| at + copy * period) } else { [at; 3] };
        laid.full[axis] || copies.iter().any(|at| *at > low + slack && *at < high - slack)
    };
    found.retain(|at| is_inside(*at));
    found
}

/// The knots that count at least `times`.
fn distinct(knots: &[f64], times: usize) -> Vec<f64> {
    knots.chunk_by(|a, b| a == b).filter(|same| same.len() >= times).map(|same| same[0]).collect()
}

fn kinks(laid: &Laid, most: f64) -> [Vec<f64>; 2] {
    let Surface::Spline(spline) = laid.chart.surface() else { return [Vec::new(), Vec::new()] };
    [0, 1].map(|axis| {
        let degree = if axis == 0 { spline.degree_u } else { spline.degree_v };
        let (first, last) = if axis == 0 { spline.domain_u() } else { spline.domain_v() };
        let across = laid.range[1 - axis];
        let step = 1e-9 * (last - first);
        let bends = |at: &f64| {
            let normal = |at: f64, k: usize| {
                let mut place = [0.0; 2];
                (place[axis], place[1 - axis]) = (at, across[0] + (across[1] - across[0]) * (k as f64 + 0.5) / 16.0);
                let [u, v] = laid.chart.inside(place);
                spline.normal(u, v)
            };
            let turn = |k: usize| Some(angle(normal(at - step, k)?, normal(at + step, k)?));
            (0..16).filter_map(turn).fold(0.0, f64::max) > most.max(1e-6)
        };
        // Where a surface closes its first knots say nothing
        inner_knots(laid, axis, degree).into_iter().filter(bends).collect()
    })
}

/// The knots of the curve of an edge between its ends that count at least `times`.
fn knots_of(curve: &Segment, times: usize) -> Vec<f64> {
    let Curve::Spline(spline) = &curve.curve else { return Vec::new() };
    let (low, high) = (curve.start.min(curve.end), curve.start.max(curve.end));
    distinct(&spline.knots, times).into_iter().filter(|at| *at > low && *at < high).collect()
}

fn bends(curve: &Segment, most: f64) -> Vec<f64> {
    let Curve::Spline(spline) = &curve.curve else { return Vec::new() };
    let step = 1e-9 * (curve.end - curve.start).abs();
    let turn =
        |at: f64| Some(angle(spline.derivatives(at - step)[1].unit()?, spline.derivatives(at + step)[1].unit()?));
    let is_kink = |at: &f64| turn(*at).is_some_and(|turn| turn > most.max(1e-6));
    knots_of(curve, spline.degree).into_iter().filter(is_kink).collect()
}

/// The same surface in its own `Arc`, cut down to a range.
pub(super) fn piece(spline: &SplineSurface, u: (f64, f64), v: (f64, f64)) -> Surface {
    Surface::Spline(Arc::new(spline.piece(u, v)))
}
