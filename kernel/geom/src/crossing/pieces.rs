// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Cuts a line that was followed from place to place where it meets borders and touching places, and keeps the pieces
//! that lie in both areas.

use super::area::TOUCH;
use super::borders::{OnBorders, WIDE};
use super::meet::Place;
use super::trace::{self, Node, Tracer};
use super::{Line, OnBoth, Touch};
use crate::{Curve, Segment};
use num::Vec3;

/// Two traces can run over the same piece, when only one of them ended at a border that the line just touches: the
/// longer one stays.
pub fn once(tracer: &Tracer, pieces: Vec<trace::Line>) -> Vec<trace::Line> {
    let mut order: Vec<(f64, usize)> = pieces.iter().enumerate().map(|(i, piece)| (long(&piece.nodes), i)).collect();
    order.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    let mut stay: Vec<usize> = Vec::new();
    for (_, i) in order {
        let known = [0.5, 0.27, 0.71].into_iter().all(|part| {
            let steps = (pieces[i].nodes.len() - 1) as f64 * part;
            let step = (steps as usize).min(pieces[i].nodes.len() - 2);
            let place = tracer.within_step(&pieces[i], step, steps - step as f64).map(|node| node.place);
            place.is_some_and(|place| stay.iter().any(|&other| tracer.find(&pieces[other], &place).is_some()))
        });
        if !known {
            stay.push(i);
        }
    }
    let mut index = 0;
    let mut pieces = pieces;
    pieces.retain(|_| {
        index += 1;
        stay.contains(&(index - 1))
    });
    pieces
}

/// The length of the chords.
pub fn long(nodes: &[Node]) -> f64 {
    nodes.windows(2).map(|pair| (pair[1].place.point - pair[0].place.point).length()).sum()
}

pub fn touch_point(touches: &mut Vec<Touch>, point: Vec3) {
    let same = |touch: &Touch| matches!(touch, Touch::Point(p) if (*p - point).length() <= 1e-4);
    if !touches.iter().any(same) {
        touches.push(Touch::Point(point));
    }
}

/// The distance of a point from a line of points.
pub fn near(points: &[Vec3], p: Vec3) -> f64 {
    let far = |pair: &[Vec3]| {
        let way = pair[1] - pair[0];
        let square = way.dot(way);
        let along = if square > 0.0 { ((p - pair[0]).dot(way) / square).clamp(0.0, 1.0) } else { 0.0 };
        (pair[0] + way * along - p).length()
    };
    points.windows(2).map(far).fold(f64::INFINITY, f64::min)
}

/// Where a line comes closest to a point, when that is at most `margin`.
pub fn locate(line: &trace::Line, p: Vec3, margin: f64) -> Option<(usize, f64)> {
    let mut best: Option<(f64, usize, f64)> = None;
    for (i, pair) in line.nodes.windows(2).enumerate() {
        let chord = pair[1].place.point - pair[0].place.point;
        let length = chord.length();
        let mut share = ((p - pair[0].place.point).dot(chord) / (length * length)).clamp(0.0, 1.0);
        if (pair[0].place.point + chord * share - p).length() > margin + 0.2 * length {
            continue;
        }
        for _ in 0..8 {
            let (point, way) = trace::between(&pair[0], &pair[1], share);
            share = (share + (p - point).dot(way) / way.dot(way)).clamp(0.0, 1.0);
        }
        let off = (trace::between(&pair[0], &pair[1], share).0 - p).length();
        if off <= margin && best.is_none_or(|best| off < best.0) {
            best = Some((off, i, share));
        }
    }
    best.map(|(_, i, share)| (i, share))
}

/// A touching line whose ends stop just short of a border goes on to it.
pub fn to_borders(line: &trace::Line, cuts: &[Place]) -> trace::Line {
    let mut line = line.clone();
    if line.closed {
        return line;
    }
    for front in [true, false] {
        let index = if front { 0 } else { line.nodes.len() - 1 };
        let end = line.nodes[index];
        let out = if front { -end.after } else { end.before };
        let far = |cut: &&Place| (cut.point - end.place.point).length();
        let next = cuts.iter().min_by(|a, b| far(a).total_cmp(&far(b)));
        if let Some(cut) = next.filter(|cut| far(cut) < 1e-4 && (cut.point - end.place.point).dot(out) > 1e-9) {
            line.nodes[index] = Node { place: *cut, onward: *cut, ..end };
        }
    }
    line
}

pub type Finds<'a> = &'a dyn Fn(&trace::Line, &Place) -> Option<(usize, f64)>;

