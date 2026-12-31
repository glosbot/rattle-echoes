// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Faces laid out in u and v, as files want them that give each edge a curve on its surface.
//!
//! Along a border every edge gets a curve in u and v with the parameter of the edge itself, and one goes on where the one
//! before ends, also over a whole turn. Such a border has to come back to where it began: a face that runs all around its
//! surface needs a seam, and one that goes over a pole a side there that is only a point in space.

use super::{change, fit, gather};
use crate::exact::{Body, Edge, Face, Loop, Shell, Side};
use crate::step::chart::{Chart, is_across};
use crate::step::scene::Pieces;
use crate::step::seams;
use geom::{Curve, Segment, Spline, Surface};
use num::{Matrix, Vec3};
use std::f64::consts::{FRAC_PI_2, TAU};
use std::sync::Arc;

/// A curve in u and v follows its edge so closely, in millimetres. An edge that ends a spline surface can lie beside it by
/// more than the first ones, now inside and now outside, which no smooth curve follows; then the next one counts.
const CLOSE: [f64; 5] = [1e-8, 1e-7, 1e-6, 1e-5, 1e-4];
/// Places this close together are one, in millimetres.
const ONE: f64 = 1e-6;
/// Beside a pole, u is asked for this part of the edge away from it.
const BEFORE: f64 = 1e-4;

/// A body with a layout for every face.
#[derive(Clone, Debug)]
pub struct Laid {
    /// The body, with seams where it had none.
    pub body: Body,
    /// For each face its borders.
    pub faces: Vec<Vec<Vec<Walk>>>,
}

/// A step along a border in u and v.
#[derive(Clone, Debug)]
pub struct Walk {
    pub on: On,
    pub path: Path,
}

/// What a step belongs to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum On {
    Edge(Side),
    /// The surface has only this corner there.
    Corner(u32),
}

/// A curve in u and v (x and y; z is 0). It has the parameter of its edge and runs in the edge's direction, from its
/// `Segment::start` to its end, whichever is more. That of a corner runs from 0 to 1.
#[derive(Clone, Debug)]
pub enum Path {
    /// From one place to another at an even speed.
    Straight([[f64; 2]; 2]),
    /// Exactly a circle, an ellipse or a spline. Only on a plane.
    Flat(Curve),
    /// As near to the edge as `CLOSE` says.
    Bent(Arc<Spline>),
}

impl Walk {
    /// Where the walk along the border begins and ends.
    pub fn ends(&self, body: &Body) -> [[f64; 2]; 2] {
        let forward = !matches!(self.on, On::Edge(Side { forward: false, .. }));
        let [a, b] = match (&self.path, self.on) {
            (Path::Straight(ends), _) => *ends,
            (Path::Flat(curve), On::Edge(side)) => {
                let edge = &body.edges[side.edge as usize].curve;
                [edge.start, edge.end].map(|t| flat(curve.point(t)))
            }
            (Path::Bent(spline), On::Edge(side)) => {
                let edge = &body.edges[side.edge as usize].curve;
                [edge.start, edge.end].map(|t| flat(spline.point(t)))
            }
            _ => [[0.0; 2]; 2],
        };
        if forward { [a, b] } else { [b, a] }
    }

    fn moved(&mut self, by: [f64; 2]) {
        let way = Vec3::new(by[0], by[1], 0.0);
        match &mut self.path {
            Path::Straight(ends) => ends.iter_mut().for_each(|end| *end = [end[0] + by[0], end[1] + by[1]]),
            Path::Flat(curve) => {
                if let Some(moved) = curve.moved(&Matrix { origin: way, ..Matrix::IDENTITY }) {
                    *curve = moved;
                }
            }
            Path::Bent(spline) => *spline = Arc::new(spline.moved(&Matrix { origin: way, ..Matrix::IDENTITY })),
        }
    }

