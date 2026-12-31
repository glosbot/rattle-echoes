// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Gives faces that run all around their surface a seam, as other programs write them.
//!
//! A pipe has two borders, and nothing says how one leads to the other. The standard allows that, but then every reader
//! has to find a place where the surface meets itself, and some take a wrong one. With a seam the face has one border:
//! around one end, along the seam to the other end, around that, and back along the seam. The tip of a cone and the pole
//! of a sphere are such an end, too.
//!
//! A cut along a line with a fixed u or v does it, whatever holes are in the way: the parts of the line inside the face
//! become edges that the face has on both sides, and at each corner its border turns off to the next one of its sides.
//! The line is one that cuts few edges, and the parameters of the surface begin there. Around a cone that is needed: the
//! mesher of OpenCascade, which many programs have, finds no triangles for about every fourth cone whose seam is at
//! another u, although the file is right.
//!
//! No seam goes where the face would fall into two pieces, each with one side of it: OpenCascade does not know at which
//! end of the surface such an edge lies, and takes the other part of the surface, or none.
//! - A round surface goes on behind its beginning. The groove of a thread crosses the line at every turn, and needs a
//!   seam only where it ends in a whole ring.
//! - A spline surface ends there. A face that crosses the beginning without running around it gets a surface that begins
//!   beside it, and one for which there is no such place falls into several faces, each with a surface of its own.
//!
//! Such faces are made as well of one whose border comes to the same corner at two places of its surface, as when a square
//! is carried around a ring with a quarter turn on its way: OpenCascade takes the border apart in that corner. Each of the
//! two gets only its part of the surface, which comes to the corner once.

use super::chart::{Chart, Step, area, beside};
use super::lines::{ON, ON_SPLINE, Outline, Part, Place, SAME, borders};
use super::scene::Pieces;
use super::slivers::{cut, start_at};
use super::start;
use crate::exact::{Edge, Face, Loop, Side};
use geom::{Curve, Frame, Segment, Surface};
use num::Vec3;
use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::{PI, TAU};
use std::sync::Arc;

/// So often a face is cut and looked at again.
const ROUNDS: usize = 8;
/// Two places of a surface this far apart are not the same, as a part of its width.
const APART: f64 = 0.01;
/// An edge this close to a pole runs through it, in millimetres.
const IN_POLE: f64 = 1e-6;

/// A face that has no place for a seam keeps its borders. Returns the numbers of these faces.
pub fn add(pieces: &mut Pieces) -> Vec<usize> {
    let mut without = Vec::new();
    let mut number = 0;
    // New faces come at the end
    while number < pieces.faces.len() {
        if !add_to(pieces, number) {
            without.push(number);
        }
        number += 1;
    }
    without
}

/// False when a face needs a seam and has no place for it.
fn add_to(pieces: &mut Pieces, number: usize) -> bool {
    if borders(pieces, number).is_empty() {
        tip_to_tip(pieces, number);
    }
    let near = beside(&pieces.faces[number], &pieces.edges).unwrap_or(Vec3::ZERO);
    let Surface::Spline(spline) = &pieces.faces[number].surface else {
        if let Surface::Sphere { frame, radius } = pieces.faces[number].surface {
            let Some(frame) = start::poles(pieces, number, frame, radius) else {
                return borders(pieces, number).is_empty();
            };
            pieces.faces[number].surface = Surface::Sphere { frame, radius };
        }
        let surface = pieces.faces[number].surface.clone();
        if let Some(chart) = Chart::new(&surface, near) {
            corners_in_poles(pieces, number, &chart);
        }
        return Chart::new(&surface, near).is_none_or(|chart| open_somewhere(pieces, number, &chart).is_some());
    };
    if spline.is_closed_u() || spline.is_closed_v() {
        // Other programs look for the seam where the poles end
        let whole = spline.piece(spline.domain_u(), spline.domain_v());
        pieces.faces[number].surface = Surface::Spline(Arc::new(whole));
    }
    for _ in 0..ROUNDS {
        let surface = pieces.faces[number].surface.clone();
        if let Some(chart) = Chart::new(&surface, near) {
            corners_in_poles(pieces, number, &chart);
            let begun = start::elsewhere(&Outline::new(pieces, number, &chart));
            let surface = begun.unwrap_or_else(|| surface.clone());
            pieces.faces[number].surface = surface.clone();
            let Some(chart) = Chart::new(&surface, near) else { return false };
            match open_somewhere(pieces, number, &chart) {
                None => return false,
                Some(true) => continue,
                Some(false) => {}
            }
        }
        if !cut_between(pieces, number) {
            return true;
        }
    }
    false
}

