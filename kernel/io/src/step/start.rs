// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Where the parameters of a surface begin. The same surface can begin at another place, and other programs read some
//! faces only when it does.

use super::chart::{Chart, Step};
use super::lines::{Line, Outline, SAME, borders};
use super::scene::Pieces;
use crate::exact::Side;
use geom::{Frame, SplineSurface, Surface};
use num::Vec3;
use std::collections::BTreeSet;
use std::f64::consts::FRAC_PI_2;
use std::sync::Arc;

/// A border this close to the pole of a sphere needs another pole when there is one, in radians.
const POLE: f64 = 0.05;
/// A border that passes a pole closer than this turns fast there, and other programs follow it with a coarse curve: one that
/// passed at 0.09 made a part of 700 mm² 1.4 mm² larger. An axis from which the borders are `FARTHER` away is better.
const NEAR: f64 = 0.15;
const FARTHER: f64 = 1.3;
/// The same as `POLE` when there is none, as for a ball with nothing but a tiny hole.
const LEAST: f64 = 1e-3;

/// The same spline surface with parameters that begin beside the face, or where a seam cuts few edges. `None` when there
/// is no such place, or they do already.
pub fn elsewhere(outline: &Outline) -> Option<Surface> {
    let chart = outline.chart;
    let Surface::Spline(spline) = chart.surface else { return None };
    let (needs, has) = (outline.needs_seam(), has_seam(outline));
    let mut turned = None;
    for way in (0..2).filter(|&way| chart.closed[way] && !has[way]) {
        let (start, turn) = (chart.range[way].0, chart.turn(way));
        let is_easy = |line: &Line| !line.is_touched && outline.cost(way, line, needs[way]) == 0;
        if outline.crossed(way, start).as_ref().is_some_and(is_easy) {
            continue;
        }
        let line = outline.best(way, needs[way])?;
        let off = (line.at - start).rem_euclid(turn);
        if SAME * turn < off && off < turn - SAME * turn {
            let (spline, at) = (turned.as_ref().unwrap_or(&**spline), start + off);
            turned = if way == 0 { begun_at(spline, at) } else { begun_at(&spline.swapped(), at).map(|s| s.swapped()) };
            turned.as_ref()?;
        }
    }
    turned.map(|spline| Surface::Spline(Arc::new(spline)))
}

/// Whether the face has an edge with a fixed u, or with a fixed v, on both sides.
fn has_seam(outline: &Outline) -> [bool; 2] {
    let mut has = [false; 2];
    for (sides, steps) in borders(outline.pieces, outline.number).into_iter().zip(&outline.traces) {
        let (mut seen, mut twice) = (BTreeSet::new(), BTreeSet::new());
        for side in sides {
            if !seen.insert(side.edge) {
                twice.insert(side.edge);
            }
        }
        for part in steps.chunk_by(|a, b| a.side == b.side).filter(|part| twice.contains(&sides[part[0].side].edge)) {
            // What goes around in a tip is no part of the edge
            let part = if let [.., a, b] = part
                && a.t == b.t
            {
                &part[..part.len() - 1]
            } else {
                part
            };
            let wide = [0, 1].map(|way| {
                let at = || part.iter().map(|step| step.at[way] / outline.chart.turn(way));
                at().fold(f64::NEG_INFINITY, f64::max) - at().fold(f64::INFINITY, f64::min)
            });
            has[usize::from(wide[1] < wide[0])] = true;
        }
    }
    has
}

/// A spline surface that is closed in u, with this u as its first one. `None` when the weights at its ends do not
/// belong to the same curve.
fn begun_at(spline: &SplineSurface, u: f64) -> Option<SplineSurface> {
    let (first, last) = spline.domain_u();
    let is_here = |knot: &&f64| (**knot - u).abs() < SAME * (last - first);
    let (mut head, mut whole) = spline.split_u(*spline.knots_u.iter().find(is_here).unwrap_or(&u));
    // Both have their end poles on the old seam, where one row of them is enough
    whole.knots_u.pop();
    whole.knots_u.extend(head.knots_u[head.degree_u + 1..].iter().map(|knot| knot + last - first));
    let row = head.count_v();
    if let (Some(end), Some(start)) = (whole.weights.get(whole.weights.len().saturating_sub(row)), head.weights.first())
    {
        // All weights of a surface can grow alike
        let times = end / start;
        head.weights.iter_mut().for_each(|weight| *weight *= times);
    }
    let ends = whole.weights.iter().rev().take(row).rev().zip(&head.weights);
    if ends.into_iter().any(|(a, b)| (a - b).abs() > 1e-9 * a.abs()) {
        return None;
    }
    whole.points.extend(&head.points[row..]);
    whole.weights.extend(head.weights.iter().skip(row));
    Some(whole)
}