    /// The least and the most u, and the same for v.
    pub fn reach(&self, body: &Body) -> [(f64, f64); 2] {
        let mut points: Vec<[f64; 2]> = self.ends(body).to_vec();
        match (&self.path, self.on) {
            (Path::Bent(spline), _) => points.extend(spline.points.iter().map(|&p| flat(p))),
            (Path::Flat(curve), On::Edge(side)) => {
                let edge = &body.edges[side.edge as usize].curve;
                let at = |i: i32| flat(curve.point(edge.start + (edge.end - edge.start) * f64::from(i) / 64.0));
                points.extend((1..64).map(at));
            }
            _ => {}
        }
        [0, 1].map(|way| {
            let at = || points.iter().map(|p| p[way]);
            (at().fold(f64::INFINITY, f64::min), at().fold(f64::NEG_INFINITY, f64::max))
        })
    }
}

fn flat(p: Vec3) -> [f64; 2] {
    [p.x, p.y]
}

/// Lays out all faces of a body, which is then as `change::plain` makes it. The text of an error says what a face lacks, and where it is.
pub fn lay(body: &Body) -> Result<Laid, String> {
    let mut body = with_seams(&change::plain(body))?;
    body.gap = gather::gap(&body);
    let mut faces = Vec::with_capacity(body.faces.len());
    for (number, face) in body.faces.iter().enumerate() {
        faces.push(borders(&body, face).map_err(|what| {
            let p = first(&body, face);
            format!("face {number} at {:.4}, {:.4}, {:.4}: {what}", p.x, p.y, p.z)
        })?);
    }
    Ok(Laid { body, faces })
}

/// Some point of a face.
fn first(body: &Body, face: &Face) -> Vec3 {
    match face.loops.first() {
        Some(Loop::Corner(corner)) => body.corners[*corner as usize],
        Some(Loop::Edges(sides)) => {
            sides.first().map_or(Vec3::ZERO, |side| body.edges[side.edge as usize].curve.start_point())
        }
        None => Vec3::ZERO,
    }
}

/// The body with a seam on each face that runs around its surface.
fn with_seams(body: &Body) -> Result<Body, String> {
    let mut body = body.clone();
    for number in 0..body.faces.len() {
        if body.faces[number].loops.iter().all(|border| matches!(border, Loop::Corner(_))) {
            whole(&mut body, number)?;
        }
    }
    let lacks = |face: &Face| {
        let near = first(&body, face);
        let Some(chart) = Chart::new(&face.surface, near) else { return false };
        // The tip of a cone, or a pole, as a border of its own hangs on no seam
        if face.loops.iter().any(|border| matches!(border, Loop::Corner(_))) {
            return true;
        }
        let pieces = pieces(&body, vec![face.clone()]);
        let flipped = face.flipped != is_across(face, &body.edges);
        let mut around = false;
        let mut area = 0.0;
        for border in &face.loops {
            let Loop::Edges(sides) = border else { continue };
            let steps = chart.trace(&pieces, sides, flipped);
            // Over a pole u jumps, so that a border around seems to come back
            let is_seamed = sides.iter().any(|side| sides.contains(&Side { forward: !side.forward, ..*side }));
            around |= !is_seamed && (0..2).any(|way| chart.turns(way, &steps) != 0);
            area += if is_seamed { f64::INFINITY } else { crate::step::chart::area(&[steps]) };
        }
        around || (area.is_finite() && (area < 0.0) != flipped)
    };
    if !body.faces.iter().any(lacks) {
        return Ok(body);
    }
    let count = body.faces.len();
    let mut all = pieces(&body, body.faces.clone());
    let without = seams::add(&mut all);
    if let Some(&face) = without.first() {
        let p = first(&body, &body.faces[face.min(count - 1)]);
        return Err(format!(
            "there is no place for a seam on the face at {:.4}, {:.4}, {:.4}, which runs around its surface",
            p.x, p.y, p.z
        ));
    }
    // A face that fell into several: the new ones belong to the shell of their neighbours
    let mut shell_of: Vec<Option<usize>> = vec![None; all.faces.len()];
    for (number, shell) in body.shells.iter().enumerate() {
        shell.faces.iter().for_each(|&face| shell_of[face as usize] = Some(number));
    }
    let mut shells: Vec<Shell> = body.shells.clone();
    if all.faces.len() > count {
        for group in crate::step::scene::shells(&all) {
            let own = group.iter().find_map(|&face| shell_of[face as usize]).unwrap_or(0);
            shells[own].faces.extend(group.iter().filter(|&&face| face as usize >= count));
        }
    }
    let mut faces = all.faces;
    faces.iter_mut().for_each(|face| face.flipped ^= is_across(face, &all.edges));
    Ok(Body { shells, faces, edges: all.edges, corners: all.corners, ..body })
}