/// A whole lemon or apple, a face of a ring that is thinner than its tube, has no border that says which of the two parts
/// of the ring it is. The meridian of its own part from tip to tip says it, as the seam of the face. Which part it is,
/// its area tells.
fn tip_to_tip(pieces: &mut Pieces, number: usize) {
    let Surface::Torus { frame, major, minor } = pieces.faces[number].surface else { return };
    if minor <= major {
        return;
    }
    // The apple is what lies between v = -tip and v = tip, the lemon the rest of the way around the tube
    let tip = (-major / minor).acos();
    let area = |from: f64, to: f64| (TAU * minor * (major * (to - from) + minor * (to.sin() - from.sin()))).abs();
    let off = |from: f64, to: f64| (area(from, to) - pieces.areas[number]).abs();
    let (start, end) = if off(-tip, tip) < off(tip, TAU - tip) { (-tip, tip) } else { (tip, TAU - tip) };
    let middle = Frame { origin: frame.origin + frame.x * major, x: frame.x, y: frame.z, z: -frame.y };
    let curve = Segment { curve: Curve::Circle { frame: middle, radius: minor }, start, end };
    let first = pieces.corners.len() as u32;
    pieces.corners.extend([curve.start_point(), curve.end_point()]);
    let edge = pieces.edges.len() as u32;
    pieces.edges.push(Edge { curve, start: first, end: first + 1 });
    let sides = [true, false].map(|forward| Side { edge, forward });
    pieces.faces[number].loops = vec![Loop::Edges(sides.to_vec())];
}

/// `open` with a seam through a corner or, when that leads to none, with one between the corners: where a border leaves
/// its corner along the line, the line only touches it there.
fn open_somewhere(pieces: &mut Pieces, number: usize, chart: &Chart) -> Option<bool> {
    open(pieces, number, chart, true).or_else(|| open(pieces, number, chart, false))
}

/// Cuts the edges of a face that run through a pole of its surface on their way, as the ellipse does in which a plane
/// through both tips cuts an egg. A line with a fixed u begins and ends there, so there has to be a corner.
fn corners_in_poles(pieces: &mut Pieces, number: usize, chart: &Chart) {
    for (_, tip) in chart.poles() {
        let edges: BTreeSet<u32> = borders(pieces, number).into_iter().flatten().map(|side| side.edge).collect();
        for edge in edges {
            let Segment { curve, start, end } = &pieces.edges[edge as usize].curve;
            let (low, high) = (start.min(*end), start.max(*end));
            let near = curve.nearest(tip);
            let t = curve.period().map_or(near, |period| low + (near - low).rem_euclid(period));
            let off = |t: f64| (curve.point(t) - tip).length();
            if low < t && t < high && off(t) < IN_POLE && off(low).min(off(high)) > IN_POLE {
                pieces.corners.push(tip);
                cut(pieces, edge, &[(t, pieces.corners.len() as u32 - 1)]);
            }
        }
    }
}