/// The pieces of a line that lie in both areas. A line is cut wherever it meets a border, and beside the places where a
/// border `leaves` the other surface. What runs right beside a border on which the surfaces touch belongs to that.
pub fn cut(tracer: &Tracer, line: &trace::Line, cuts: &[Place], borders: &OnBorders, find: Finds) -> Vec<trace::Line> {
    let count = line.nodes.len() - 1;
    let (a, b) = tracer.sides;
    // The last value: the line is only cut when it goes out there
    let mut ends: Vec<(f64, Node, bool)> = Vec::new();
    for cut in cuts {
        let Some((i, share)) = find(line, cut) else {
            continue;
        };
        let at = |k: usize| (line.nodes[k].place.point - cut.point).length();
        if at(i) <= 1e-7 || at(i + 1) <= 1e-7 {
            let k = if at(i) <= at(i + 1) { i } else { i + 1 };
            ends.push((k as f64, line.nodes[k], false));
            continue;
        }
        let way = trace::between(&line.nodes[i], &line.nodes[i + 1], share).1;
        let (before, sine, on_a, on_b) = match tracer.beside(line, i, share, cut.point) {
            Some(node) => (node.before, node.sine, node.place.a, node.place.b),
            None => {
                let onward = line.nodes[i].onward;
                let way = way.unit().unwrap_or(line.nodes[i].after);
                (way, 0.0, a.near(cut.a, onward.a), b.near(cut.b, onward.b))
            }
        };
        let place = Place { point: cut.point, a: on_a, b: on_b };
        ends.push((i as f64 + share, Node { place, onward: place, before, after: before, sine }, false));
    }
    for (leaves, reach) in &borders.leaves {
        let known = |node: &Node| (node.place.point - leaves.point).length() <= *reach;
        let at_end = !line.closed && (known(&line.nodes[0]) || known(&line.nodes[count]));
        if at_end || ends.iter().any(|end| known(&end.1)) {
            continue;
        }
        if let Some((i, share)) = locate(line, leaves.point, *reach)
            && let Some(node) = tracer.within_step(line, i, share)
        {
            ends.push((i as f64 + share, node, true));
        }
    }
    ends.sort_by(|a, b| a.0.total_cmp(&b.0));
    ends.dedup_by(|b, a| (a.1.place.point - b.1.place.point).length() <= TOUCH && b.0 - a.0 < 1.5);
    let inside = |nodes: &[Node]| {
        let piece = trace::Line { nodes: nodes.to_vec(), closed: false };
        let steps = (nodes.len() - 1) as f64;
        // Two of three places decide: a piece can run along a border
        let held = [0.5, 0.27, 0.71].into_iter().filter(|part| {
            let i = ((steps * part) as usize).min(nodes.len() - 2);
            let share = steps * part - i as f64;
            let place = match tracer.within_step(&piece, i, share) {
                Some(node) => node.place,
                None => {
                    let p = trace::between(&nodes[i], &nodes[i + 1], share).0;
                    Place { point: p, a: a.foot(p, nodes[i].onward.a), b: b.foot(p, nodes[i].onward.b) }
                }
            };
            let far = |border: &Segment| {
                let t = border.nearest(place.point);
                (border.curve.point(t) - place.point).length()
            };
            a.holds(place.a, place.point)
                && b.holds(place.b, place.point)
                && !borders.touching.iter().any(|border| far(border) <= WIDE)
        });
        held.count() >= 2
    };
    if line.closed {
        // Without its last node, which is the first one again
        if ends.len() > 1 && ends[ends.len() - 1].0 >= count as f64 && ends[0].0 == 0.0 {
            ends.pop();
        }
        if ends.is_empty() {
            return if inside(&line.nodes) { vec![line.clone()] } else { Vec::new() };
        }
    } else {
        // Both ends can be the same place, where the surfaces touch
        let half = count as f64 * 0.5;
        let at = |end: &(f64, Node, bool), k: usize| (end.1.place.point - line.nodes[k].place.point).length() <= TOUCH;
        if !ends.first().is_some_and(|end| end.0 < half && at(end, 0)) {
            ends.insert(0, (0.0, line.nodes[0], false));
        }
        if !ends.last().is_some_and(|end| end.0 > half && at(end, count)) {
            ends.push((count as f64, line.nodes[count], false));
        }
    }
    let piece = |ends: &[(f64, Node, bool)], k: usize| {
        let (from, to) = (&ends[k], &ends[(k + 1) % ends.len()]);
        let mut nodes = vec![Node { before: from.1.after, ..from.1 }];
        let wraps = k + 1 == ends.len();
        let mut inner = |low: f64, high: f64| {
            nodes.extend(
                (0..=count).filter(|&i| (i as f64) > low + 1e-9 && (i as f64) < high - 1e-9).map(|i| line.nodes[i]),
            );
        };
        if wraps {
            inner(from.0, count as f64);
            inner(-1.0, to.0);
        } else {
            inner(from.0, to.0);
        }
        nodes.push(Node { after: to.1.before, ..to.1 });
        trace::Line { nodes, closed: wraps && ends.len() == 1 }
    };
    let pieces = |count: usize| if line.closed { count } else { count - 1 };
    let mut held: Vec<bool> = (0..pieces(ends.len())).map(|k| inside(&piece(&ends, k).nodes)).collect();
    let mut k = 0;
    while k < ends.len() && ends.len() > 1 {
        let before = if k > 0 {
            Some(k - 1)
        } else if line.closed {
            Some(held.len() - 1)
        } else {
            None
        };
        if let Some(before) = before
            && ends[k].2
            && k < held.len()
            && held[before] == held[k]
        {
            ends.remove(k);
            held.remove(k);
        } else {
            k += 1;
        }
    }
    (0..pieces(ends.len())).filter(|&k| held[k]).map(|k| piece(&ends, k)).collect()
}

pub fn finished(line: &trace::Line) -> Line {
    let (spline, places) = trace::spline(&line.nodes);
    let end = places[places.len() - 1];
    let on = line
        .nodes
        .iter()
        .zip(&places)
        .map(|(node, &t)| OnBoth { t, point: node.place.point, a: node.place.a, b: node.place.b })
        .collect();
    let least = line.nodes.iter().map(|node| node.sine).fold(1.0, f64::min);
    Line {
        segment: Segment { curve: Curve::Spline(spline.into()), start: 0.0, end },
        closed: line.closed,
        exact: false,
        on,
        least_angle: least.min(1.0).asin(),
    }
}