fn pieces(body: &Body, mut faces: Vec<Face>) -> Pieces {
    faces.iter_mut().for_each(|face| face.flipped ^= is_across(face, &body.edges));
    let count = faces.len();
    Pieces {
        faces,
        triangles: vec![Vec::new(); count],
        areas: vec![1.0; count],
        edges: body.edges.clone(),
        corners: body.corners.clone(),
    }
}

/// Gives a face without a border those of its whole surface: its seams, walked on both sides.
fn whole(body: &mut Body, number: usize) -> Result<(), String> {
    let surface = body.faces[number].surface.clone();
    let mut edge = |curve: Segment| {
        let ends = [curve.start_point(), curve.end_point()];
        let start = body.corners.len() as u32;
        body.corners.push(ends[0]);
        let end = if (ends[0] - ends[1]).length() < ONE {
            start
        } else {
            body.corners.push(ends[1]);
            start + 1
        };
        body.edges.push(Edge { curve, start, end });
        body.edges.len() as u32 - 1
    };
    let there_and_back = |edge: u32| vec![Side { edge, forward: true }, Side { edge, forward: false }];
    let sides = match &surface {
        Surface::Sphere { .. } => there_and_back(edge(surface.line_at_u(0.0, (-FRAC_PI_2, FRAC_PI_2)))),
        Surface::Torus { .. } | Surface::Spline(_) => {
            let (u, v) = match &surface {
                Surface::Spline(spline) => (spline.domain_u(), spline.domain_v()),
                _ => ((0.0, TAU), (0.0, TAU)),
            };
            let chart = Chart::new(&surface, Vec3::ZERO).ok_or("a face without a border on a surface with an end")?;
            let along_v = || surface.line_at_u(u.0, v);
            let along_u = || surface.line_at_v(v.0, u);
            match chart.closed {
                [true, true] => {
                    let (Some(ring), tube) = (along_u(), along_v()) else {
                        return Err("a surface that is closed in a way that is not known".into());
                    };
                    let (a, b) = (edge(ring), edge(tube));
                    // Both begin in the same corner
                    let corner = body.edges[a as usize].start;
                    let edge = &mut body.edges[b as usize];
                    (edge.start, edge.end) = (corner, corner);
                    let side = |edge, forward| Side { edge, forward };
                    vec![side(a, true), side(b, true), side(a, false), side(b, false)]
                }
                [true, false] if chart.pole(0, 0).is_some() && chart.pole(0, 1).is_some() => {
                    there_and_back(edge(along_v()))
                }
                [false, true] if chart.pole(1, 0).is_some() && chart.pole(1, 1).is_some() => {
                    there_and_back(edge(along_u().ok_or("a surface without a seam")?))
                }
                _ => return Err("a face without a border on a surface with an end".into()),
            }
        }
        _ => return Err("a face without a border on a surface without end".into()),
    };
    let mut border = Loop::Edges(sides);
    if body.faces[number].flipped {
        gather::turn(&mut border);
    }
    body.faces[number].loops = vec![border];
    Ok(())
}