/// Whether the face fell into several. `None` when it needs a seam and there is no good place for it.
fn open(pieces: &mut Pieces, number: usize, chart: &Chart, corners: bool) -> Option<bool> {
    let outline = Outline::new(pieces, number, chart);
    let is_spline = matches!(chart.surface, Surface::Spline(_));
    let needs = outline.needs_seam();
    let mut lines = [None, None];
    for way in (0..2).filter(|&way| chart.closed[way]) {
        let line = if is_spline {
            outline.crossed(way, chart.range[way].0)
        } else if needs[way] {
            outline.best_of(way, true, corners)
        } else {
            continue;
        };
        match line {
            // A border is there already, and the face lies on one side of it
            Some(line) if line.is_touched && line.crossings.is_empty() => {}
            Some(line) if !line.is_touched => lines[way] = Some(line),
            _ => return None,
        }
    }
    if let Some(way) = outline.holds_both_tips()
        && lines[way].as_ref().is_some_and(|line| !line.crossings.is_empty())
        && halve(pieces, number, chart, way, lines[way].as_ref().map_or(0.0, |line| line.at))
    {
        return Some(true);
    }
    let outline = Outline::new(pieces, number, chart);
    let at = lines[0].as_ref().map(|line| line.at);
    let mut parts = outline.parts(lines)?;
    // A border that runs into a pole meets every line there, and nothing of the line lies on the face
    let long = |part: &Part| {
        let whole = chart.turn(1 - part.way);
        // Along a cylinder and a cone it has no end
        (part.along.1 - part.along.0).abs() > SAME * if whole.is_finite() { whole } else { 1.0 }
    };
    parts.retain(long);
    if !is_spline {
        parts = needed(pieces, number, chart, parts);
    }
    if parts.is_empty() {
        if let Some(at) = around_and_back(&outline) {
            start::begin_at(&mut pieces.faces[number].surface, at);
        }
        return Some(false);
    }
    let count = pieces.edges.len() as u32;
    put(pieces, number, chart, &parts)?;
    if let Some(at) = at {
        start::begin_at(&mut pieces.faces[number].surface, at);
    }
    Some(is_spline && divide(pieces, number, chart, count))
}

/// A face that holds both tips of its surface, and has no line from one to the other beside its holes, is cut along two
/// lines from tip to tip that go through the holes. One seam from each tip to a hole would be right, too, but
/// OpenCascade takes such a seam away and reads the holes as the face. False when there is no good second line.
fn halve(pieces: &mut Pieces, number: usize, chart: &Chart, way: usize, at: f64) -> bool {
    let outline = Outline::new(pieces, number, chart);
    let turn = chart.turn(way);
    // Far from the first one, so that both halves are wide
    let places = [0.5, 0.45, 0.55, 0.4, 0.6, 0.35, 0.65, 0.3, 0.7].map(|part| at + part * turn);
    let mut parts = Vec::new();
    for line in [outline.crossed(way, at), outline.cheapest(way, true, places)] {
        let Some(line) = line.filter(|line| !line.is_touched) else { return false };
        let mut lines = [None, None];
        lines[way] = Some(line);
        let Some(more) = outline.parts(lines) else { return false };
        parts.extend(more);
    }
    let (count, others) = (pieces.edges.len() as u32, pieces.faces.len());
    if put(pieces, number, chart, &parts).is_none() {
        return false;
    }
    // Each half has a tip in two of its corners, and is a face of its own
    divide(pieces, number, chart, count);
    for part in std::iter::once(number).chain(others..pieces.faces.len()) {
        shorten(pieces, part, chart, way);
    }
    true
}

/// The least u of a border that goes once around and comes back another way, as where a circle touches the edge below
/// it. The face needs no seam then, but it takes a whole turn all the same.
fn around_and_back(outline: &Outline) -> Option<f64> {
    outline.traces.iter().filter(|_| outline.chart.closed[0]).find_map(|steps| {
        let u = || steps.iter().map(|step| step.at[0]);
        let (low, high) = (u().fold(f64::INFINITY, f64::min), u().fold(f64::NEG_INFINITY, f64::max));
        (((high - low) / outline.chart.turn(0) - 1.0).abs() < SAME).then_some(low)
    })
}