/// Turns a round surface about its axis until its u is 0 where it was `at`.
pub fn begin_at(surface: &mut Surface, at: f64) {
    let (Surface::Cylinder { frame, .. }
    | Surface::Cone { frame, .. }
    | Surface::Sphere { frame, .. }
    | Surface::Torus { frame, .. }) = surface
    else {
        return;
    };
    *frame = turned(*frame, at);
}

/// The same place and z, with x where this angle was.
pub fn turned(frame: Frame, angle: f64) -> Frame {
    let (sin, cos) = angle.sin_cos();
    Frame { x: frame.x * cos + frame.y * sin, y: frame.y * cos - frame.x * sin, ..frame }
}

/// The axis of a sphere that suits a face: the borders stay away from its poles, and of these none lies in the face, or
/// one that a border runs around. `None` when the face needs no poles, or there is no such axis.
pub fn poles(pieces: &Pieces, number: usize, frame: Frame, radius: f64) -> Option<Frame> {
    let mut ways = vec![frame.z];
    let borders = borders(pieces, number);
    for sides in &borders {
        // The way that a border looks which runs around it
        let mut sum = Vec3::ZERO;
        for side in sides.iter() {
            let curve = &pieces.edges[side.edge as usize].curve;
            let (from, to) = if side.forward { (curve.start, curve.end) } else { (curve.end, curve.start) };
            let arm = |i: i32| curve.curve.point(from + (to - from) * f64::from(i) / 16.0) - frame.origin;
            sum = (0..16).fold(sum, |sum, i| sum + arm(i).cross(arm(i + 1)));
        }
        ways.extend(sum.unit());
    }
    ways.extend([frame.x, frame.y]);
    best_pole(pieces, number, frame, radius, &borders, ways).or_else(|| {
        // The face leaves out nothing but a narrow window
        let row = |sides: &&Vec<Side>| {
            let points = sides.iter().flat_map(|side| {
                let curve = &pieces.edges[side.edge as usize].curve;
                let (from, to) = if side.forward { (curve.start, curve.end) } else { (curve.end, curve.start) };
                (0..16).map(move |i| curve.curve.point(from + (to - from) * f64::from(i) / 16.0) - frame.origin)
            });
            points.collect::<Vec<Vec3>>()
        };
        let ways = body::faces::away_from(&borders.iter().map(row).collect::<Vec<_>>());
        best_pole(pieces, number, frame, radius, &borders, ways)
    })
}

/// The best of some directions for the axis of a sphere.
fn best_pole(
    pieces: &Pieces,
    number: usize,
    frame: Frame,
    radius: f64,
    borders: &[&Vec<Side>],
    ways: Vec<Vec3>,
) -> Option<Frame> {
    let mut best: Option<(f64, Frame)> = None;
    for way in ways {
        let Some(turned) = Frame::new(frame.origin, way, frame.x).or_else(|| Frame::around(frame.origin, way)) else {
            continue;
        };
        let surface = Surface::Sphere { frame: turned, radius };
        let Some(chart) = Chart::new(&surface, frame.origin) else { continue };
        let traces: Vec<Vec<Step>> =
            borders.iter().map(|sides| chart.trace(pieces, sides, pieces.faces[number].flipped)).collect();
        let far = traces.iter().flatten().fold(f64::INFINITY, |far, step| far.min(FRAC_PI_2 - step.at[1].abs()));
        let turns: i32 = traces.iter().map(|steps| chart.turns(0, steps).abs()).sum();
        // Without a border that runs around, both poles lie in the face when its borders are only those of holes, or none
        // does. Then it has a seam from one to the other, or needs none
        let fits = far > LEAST && turns <= 2;
        // The axis that the sphere has is as good as any other
        let is_better = |least: f64| {
            far > least + 0.5 || (least <= NEAR && far > FARTHER * least) || (least <= POLE && far > least)
        };
        if fits && best.is_none_or(|(least, _)| is_better(least)) {
            best = Some((far, turned));
        }
    }
    best.map(|(_, frame)| frame)
}