/// What is left to do for one face when it has its seams.
fn borders(body: &Body, face: &Face) -> Result<Vec<Vec<Walk>>, String> {
    if let Surface::Plane { frame } = &face.surface {
        let to = |v: Vec3| Vec3::new(v.dot(frame.x), v.dot(frame.y), v.dot(frame.z));
        // A row of the matrix for each axis of space
        let into = Matrix { x: to(Vec3::X), y: to(Vec3::Y), z: to(Vec3::Z), origin: -to(frame.origin) };
        let mut result = Vec::new();
        for border in &face.loops {
            let Loop::Edges(sides) = border else { return Err("a flat face with a point as its border".into()) };
            let path = |side: &Side| {
                let edge = &body.edges[side.edge as usize].curve;
                let path = match &edge.curve {
                    Curve::Line { .. } => {
                        Path::Straight([edge.start_point(), edge.end_point()].map(|p| flat(frame.local(p))))
                    }
                    curve => Path::Flat(curve.moved(&into).ok_or("a plane whose axes are not at right angles")?),
                };
                Ok(Walk { on: On::Edge(*side), path })
            };
            result.push(sides.iter().map(path).collect::<Result<Vec<_>, String>>()?);
        }
        return Ok(result);
    }
    let near = middle(body, face);
    let chart = match (&face.surface, Chart::new(&face.surface, near)) {
        (_, Some(chart)) => chart,
        (Surface::Spline(_), None) => Chart::of_spline(&face.surface).ok_or("a spline surface without a range")?,
        _ => return Err("a surface that cannot be laid out".into()),
    };
    let turns_left = face.flipped == is_across(face, &body.edges);
    let mut result: Vec<Vec<Walk>> = Vec::new();
    for border in &face.loops {
        let Loop::Edges(sides) = border else { return Err("a point as a border beside others".into()) };
        let mut walks = walked(body, &chart, sides, turns_left)?;
        // The two seams of a whole ring meet in one corner: each order of them is closed, but only one goes around the face.
        // Other programs write the wrong one, because they look at the curves in u and v alone
        let is_seam = |side: &Side| sides.contains(&Side { forward: !side.forward, ..*side });
        let is_closed = |side: &Side| body.edges[side.edge as usize].start == body.edges[side.edge as usize].end;
        let is_ring = || sides.len() == 4 && sides.iter().all(|side| is_seam(side) && is_closed(side));
        if is_ring() && (winding(body, &walks) > 0.0) != turns_left {
            let other: Vec<Side> = sides.iter().rev().copied().collect();
            walks = walked(body, &chart, &other, turns_left)?;
        }
        result.push(walks);
    }
    settle(body, &chart, &mut result);
    result.iter_mut().flatten().for_each(rounded);
    Ok(result)
}

/// Twice the area that the ends of the walks go around, more than 0 when it is on their left.
fn winding(body: &Body, walks: &[Walk]) -> f64 {
    walks.iter().map(|walk| walk.ends(body)).map(|[a, b]| a[0] * b[1] - a[1] * b[0]).sum()
}

/// The quarters of a turn without the noise of their last digits: OpenCascade makes no triangles for the tip of a cone whose
/// seam is at 2e-16 and not at 0.
fn rounded(walk: &mut Walk) {
    let Path::Straight(ends) = &mut walk.path else { return };
    for x in ends.iter_mut().flatten() {
        let near = (*x / FRAC_PI_2).round() * FRAC_PI_2;
        if (*x - near).abs() < 1e-12 {
            *x = near;
        }
    }
}

/// A point on the borders away from tips, for the side of a cone.
fn middle(body: &Body, face: &Face) -> Vec3 {
    let Surface::Cone { frame, radius, half_angle } = &face.surface else { return first(body, face) };
    let tip = frame.origin - frame.z * (radius / half_angle.tan());
    let mut points = Vec::new();
    for border in &face.loops {
        let Loop::Edges(sides) = border else { continue };
        for side in sides {
            let edge = &body.edges[side.edge as usize].curve;
            points.extend([0.0, 0.5, 1.0].map(|s| edge.curve.point(edge.start + (edge.end - edge.start) * s)));
        }
    }
    points.into_iter().max_by(|a, b| (*a - tip).length().total_cmp(&(*b - tip).length())).unwrap_or(tip)
}

/// A place on a surface with poles.
struct Places<'a> {
    chart: &'a Chart<'a>,
    /// Where lines of the first way meet in a point, at their lower and at their upper end; then the same for the second.
    poles: [[Option<f64>; 2]; 2],
}