/// Without the parts of the lines that only take the face apart.
fn needed(pieces: &Pieces, number: usize, chart: &Chart, parts: Vec<Part>) -> Vec<Part> {
    if parts.len() < 2 {
        return parts;
    }
    // A cut along all of them, in a copy of the face, tells which piece is on each side of them
    let (mut alone, tried) = copied(pieces, number, &parts);
    let Some(seams) = put(&mut alone, 0, chart, &tried) else { return parts };
    let border = |seam: Option<u32>, forward: bool| {
        let side = Side { edge: seam?, forward };
        borders(&alone, 0).iter().position(|sides| sides.contains(&side))
    };
    // Pieces with the same number hang together
    let mut piece: Vec<usize> = (0..borders(&alone, 0).len()).collect();
    let mut kept = Vec::new();
    for (part, seam) in parts.into_iter().zip(seams) {
        match (border(seam, true), border(seam, false)) {
            (Some(a), Some(b)) if piece[a] != piece[b] => {
                let (one, other) = (piece[a], piece[b]);
                piece.iter_mut().filter(|number| **number == other).for_each(|number| *number = one);
            }
            _ => kept.push(part),
        }
    }
    // One that ends where nothing goes on is a slit in the face
    loop {
        let in_middle = |part: &Part| part.ends.iter().filter(|end| matches!(end, Place::Middle)).count();
        if kept.iter().map(in_middle).sum::<usize>() != 1 {
            return kept;
        }
        kept.retain(|part| in_middle(part) == 0);
    }
}

/// One face with only its own edges and corners, and places on it with the numbers that they have there.
fn copied(pieces: &Pieces, number: usize, parts: &[Part]) -> (Pieces, Vec<Part>) {
    let mut alone = Pieces::default();
    let (mut edges, mut corners): (BTreeMap<u32, u32>, BTreeMap<u32, u32>) = (BTreeMap::new(), BTreeMap::new());
    let mut face = pieces.faces[number].clone();
    let mut corner = |alone: &mut Pieces, old: u32| {
        *corners.entry(old).or_insert_with(|| {
            alone.corners.push(pieces.corners[old as usize]);
            alone.corners.len() as u32 - 1
        })
    };
    for border in &mut face.loops {
        match border {
            Loop::Corner(number) => *number = corner(&mut alone, *number),
            Loop::Edges(sides) => {
                for side in sides {
                    side.edge = *edges.entry(side.edge).or_insert_with(|| {
                        let Edge { curve, start, end } = pieces.edges[side.edge as usize].clone();
                        let (start, end) = (corner(&mut alone, start), corner(&mut alone, end));
                        alone.edges.push(Edge { curve, start, end });
                        alone.edges.len() as u32 - 1
                    });
                }
            }
        }
    }
    alone.faces.push(face);
    let mut place = |place: Place| match place {
        Place::Corner(old) => Place::Corner(corner(&mut alone, old)),
        Place::Edge(old, t) => Place::Edge(edges[&old], t),
        other => other,
    };
    let parts = parts.iter().map(|part| Part { ends: part.ends.map(&mut place), ..part.clone() }).collect();
    (alone, parts)
}

/// Makes each border along a new seam a face of its own, with the holes inside of it. False when there is only one.
fn divide(pieces: &mut Pieces, number: usize, chart: &Chart, first_seam: u32) -> bool {
    let is_cut =
        |border: &Loop| matches!(border, Loop::Edges(sides) if sides.iter().any(|side| side.edge >= first_seam));
    let (outer, rest): (Vec<Loop>, Vec<Loop>) = pieces.faces[number].loops.iter().cloned().partition(is_cut);
    if outer.len() < 2 {
        return false;
    }
    let flipped = pieces.faces[number].flipped;
    let trace =
        |border: &Loop| if let Loop::Edges(sides) = border { chart.trace(pieces, sides, flipped) } else { Vec::new() };
    let traces: Vec<Vec<Step>> = outer.iter().map(trace).collect();
    let mut faces: Vec<Vec<Loop>> = outer.into_iter().map(|border| vec![border]).collect();
    // On a sphere u and the sine of v measure true areas, which the faces are held to. Elsewhere only the shares matter
    let size = |steps: &[Step]| {
        let mut steps = steps.to_vec();
        if matches!(chart.surface, Surface::Sphere { .. }) {
            steps.iter_mut().for_each(|step| step.at[1] = step.at[1].sin());
        }
        area(&[steps]).abs()
    };
    let mut areas: Vec<f64> = traces.iter().map(|steps| size(steps)).collect();
    for hole in rest {
        let steps = trace(&hole);
        // A place of the hole that is level with no corner of the borders around it, where counting crossings can slip
        let clear = |at: &[f64; 2]| {
            let off = traces.iter().flatten().map(|step| (step.at[1] - at[1]).abs());
            off.fold(f64::INFINITY, f64::min)
        };
        let at = steps.iter().map(|step| step.at).max_by(|a, b| clear(a).total_cmp(&clear(b)));
        let owner = at.and_then(|at| traces.iter().position(|outer| is_around(chart, outer, at)));
        let owner = owner.unwrap_or(0);
        areas[owner] -= size(&steps);
        faces[owner].push(hole);
    }
    // Only their sum is exact
    let share = pieces.areas[number] / areas.iter().sum::<f64>();
    let face = pieces.faces[number].clone();
    for (i, loops) in faces.into_iter().enumerate() {
        let part = Face { loops, ..face.clone() };
        if i == 0 {
            (pieces.faces[number], pieces.areas[number]) = (part, areas[i] * share);
        } else {
            pieces.faces.push(part);
            pieces.areas.push(areas[i] * share);
            pieces.triangles.push(Vec::new());
        }
    }
    true
}

