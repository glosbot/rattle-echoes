// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The search for a way from the top of the sign to its bottom.
//!
//! The way goes over nodes of the panel base, from each to a lower one along a strip that is there. So the cut lies on
//! the border between two panels, hidden by that strip, and the base needs a splice only at the nodes.

use super::cut::cut;
use super::halves::{ends, fits};
use crate::artwork::{INCH, Size};
use crate::outline::outline;
use crate::plane::{Line, Point, along, contains, distance, foot, sides};
use crate::strokes::{Disc, Strip, strips, touches_disc, touches_polygon};
use crate::trace::Trace;
use cad::python::{sum, text};
use cad::{Result, Stop};

/// The nodes of the way lie between these x, so that both halves of the sign as it was measured first (2076.45 mm wide)
/// fit on a sheet that is 1524 mm wide.
const BAND: (f64, f64) = (552.45, 1524.0);

/// So much of the sheet must be left over: a cut needs room, and a sheet is not square.
const LEFT_OVER: f64 = 150.0;

/// The width of the strips of the panel base. The search reckons with it also when a user makes them wider or narrower
/// (`pb_strip_width_in`).
const STRIP: f64 = 1.5 * INCH;

/// So many ways are looked at, the best ones first.
const WAYS: usize = 8;

/// How close a way may come to wood that it does not cut.
const NEAR: f64 = 1e-6;

/// A way through the sign.
pub struct Way {
    /// From above the sign over the nodes to below it.
    pub line: Vec<Point>,
    /// The nodes.
    pub nodes: Vec<Point>,
    /// Where it comes into the sign and leaves it.
    pub ends: (Point, Point),
    /// What it leaves on both sides.
    pub halves: [Vec<Point>; 2],
}

/// The best way through a panel base out of these strokes: over the fewest nodes, then the shortest one, then the one
/// closest to the middle.
pub fn search(strokes: &[usize], size: Size) -> Result<Way> {
    let silhouette = outline(size);
    let base = Base::of(strokes, size);
    let ways = base.ways(&silhouette);
    if ways.is_empty() {
        let (left, right) = (text(BAND.0), text(BAND.1));
        return Err(Stop::value(format!(
            "te_sign_v3_seams: no legal top->bottom node path found in the fit band x in [{left}, {right}] mm (no strip-free hop \
             chain)"
        )));
    }
    for found in ways {
        let nodes: Vec<Point> = found.nodes.iter().map(|i| base.nodes[*i].at).collect();
        if !base.lies_on_both_sides(&found.nodes) {
            continue;
        }
        let (top, bottom) = found.ends;
        // A little beyond the border, so that the line crosses it.
        let mut line = vec![(top.0, top.1 + 1.0)];
        line.extend(&nodes);
        line.push((bottom.0, bottom.1 - 1.0));

        let (entry, exit) = ends(&line, &silhouette)?;
        let within: Vec<Point> = line.iter().filter(|point| contains(&silhouette, **point)).copied().collect();
        let halves = cut(&silhouette, entry, exit, &within);
        if halves.iter().all(|half| fits(half, LEFT_OVER)) {
            return Ok(Way { line, nodes, ends: found.ends, halves });
        }
    }
    Err(Stop::value(
        "te_sign_v3_seams: candidate seam paths exist but none satisfies BOTH the lattice-connectivity and 5x10-fit constraints",
    ))
}

/// The panel base as the search sees it.
struct Base {
    nodes: Vec<Node>,
    strips: Vec<Strip>,
    /// The radius of the disc at each node where strips meet.
    radius: f64,
}

struct Node {
    /// In millimetres.
    at: Point,
    /// Whether strips meet here. A free end has no disc that could be cut.
    is_shared: bool,
    /// The nodes to which a strip goes, by their numbers.
    neighbours: Vec<usize>,
    /// The strips that end here, by their numbers.
    strips: Vec<usize>,
}

/// Nodes from the top of the sign to its bottom.
#[derive(Clone)]
struct Found {
    nodes: Vec<usize>,
    length: f64,
    ends: (Point, Point),
}

impl Base {
    fn of(strokes: &[usize], size: Size) -> Base {
        let trace = Trace::of_strokes(strokes);
        let wood = strips(&trace, size, STRIP);
        let radius = STRIP / 2.0;
        // A strip ends at a node when the node lies in it or close to one of its corners.
        let ends_at = |at: Point, strip: &Strip| {
            contains(strip, at) || strip.iter().any(|corner| distance(at, *corner) <= radius + 2.0)
        };
        let mut nodes: Vec<Node> = Vec::new();
        for node in &trace.nodes {
            let at = size.place(node.at);
            let strips = (0..wood.len()).filter(|i| ends_at(at, &wood[*i])).collect();
            nodes.push(Node { at, is_shared: node.degree >= 2, neighbours: Vec::new(), strips });
        }
        for edge in &trace.edges {
            if let (Some(from), Some(to)) = (trace.node_at(edge.line.0), trace.node_at(edge.line.1))
                && from != to
            {
                nodes[from].neighbours.push(to);
                nodes[to].neighbours.push(from);
            }
        }
        Base { nodes, strips: wood, radius }
    }