impl Places<'_> {
    /// The way whose lines meet at the pole that a place lies in, and which end of them it is.
    fn pole(&self, at: [f64; 2]) -> Option<(usize, usize)> {
        for way in 0..2 {
            for end in 0..2 {
                if let Some(pole) = self.poles[way][end]
                    && (at[1 - way] - pole).abs() <= 1e-9 * (1.0 + pole.abs())
                {
                    return Some((way, end));
                }
            }
        }
        None
    }
}

/// Lays out one border.
fn walked(body: &Body, chart: &Chart, sides: &[Side], turns_left: bool) -> Result<Vec<Walk>, String> {
    let ways = [0, 1].map(|way| [0, 1].map(|end| pole(chart, way, end)));
    let places = Places { chart, poles: ways };
    let mut walks: Vec<Walk> = Vec::with_capacity(sides.len() + 2);
    let mut last: Option<[f64; 2]> = None;
    let corner_at = |side: &Side| gather::ends(body, *side)[0];
    let mut begin = [0.0; 2];
    for side in sides {
        let edge = &body.edges[side.edge as usize].curve;
        let guide = guide(&places, edge, side.forward, last);
        let mut path = Walk { on: On::Edge(*side), path: follow(&places, edge, &guide)? };
        let from = guide.from(side.forward);
        if let Some(last) = last
            && let Some(step) = over_pole(&places, last, from, turns_left)
        {
            // The guide went on from the last side as if there was no pole
            let by = [last[0] + step[0] - from[0], last[1] + step[1] - from[1]];
            let line = [last, [last[0] + step[0], last[1] + step[1]]];
            walks.push(Walk { on: On::Corner(corner_at(side)), path: Path::Straight(line) });
            path.moved(by);
        }
        let ends = path.ends(body);
        if walks.is_empty() {
            begin = ends[0];
        }
        last = Some(ends[1]);
        walks.push(path);
    }
    let Some(last) = last else { return Err("a border without edges".into()) };
    if let Some(step) = over_pole(&places, last, begin, turns_left) {
        let to = [last[0] + step[0], last[1] + step[1]];
        walks.push(Walk { on: On::Corner(corner_at(&sides[0])), path: Path::Straight([last, to]) });
        check_closed(chart, to, begin)?;
    } else {
        check_closed(chart, last, begin)?;
    }
    Ok(walks)
}

fn check_closed(chart: &Chart, end: [f64; 2], begin: [f64; 2]) -> Result<(), String> {
    let off = (0..2).any(|way| chart.closed[way] && (end[way] - begin[way]).abs() > 0.25 * chart.turn(way));
    if off { Err("its border goes around the surface and does not come back".into()) } else { Ok(()) }
}

/// The pole at an end of the lines of a way, also of a surface that is not closed.
fn pole(chart: &Chart, way: usize, end: usize) -> Option<f64> {
    if chart.closed[way] || !matches!(chart.surface, Surface::Spline(_)) {
        return if chart.closed[way] { chart.pole(way, end) } else { None };
    }
    let along = [chart.range[1 - way].0, chart.range[1 - way].1][end];
    let (low, high) = chart.range[way];
    let first = chart.point(way, low, along);
    let is_one =
        (1..=8).all(|i| (chart.point(way, low + (high - low) * f64::from(i) / 8.0, along) - first).length() < ONE);
    is_one.then_some(along)
}

/// How far a border goes over a pole between two sides, with the face on its left or on its right.
fn over_pole(places: &Places, last: [f64; 2], next: [f64; 2], turns_left: bool) -> Option<[f64; 2]> {
    let (way, end) = places.pole(last)?;
    if places.pole(next) != Some((way, end)) {
        return None;
    }
    let mut step = [0.0; 2];
    let raw = next[way] - last[way];
    if !places.chart.closed[way] {
        step[way] = raw;
        return (raw.abs() > 1e-9 * places.chart.turn(way)).then_some(step);
    }
    // With the face on the left, u falls along the upper end of v, and v rises along the upper end of u
    let rises = ((end == 0) == (way == 0)) == turns_left;
    let turn = places.chart.turn(way);
    let part = (raw / turn).rem_euclid(1.0);
    // What is nothing but rounding is a whole turn
    let part = if part < 1e-9 || part > 1.0 - 1e-9 { 1.0 } else { part };
    step[way] = if rises || part == 1.0 { part * turn } else { (part - 1.0) * turn };
    if !rises && part == 1.0 {
        step[way] = -turn;
    }
    Some(step)
}