/// Whether a border goes around a place, or around the same one another turn away.
fn is_around(chart: &Chart, border: &[Step], [u, v]: [f64; 2]) -> bool {
    let turns = |way: usize| if chart.closed[way] { vec![-chart.turn(way), 0.0, chart.turn(way)] } else { vec![0.0] };
    let is_inside = |u: f64, v: f64| {
        let is_left = |ends: &&[Step]| {
            let [a, b] = [ends[0].at, ends[1].at];
            (a[1] > v) != (b[1] > v) && u < a[0] + (b[0] - a[0]) * (v - a[1]) / (b[1] - a[1])
        };
        border.windows(2).filter(is_left).count() % 2 == 1
    };
    turns(0).iter().any(|du| turns(1).iter().any(|dv| is_inside(u + du, v + dv)))
}

/// Cuts a face on a spline surface in two where its border comes to a corner at two places of the surface. False when it
/// does not, or there is no line for a cut.
fn cut_between(pieces: &mut Pieces, number: usize) -> bool {
    let corner = |side: &Side| {
        let edge = &pieces.edges[side.edge as usize];
        if side.forward { edge.end } else { edge.start }
    };
    let mut ends: Vec<(u32, Side)> =
        borders(pieces, number).into_iter().flatten().map(|side| (corner(side), *side)).collect();
    ends.sort_by_key(|(corner, _)| *corner);
    if ends.windows(2).all(|two| two[0].0 != two[1].0) {
        return false;
    }
    let surface = pieces.faces[number].surface.clone();
    let Some(chart) = Chart::of_spline(&surface) else { return false };
    let outline = Outline::new(pieces, number, &chart);
    let mut line = None;
    for two in ends.windows(2).filter(|two| two[0].0 == two[1].0) {
        let (a, b) = (chart.beside(pieces, two[0].1, true), chart.beside(pieces, two[1].1, true));
        // Where the surface goes around, both sides of a seam are the same place
        let ways = (0..2).filter(|&way| !chart.closed[way] && (a[way] - b[way]).abs() > APART * chart.turn(way));
        let mut ways: Vec<(f64, usize, f64)> = ways
            .map(|way| {
                let middle = (a[way] + b[way]) / 2.0;
                let line = chart.line(way, middle, chart.range[1 - way]);
                (line.map_or(0.0, |line| line.length()), way, middle)
            })
            .collect();
        ways.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, way, middle) in ways {
            // At a corner that is there already, so that the neighbour that has been cut there gets no other one
            let (low, high) = (a[way].min(b[way]), a[way].max(b[way]));
            let room = APART * (high - low);
            let steps = outline.traces.iter().flat_map(|steps| steps.chunk_by(|a, b| a.side == b.side));
            let corners = steps.map(|part| part[0].at[way]).filter(|at| (low + room..high - room).contains(at));
            let places = corners.chain([middle]).chain([0.4, 0.6, 0.3, 0.7].map(|part| low + (high - low) * part));
            line = outline.cheapest(way, true, places).filter(|line| line.crossings.len() == 2).map(|line| (way, line));
            if line.is_some() {
                break;
            }
        }
        if line.is_some() {
            break;
        }
    }
    let Some((way, line)) = line else { return false };
    let mut lines = [None, None];
    lines[way] = Some(line);
    let Some(parts) = outline.parts(lines) else { return false };
    let (count, others) = (pieces.edges.len() as u32, pieces.faces.len());
    if put(pieces, number, &chart, &parts).is_none() || !divide(pieces, number, &chart, count) {
        return false;
    }
    for part in std::iter::once(number).chain(others..pieces.faces.len()) {
        shorten(pieces, part, &chart, way);
    }
    true
}