    /// The best ways, before it is known whether the halves fit.
    fn ways(&self, silhouette: &[Point]) -> Vec<Found> {
        let in_band = |node: &Node| (BAND.0 - 1e-9..=BAND.1 + 1e-9).contains(&node.at.0);
        let usable: Vec<usize> =
            (0..self.nodes.len()).filter(|i| self.nodes[*i].is_shared && in_band(&self.nodes[*i])).collect();

        // All ways with the same number of nodes together, the shorter ones first. Each step goes down, so this ends.
        let mut ways: Vec<Found> = usable
            .iter()
            .filter_map(|i| {
                let top = self.way_out(*i, silhouette, true)?;
                Some(Found { nodes: vec![*i], length: 0.0, ends: (top, top) })
            })
            .collect();
        ways.sort_by(|a, b| {
            let (a, b) = (self.nodes[a.nodes[0]].at, self.nodes[b.nodes[0]].at);
            b.1.total_cmp(&a.1).then(a.0.total_cmp(&b.0))
        });

        let mut whole: Vec<Found> = Vec::new();
        while !ways.is_empty() {
            let mut longer = Vec::new();
            for way in &ways {
                let last = way.nodes[way.nodes.len() - 1];
                if way.nodes.len() >= 2
                    && let Some(bottom) = self.way_out(last, silhouette, false)
                    && whole.iter().all(|known| known.nodes != way.nodes)
                {
                    whole.push(Found { ends: (way.ends.0, bottom), ..way.clone() });
                    if whole.len() == WAYS {
                        return self.in_order(whole);
                    }
                }
                for next in &self.nodes[last].neighbours {
                    if usable.contains(next) && self.is_step(last, *next) {
                        let mut way = way.clone();
                        way.nodes.push(*next);
                        way.length += distance(self.nodes[*next].at, self.nodes[last].at);
                        longer.push(way);
                    }
                }
            }
            longer.sort_by(|a, b| a.length.total_cmp(&b.length));
            ways = longer;
        }
        self.in_order(whole)
    }

    /// The fewest nodes first, then the shortest, then the closest to the middle.
    fn in_order(&self, mut ways: Vec<Found>) -> Vec<Found> {
        let off_middle = |way: &Found| {
            let mean = sum(way.nodes.iter().map(|i| self.nodes[*i].at.0)) / way.nodes.len() as f64;
            (mean - (BAND.0 + BAND.1) / 2.0).abs()
        };
        ways.sort_by(|a, b| {
            let by_length = a.nodes.len().cmp(&b.nodes.len()).then(a.length.total_cmp(&b.length));
            by_length.then(off_middle(a).total_cmp(&off_middle(b)))
        });
        ways
    }

    /// Whether the way may go from one node down to another one.
    fn is_step(&self, from: usize, to: usize) -> bool {
        let (start, end) = (self.nodes[from].at, self.nodes[to].at);
        let open = without_ends((start, end), self.radius_at(from), self.radius_at(to));
        end.1 < start.1 - 1e-9 && open.is_some_and(|open| self.is_free(open, &[from, to]))
    }

    /// Where the way leaves the sign straight up or down from a node, if no wood is there.
    fn way_out(&self, node: usize, silhouette: &[Point], up: bool) -> Option<Point> {
        let at = self.nodes[node].at;
        let heights = sides(silhouette)
            .filter(|(a, b)| (a.0 > at.0) != (b.0 > at.0))
            .map(|(a, b)| a.1 + (at.0 - a.0) / (b.0 - a.0) * (b.1 - a.1));
        let border = if up { heights.reduce(f64::max)? } else { heights.reduce(f64::min)? };
        let is_beyond = if up { border > at.1 } else { border < at.1 };
        let out = (at.0, border);
        let open = without_ends((at, out), self.radius_at(node), 0.0);
        (is_beyond && open.is_none_or(|open| self.is_free(open, &[node]))).then_some(out)
    }

    /// Whether a line touches no wood but that of these nodes: their discs and the strips that end at them.
    fn is_free(&self, line: Line, cut: &[usize]) -> bool {
        let is_cut = |strip: usize| cut.iter().any(|node| self.nodes[*node].strips.contains(&strip));
        let mut strips = self.strips.iter().enumerate();
        let mut discs = self.nodes.iter().enumerate().filter(|(_, node)| node.is_shared);
        strips.all(|(i, strip)| is_cut(i) || !touches_polygon(line, strip, NEAR))
            && discs.all(|(i, node)| {
                cut.contains(&i) || !touches_disc(line, Disc { middle: node.at, radius: self.radius }, NEAR)
            })
    }

    fn radius_at(&self, node: usize) -> f64 {
        if self.nodes[node].is_shared { self.radius } else { 0.0 }
    }

    /// Whether other nodes lie to the left and to the right of the way. Then each half has a piece of the base, held
    /// together by its part of the border ring.
    fn lies_on_both_sides(&self, way: &[usize]) -> bool {
        let line: Vec<Point> = way.iter().map(|i| self.nodes[*i].at).collect();
        let others = self.nodes.iter().enumerate().filter(|(i, _)| !way.contains(i));
        let (left, right): (Vec<_>, Vec<_>) = others.partition(|(_, node)| is_left(node.at, &line));
        !left.is_empty() && !right.is_empty()
    }
}

/// Whether a point lies to the left of a line with corners, judged by the piece that is nearest.
fn is_left(point: Point, line: &[Point]) -> bool {
    let (mut nearest, mut left) = (f64::INFINITY, false);
    for piece in line.windows(2) {
        let (from, to) = (piece[0], piece[1]);
        let distance = foot(point, (from, to)).distance;
        if distance < nearest {
            nearest = distance;
            left = (to.0 - from.0) * (point.1 - from.1) - (to.1 - from.1) * (point.0 - from.0) >= 0.0;
        }
    }
    left
}

/// A line without so much of its start and of its end. None when nothing is left.
fn without_ends(line: Line, start: f64, end: f64) -> Option<Line> {
    let length = distance(line.0, line.1);
    if length <= 1e-9 || length - end - start <= 1e-6 {
        return None;
    }
    Some((along(line, start / length), along(line, (length - end) / length)))
}