/// Places along an edge, close enough together to know which turn each belongs to.
struct Guide {
    /// The parameter of the edge, rising, and u and v there.
    steps: Vec<(f64, [f64; 2])>,
    /// Whether the edge runs with its parameter.
    rises: bool,
}

impl Guide {
    fn at(&self, t: f64) -> [f64; 2] {
        let i = self.steps.partition_point(|step| step.0 <= t).clamp(1, self.steps.len() - 1);
        let ((a, p), (b, q)) = (self.steps[i - 1], self.steps[i]);
        let part = (t - a) / (b - a);
        [0, 1].map(|way| p[way] + (q[way] - p[way]) * part)
    }

    fn from(&self, forward: bool) -> [f64; 2] {
        if forward == self.rises { self.steps[0].1 } else { self.steps[self.steps.len() - 1].1 }
    }
}

/// Follows an edge in the direction of the walk, beginning near `last`.
fn guide(places: &Places, edge: &Segment, forward: bool, last: Option<[f64; 2]>) -> Guide {
    let chart = places.chart;
    let count = match &edge.curve {
        Curve::Line { .. } => 16,
        Curve::Circle { .. } | Curve::Ellipse { .. } => 8 + ((edge.end - edge.start).abs() / 0.1) as usize,
        Curve::Spline(spline) => (4 * spline.points.len()).clamp(64, 400),
    };
    let (from, to) = if forward { (edge.start, edge.end) } else { (edge.end, edge.start) };
    let mut steps: Vec<(f64, [f64; 2])> = Vec::with_capacity(count + 1);
    let mut before = last;
    let on = |i: usize| if i == count { to } else { from + (to - from) * i as f64 / count as f64 };
    for i in 0..=count {
        let t = on(i);
        let mut at = chart.place(edge.curve.point(t));
        // In a pole any u is right, and the one that counts is that of the way to it
        if let Some((way, _)) = places.pole(at) {
            let inner = on(if i == count { count - 1 } else { i + 1 });
            let [a, b] = [BEFORE, 2.0 * BEFORE].map(|s| chart.place(edge.curve.point(t + (inner - t) * s))[way]);
            let turn = chart.turn(way);
            let wrap = |d: f64| if chart.closed[way] { d - (d / turn).round() * turn } else { d };
            at[way] = a + wrap(a - b);
        } else if let (Some(near), Surface::Spline(spline)) = (before, chart.surface) {
            // Where the surface comes to the same corner twice, the place that the others lead to
            let jumps = |way: usize| !chart.closed[way] && (at[way] - near[way]).abs() > 0.2 * chart.turn(way);
            if jumps(0) || jumps(1) {
                let p = edge.curve.point(t);
                let foot = spline.nearest_from(p, near[0], near[1]);
                if foot.distance.abs() < (spline.point(at[0], at[1]) - p).length() + 1e-5 {
                    at = [foot.u, foot.v];
                }
            }
        }
        if let Some(near) = before {
            for way in (0..2).filter(|&way| chart.closed[way]) {
                at[way] += ((near[way] - at[way]) / chart.turn(way)).round() * chart.turn(way);
            }
        }
        before = Some(at);
        steps.push((t, at));
    }
    // The first place can be on either side of a seam; the second one knows
    if let (Surface::Spline(_), None, [first, second, ..]) = (chart.surface, last, &mut steps[..]) {
        for way in (0..2).filter(|&way| chart.closed[way]) {
            let (low, high) = chart.range[way];
            let turn = chart.turn(way);
            if (second.1[way] - low).min(high - second.1[way]) >= 0.0 && (first.1[way] < low - 1e-9 * turn) {
                first.1[way] += turn;
            }
        }
    }
    let rises = edge.start < edge.end;
    if from > to {
        steps.reverse();
    }
    Guide { steps, rises }
}