/// Ends the surface of a face a little beside it in one way, so that it comes only once to each corner. A program that
/// looks for a corner on the whole surface can find the other place.
fn shorten(pieces: &mut Pieces, number: usize, chart: &Chart, way: usize) {
    let Surface::Spline(spline) = chart.surface else { return };
    let flipped = pieces.faces[number].flipped;
    let traces = borders(pieces, number).into_iter().map(|sides| chart.trace(pieces, sides, flipped));
    // Each border may be traced whole turns beside the surface, or beside the one around it, which comes first
    let mut near = (chart.range[way].0 + chart.range[way].1) / 2.0;
    let (mut low, mut high) = (f64::INFINITY, f64::NEG_INFINITY);
    for steps in traces {
        let bounds = |(a, b): (f64, f64), step: &Step| (a.min(step.at[way]), b.max(step.at[way]));
        let (from, to) = steps.iter().fold((f64::INFINITY, f64::NEG_INFINITY), bounds);
        let turn = chart.turn(way);
        let off = if chart.closed[way] { (((from + to) / 2.0 - near) / turn).round() * turn } else { 0.0 };
        if low > high {
            near = (from + to) / 2.0 - off;
        }
        (low, high) = (low.min(from - off), high.max(to - off));
    }
    let beside = APART / 2.0 * chart.turn(way);
    let mut range = chart.range;
    range[way] = (range[way].0.max(low - beside), range[way].1.min(high + beside));
    if range[way].0 < range[way].1 {
        pieces.faces[number].surface = Surface::Spline(Arc::new(spline.piece(range[0], range[1])));
    }
}