/// The curve in u and v of an edge.
fn follow(places: &Places, edge: &Segment, guide: &Guide) -> Result<Path, String> {
    let chart = places.chart;
    let (low, high) = (guide.steps[0], guide.steps[guide.steps.len() - 1]);
    let line = |t: f64| {
        let part = (t - low.0) / (high.0 - low.0);
        [0, 1].map(|way| low.1[way] + (high.1[way] - low.1[way]) * part)
    };
    // The edge itself can lie beside its surface; the line has to be as near as it can be
    let misses = |at: [f64; 2], t: f64, more: f64| {
        let p = edge.curve.point(t);
        let foot = guide_foot(places, guide, p, t);
        (point(chart.surface, at) - point(chart.surface, foot)).length() > more
    };
    let straight = |limit: f64| {
        let count = 23;
        let mut between = (1..count).map(|i| low.0 + (high.0 - low.0) * f64::from(i) / f64::from(count));
        between.all(|t| !misses(line(t), t, limit))
    };
    let at = |t: f64| {
        let [p, way, _] = edge.curve.derivatives(t);
        let foot = if t == low.0 {
            low.1
        } else if t == high.0 {
            high.1
        } else {
            guide_foot(places, guide, p, t)
        };
        let [u, v] = inside(chart.surface, foot);
        let on = chart.surface.derivatives(u, v);
        let (uu, uv, vv) = (on.u.dot(on.u), on.u.dot(on.v), on.v.dot(on.v));
        let (a, b) = (way.dot(on.u), way.dot(on.v));
        let det = uu * vv - uv * uv;
        let slope = if det > 1e-12 * uu * vv && places.pole(foot).is_none() {
            [(a * vv - b * uv) / det, (b * uu - a * uv) / det]
        } else {
            // In a pole: from the places beside it
            let step = 1e-4 * (high.0 - low.0);
            let inner = if t - low.0 < high.0 - t { step } else { -step };
            let next = guide_foot(places, guide, edge.curve.point(t + inner), t + inner);
            [0, 1].map(|way| (next[way] - foot[way]) / inner)
        };
        Some((Vec3::new(foot[0], foot[1], 0.0), Vec3::new(slope[0], slope[1], 0.0)))
    };
    let mut stops = vec![low.0];
    if let Curve::Spline(spline) = &edge.curve {
        // At a kink of the edge the curve has one, too, and few steps are enough elsewhere
        stops.extend(spline.knots.iter().filter(|t| **t > low.0 && **t < high.0));
        stops.dedup_by(|a, b| *a - *b <= 1e-9 * (high.0 - low.0));
        if stops.len() > 40 {
            let kinks = spline.knots.chunk_by(|a, b| a == b).filter(|knot| knot.len() + 1 >= spline.degree.max(2));
            let kinks: Vec<f64> = kinks.map(|knot| knot[0]).collect();
            let step = stops.len() / 32;
            stops =
                stops.iter().enumerate().filter(|(i, t)| i % step == 0 || kinks.contains(t)).map(|(_, t)| *t).collect();
        }
    } else {
        stops.extend((1..8).map(|i| low.0 + (high.0 - low.0) * f64::from(i) / 8.0));
    }
    stops.push(high.0);
    for limit in CLOSE {
        if straight(limit) {
            return Ok(Path::Straight(if guide.rises { [low.1, high.1] } else { [high.1, low.1] }));
        }
        let near = |a: Vec3, b: Vec3| (point(chart.surface, flat(a)) - point(chart.surface, flat(b))).length() <= limit;
        if let Some(spline) = fit::through(&at, &stops, &near) {
            return Ok(Path::Bent(Arc::new(spline)));
        }
    }
    Err("an edge cannot be followed on its surface".into())
}

/// The place on the surface under a point of an edge, in the turn that the guide says.
fn guide_foot(places: &Places, guide: &Guide, p: Vec3, t: f64) -> [f64; 2] {
    let (chart, near) = (places.chart, guide.at(t));
    let mut at = match chart.surface {
        Surface::Spline(spline) => {
            let inside = |way: usize| {
                let (low, high) = chart.range[way];
                if chart.closed[way] {
                    low + (near[way] - low).rem_euclid(high - low)
                } else {
                    near[way].clamp(low, high)
                }
            };
            let foot = spline.nearest_from(p, inside(0), inside(1));
            let gap = |at: [f64; 2]| (spline.point(at[0], at[1]) - p).length();
            let foot = [foot.u, foot.v];
            // The walk can end elsewhere: then the whole surface is searched, which can find another place that is as near
            if gap(foot) <= 1e-9 {
                foot
            } else {
                let found = chart.place(p);
                if gap(foot) <= gap(found) + 1e-9 { foot } else { found }
            }
        }
        _ => chart.place(p),
    };
    for way in (0..2).filter(|&way| chart.closed[way]) {
        at[way] += ((near[way] - at[way]) / chart.turn(way)).round() * chart.turn(way);
    }
    at
}

/// Brings the borders of a face into the turn that begins with the surface, and the holes into the outline.
fn settle(body: &Body, chart: &Chart, borders: &mut [Vec<Walk>]) {
    let reach = |border: &[Walk], way: usize| {
        let each = border.iter().map(|walk| walk.reach(body)[way]);
        each.fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), (a, b)| (low.min(a), high.max(b)))
    };
    for way in (0..2).filter(|&way| chart.closed[way]) {
        let (turn, slack) = (chart.turn(way), 1e-7 * chart.turn(way));
        let shifts = |low: f64| ((low + slack - chart.range[way].0) / turn).floor() * turn;
        let reaches: Vec<(f64, f64)> = borders.iter().map(|border| reach(border, way)).collect();
        let Some(widest) = reaches.iter().copied().max_by(|a, b| (a.1 - a.0).total_cmp(&(b.1 - b.0))) else { return };
        let base = widest.0 - shifts(widest.0);
        for (border, (low, _)) in borders.iter_mut().zip(reaches) {
            let by = -((low + slack - base) / turn).floor() * turn;
            if by != 0.0 {
                let mut step = [0.0; 2];
                step[way] = by;
                border.iter_mut().for_each(|walk| walk.moved(step));
            }
        }
    }
}

/// The same place in the first turn of a closed spline surface, which would go on straight behind its end.
fn inside(surface: &Surface, at: [f64; 2]) -> [f64; 2] {
    let Surface::Spline(spline) = surface else { return at };
    // Whether it is closed takes long to find out, and most places lie inside
    let wrapped = |x: f64, (low, high): (f64, f64), closed: &dyn Fn() -> bool| {
        if !(low..=high).contains(&x) && closed() { low + (x - low).rem_euclid(high - low) } else { x }
    };
    [
        wrapped(at[0], spline.domain_u(), &|| spline.is_closed_u()),
        wrapped(at[1], spline.domain_v(), &|| spline.is_closed_v()),
    ]
}

fn point(surface: &Surface, at: [f64; 2]) -> Vec3 {
    let [u, v] = inside(surface, at);
    surface.point(u, v)
}

/// How far a curve in u and v leads beside its edge at most, in millimetres.
pub fn beside(body: &Body, surface: &Surface, walk: &Walk) -> f64 {
    let On::Edge(side) = walk.on else { return 0.0 };
    let edge = &body.edges[side.edge as usize].curve;
    let far = |i: i32| {
        let share = f64::from(i) / 46.0;
        let t = edge.start + (edge.end - edge.start) * share;
        let at = match &walk.path {
            Path::Straight([a, b]) => [0, 1].map(|way| a[way] + (b[way] - a[way]) * share),
            Path::Flat(curve) => flat(curve.point(t)),
            Path::Bent(spline) => flat(spline.point(t)),
        };
        (point(surface, at) - edge.curve.point(t)).length()
    };
    (0..=46).map(far).fold(0.0, f64::max)
}