/// Makes the parts of the lines edges of the face, and its borders those that run along them, too. Returns the edge of
/// each part, or `None` for one that is only a point.
fn put(pieces: &mut Pieces, number: usize, chart: &Chart, parts: &[Part]) -> Option<Vec<Option<u32>>> {
    // The places on each edge, which it is cut at
    let mut cuts: BTreeMap<u32, Vec<f64>> = BTreeMap::new();
    for place in parts.iter().flat_map(|part| part.ends) {
        if let Place::Edge(edge, t) = place {
            cuts.entry(edge).or_default().push(t);
        }
    }
    let is_used = |corner: u32| {
        parts.iter().flat_map(|part| part.ends).any(|place| matches!(place, Place::Corner(other) if other == corner))
    };
    let mut corners: Vec<(u32, f64, u32)> = Vec::new();
    for (edge, mut places) in cuts {
        let curve = pieces.edges[edge as usize].curve.clone();
        places.sort_by(|a, b| if curve.start < curve.end { a.total_cmp(b) } else { b.total_cmp(a) });
        places.dedup();
        let mut new = Vec::with_capacity(places.len());
        for t in places {
            pieces.corners.push(curve.curve.point(t));
            new.push((t, pieces.corners.len() as u32 - 1));
        }
        corners.extend(new.iter().map(|&(t, corner)| (edge, t, corner)));
        // A lone circle begins at its first one, and those behind it stay in their order
        let begins_there = !is_used(pieces.edges[edge as usize].start) && start_at(pieces, edge, new[0].0, new[0].1);
        let rest = if begins_there { &new[1..] } else { &new[..] };
        if !rest.is_empty() {
            cut(pieces, edge, rest);
        }
    }
    let count = pieces.edges.len();
    let mut result = Vec::with_capacity(parts.len());
    let mut own: BTreeMap<usize, u32> = BTreeMap::new();
    for part in parts {
        let ends = [0, 1].map(|end| {
            let along = [part.along.0, part.along.1][end];
            let name = match part.ends[end] {
                Place::Corner(corner) => {
                    // Between spline surfaces it can be a little beside the line
                    let p = chart.point(part.way, part.at, along);
                    if (pieces.corners[corner as usize] - p).length() > ON {
                        pieces.corners[corner as usize] = p;
                    }
                    return corner;
                }
                Place::Edge(edge, t) => {
                    let same = corners.iter().find(|(other, at, _)| (*other, *at) == (edge, t));
                    return same.map_or(0, |(.., corner)| *corner);
                }
                Place::Pole(end) => end,
                Place::Middle => 2,
            };
            *own.entry(name).or_insert_with(|| corner_at(pieces, number, chart.point(part.way, part.at, along)))
        });
        let curve = chart.line(part.way, part.at, part.along);
        result.push(curve.is_some().then_some(pieces.edges.len() as u32));
        pieces.edges.extend(curve.map(|curve| Edge { curve, start: ends[0], end: ends[1] }));
    }
    let seams: Vec<u32> = (count as u32..pieces.edges.len() as u32).collect();
    let Some(borders) = linked(pieces, number, chart, &seams) else {
        pieces.edges.truncate(count);
        return None;
    };
    let loops = &mut pieces.faces[number].loops;
    loops.retain(|border| matches!(border, Loop::Corner(corner) if !own.values().any(|other| other == corner)));
    loops.splice(0..0, borders.into_iter().map(Loop::Edges));
    Some(result)
}

/// The corner that the face says to have at the tip of its cone, or a new one.
fn corner_at(pieces: &mut Pieces, number: usize, p: Vec3) -> u32 {
    for border in &pieces.faces[number].loops {
        if let Loop::Corner(corner) = border
            && (pieces.corners[*corner as usize] - p).length() < ON_SPLINE
        {
            return *corner;
        }
    }
    pieces.corners.push(p);
    pieces.corners.len() as u32 - 1
}

/// The borders of a face when it has these seams on both sides. Where a seam ends, a border goes on with the first side
/// that comes on the side of the face. `None` when they do not close.
fn linked(pieces: &Pieces, number: usize, chart: &Chart, seams: &[u32]) -> Option<Vec<Vec<Side>>> {
    let both = seams.iter().flat_map(|&edge| [true, false].map(|forward| Side { edge, forward }));
    let (mut sides, mut after): (Vec<Side>, Vec<usize>) = (Vec::new(), Vec::new());
    for border in borders(pieces, number) {
        let first = sides.len();
        after.extend((1..=border.len()).map(|i| first + i % border.len()));
        sides.extend(border);
    }
    sides.extend(both);
    let corner = |side: Side, end: bool| {
        let edge = &pieces.edges[side.edge as usize];
        if side.forward == end { edge.end } else { edge.start }
    };
    let mut from: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
    for (i, side) in sides.iter().enumerate() {
        from.entry(corner(*side, false)).or_default().push(i);
    }
    let ends: BTreeSet<u32> =
        seams.iter().map(|&edge| &pieces.edges[edge as usize]).flat_map(|e| [e.start, e.end]).collect();
    let next = |i: usize| -> Option<usize> {
        let here = corner(sides[i], true);
        if !ends.contains(&here) {
            return after.get(i).copied();
        }
        let ways = from.get(&here)?;
        if let [only] = ways[..] {
            return Some(only);
        }
        let flipped = pieces.faces[number].flipped;
        if let Some(tip) = chart.tip_at(pieces.corners[here as usize]) {
            // All ways lead away from it, and the next one in the way that a border goes around it comes first
            let from = chart.beside(pieces, sides[i], true)[tip.0];
            let turn = |&other: &usize| {
                chart.around_tip(tip, flipped, from, chart.beside(pieces, sides[other], false)[tip.0]).abs()
            };
            return ways.iter().copied().min_by(|a, b| turn(a).total_cmp(&turn(b)));
        }
        let back = angle(pieces, chart, sides[i], true) + PI;
        let turn = |&other: &usize| {
            let other = angle(pieces, chart, sides[other], false);
            let turn = if flipped { other - back } else { back - other };
            // Straight back is the last choice
            let turn = turn.rem_euclid(TAU);
            if turn < 1e-6 { turn + TAU } else { turn }
        };
        ways.iter().copied().min_by(|a, b| turn(a).total_cmp(&turn(b)))
    };
    let mut used = vec![false; sides.len()];
    let mut result = Vec::new();
    for first in 0..sides.len() {
        if used[first] {
            continue;
        }
        let (mut border, mut i) = (Vec::new(), first);
        loop {
            if used[i] {
                return None;
            }
            used[i] = true;
            border.push(sides[i]);
            i = next(i)?;
            if i == first {
                break;
            }
        }
        result.push(border);
    }
    Some(result)
}

/// The angle at which a side leaves its first corner, or arrives at its last one, seen on the surface with u to the right.
fn angle(pieces: &Pieces, chart: &Chart, side: Side, at_end: bool) -> f64 {
    let curve = &pieces.edges[side.edge as usize].curve;
    let t = if side.forward == at_end { curve.end } else { curve.start };
    let [point, along, _] = curve.curve.derivatives(t);
    let along = if (curve.end > curve.start) == side.forward { along } else { -along };
    let [u, v] = chart.place(point);
    let on = chart.surface.derivatives(u, v);
    let (uu, uv, vv) = (on.u.dot(on.u), on.u.dot(on.v), on.v.dot(on.v));
    let (a, b) = (along.dot(on.u), along.dot(on.v));
    // Both parts have the same positive factor, which an angle does not need
    ((b * uu - a * uv) * vv.sqrt()).atan2((a * vv - b * uv) * uu.sqrt())
}

#[cfg(test)]
mod tests {
    use super::*;
    use geom::{Curve, Frame};
    use std::f64::consts::FRAC_PI_2;

    /// The wall of a pipe from z = 0 to 1. Each end is two half circles, at one end from x and at the other from y on.
    fn wall(radius: f64) -> Pieces {
        let half = |z: f64, from: f64, start: u32, end: u32| {
            let frame = Frame { origin: Vec3::new(0.0, 0.0, z), ..Frame::WORLD };
            let curve = Segment { curve: Curve::Circle { frame, radius }, start: from, end: from + PI };
            Edge { curve, start, end }
        };
        let edges = vec![
            half(0.0, 0.0, 0, 1),
            half(0.0, PI, 1, 0),
            half(1.0, FRAC_PI_2, 2, 3),
            half(1.0, 3.0 * FRAC_PI_2, 3, 2),
        ];
        let corners = [0, 1, 2, 3].map(|edge| edges[edge].curve.start_point()).to_vec();
        let border =
            |sides: [(u32, bool); 2]| Loop::Edges(sides.map(|(edge, forward)| Side { edge, forward }).to_vec());
        let wall = Face {
            name: String::new(),
            color: None,
            surface: Surface::Cylinder { frame: Frame::WORLD, radius },
            flipped: false,
            loops: vec![border([(0, true), (1, true)]), border([(3, false), (2, false)])],
        };
        Pieces { faces: vec![wall], areas: vec![TAU * radius], triangles: vec![Vec::new()], edges, corners }
    }

    #[test]
    fn a_face_without_a_place_for_a_seam_is_named() {
        let mut pieces = wall(1.0);
        assert!(add(&mut pieces).is_empty());
        assert_eq!(borders(&pieces, 0).len(), 1);
        // On this one every cut of a half circle is nearer than 0.0001 mm to one of its corners
        let mut pieces = wall(5e-5);
        assert_eq!(add(&mut pieces), [0]);
        assert_eq!(borders(&pieces, 0).len(), 2);
    }
}
