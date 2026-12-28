// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The strokes of the drawing as one net: where strokes meet there is one common node.
//!
//! In the drawing, ends that should coincide lie up to 2 units apart, some up to 8; some ends stop beside another stroke,
//! and some strokes cross without a common point. Strips of wood cut along such strokes would leave notches and pinholes
//! at the corners. So ends that are close are joined, ends beside a stroke are put onto it, and every stroke is cut where
//! another one meets it. All layers are built on this net and so fit onto each other.

use crate::artwork::LINES;
use crate::plane::{Line, Point, along, distance, foot, meeting};
use cad::python::{round, sum};

/// Points that are as close as this become one, in units of the drawing; about 10 mm on the sign. The ends at
/// (534.96, 188.253) and (526.715, 189.0) are 8.3 apart and stay two nodes, as they belong to different figures.
const CLOSE: f64 = 3.5;

/// Pieces of a stroke that are not longer than this are left out.
const SHORTEST: f64 = CLOSE * 1e-3;

/// A piece of a stroke between two nodes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Edge {
    /// From node to node, in units of the drawing.
    pub line: Line,
    /// The number of the stroke of which it is a piece: 1 is S01.
    pub stroke: usize,
}

/// How a node came about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Joint {
    /// Ends of strokes that lie together, or a single end.
    Ends,
    /// An end that lies on another stroke.
    Tee,
    /// Two strokes that cross.
    Crossing,
}

/// A point where pieces of strokes meet, or a free end.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Node {
    /// In units of the drawing.
    pub at: Point,
    /// How many pieces end here.
    pub degree: usize,
    /// How it came about.
    pub joint: Joint,
}

/// The net of some strokes.
#[derive(Clone, Debug, PartialEq)]
pub struct Trace {
    /// The pieces, stroke by stroke.
    pub edges: Vec<Edge>,
    /// The nodes in the order in which the pieces reach them.
    pub nodes: Vec<Node>,
}

impl Trace {
    /// The net of the whole drawing.
    pub fn whole() -> Trace {
        Trace::of(&LINES)
    }

    /// Only the pieces of these strokes, cut where the whole net cuts them. A node counts only the pieces that are left.
    pub fn of_strokes(strokes: &[usize]) -> Trace {
        let whole = Trace::whole();
        let edges: Vec<Edge> = whole.edges.iter().filter(|edge| strokes.contains(&edge.stroke)).copied().collect();
        let joints: Vec<(Point, Joint)> = whole.nodes.iter().map(|node| (key(node.at), node.joint)).collect();
        let nodes = nodes(&edges, |at| joints.iter().find(|(known, _)| *known == at).map(|(_, joint)| *joint));
        Trace { edges, nodes }
    }

    /// How many pieces end at a point; 1 where there is no node.
    pub fn degree_at(&self, point: Point) -> usize {
        self.node_at(point).map_or(1, |i| self.nodes[i].degree)
    }

    /// The number of the node at a point.
    pub fn node_at(&self, point: Point) -> Option<usize> {
        self.nodes.iter().position(|node| fine_key(node.at) == fine_key(point))
    }

    fn of(strokes: &[Line]) -> Trace {
        let mut lines = join_ends(strokes);
        let tees = put_ends_onto_lines(&mut lines);
        let cuts = Cuts::of(&lines);
        let ends = lines.iter().flat_map(|line| [line.0, line.1]);
        let groups = Groups::of(ends.chain(tees.iter().copied()).chain(cuts.meetings.iter().copied()).collect());

        let mut edges = Vec::new();
        for (i, (line, parts)) in lines.iter().zip(cuts.parts).enumerate() {
            let points: Vec<Point> = in_order(parts).into_iter().map(|part| groups.snap(along(*line, part))).collect();
            let pieces = points.windows(2).map(|pair| (pair[0], pair[1]));
            let pieces = pieces.filter(|(from, to)| distance(*from, *to) > SHORTEST);
            edges.extend(pieces.map(|line| Edge { line, stroke: i + 1 }));
        }

        let keys = |points: &[Point]| -> Vec<Point> { points.iter().map(|point| key(groups.snap(*point))).collect() };
        let (crossings, tees) = (keys(&cuts.crossings), keys(&tees));
        let nodes = nodes(&edges, |at| {
            let tee = || tees.contains(&at).then_some(Joint::Tee);
            crossings.contains(&at).then_some(Joint::Crossing).or_else(tee)
        });
        Trace { edges, nodes }
    }
}

/// Ends that are close to each other move to their middle.
fn join_ends(strokes: &[Line]) -> Vec<Line> {
    let ends = Groups::of(strokes.iter().flat_map(|line| [line.0, line.1]).collect());
    strokes.iter().map(|(from, to)| (ends.snap(*from), ends.snap(*to))).collect()
}

/// An end that is close to another line, but not to an end of it, moves onto that line. Gives back where these ends lie
/// now.
fn put_ends_onto_lines(lines: &mut [Line]) -> Vec<Point> {
    let mut tees = Vec::new();
    for i in 0..lines.len() {
        let (from, to) = lines[i];
        if let Some(place) = place_on_a_line(from, i, lines) {
            lines[i].0 = place;
            tees.push(place);
        }
        if let Some(place) = place_on_a_line(to, i, lines) {
            lines[i].1 = place;
            tees.push(place);
        }
    }
    tees
}

/// The nearest place for an end of line `own` on another line, if one is close.
fn place_on_a_line(end: Point, own: usize, lines: &[Line]) -> Option<Point> {
    let (mut best, mut nearest) = (None, CLOSE);
    for (j, line) in lines.iter().enumerate() {
        let foot = foot(end, *line);
        let between_its_ends =
            (0.0..=1.0).contains(&foot.part) && distance(foot.at, line.0) > CLOSE && distance(foot.at, line.1) > CLOSE;
        if j != own && between_its_ends && foot.distance > 1e-9 && foot.distance < nearest {
            (best, nearest) = (Some(foot.at), foot.distance);
        }
    }
    best
}

/// Where lines meet each other.
struct Cuts {
    /// For each line the parts of the way at which it is cut, its two ends included.
    parts: Vec<Vec<f64>>,
    /// All places where two lines meet.
    meetings: Vec<Point>,
    /// Those of them that are no end of either line.
    crossings: Vec<Point>,
}

impl Cuts {
    fn of(lines: &[Line]) -> Cuts {
        let mut cuts = Cuts { parts: vec![vec![0.0, 1.0]; lines.len()], meetings: Vec::new(), crossings: Vec::new() };
        let between = |part: f64| part > 1e-6 && part < 1.0 - 1e-6;
        for i in 0..lines.len() {
            for j in i + 1..lines.len() {
                let Some(meeting) = meeting(lines[i], lines[j], 1e-12) else { continue };
                cuts.parts[i].push(meeting.on_first.clamp(0.0, 1.0));
                cuts.parts[j].push(meeting.on_second.clamp(0.0, 1.0));
                cuts.meetings.push(meeting.at);
                if between(meeting.on_first) && between(meeting.on_second) {
                    cuts.crossings.push(meeting.at);
                }
            }
        }
        cuts
    }
}

/// From the start of a line to its end, each once.
fn in_order(parts: Vec<f64>) -> Vec<f64> {
    let mut parts: Vec<f64> = parts.into_iter().map(|part| round(part, 9)).collect();
    parts.sort_by(f64::total_cmp);
    parts.dedup();
    parts
}

/// The ends of the pieces, each once. `joint` knows how a node came about, by its `key`.
fn nodes(edges: &[Edge], joint: impl Fn(Point) -> Option<Joint>) -> Vec<Node> {
    let mut nodes: Vec<(Point, Node)> = Vec::new();
    for at in edges.iter().flat_map(|edge| [edge.line.0, edge.line.1]) {
        let key = key(at);
        match nodes.iter_mut().find(|(known, _)| *known == key) {
            Some((_, node)) => node.degree += 1,
            None => nodes.push((key, Node { at, degree: 1, joint: joint(key).unwrap_or(Joint::Ends) })),
        }
    }
    nodes.into_iter().map(|(_, node)| node).collect()
}

/// Two points with the same key are the same node.
fn key(point: Point) -> Point {
    (round(point.0, 6), round(point.1, 6))
}

/// The original looks up the degree of a node with more digits than it tells nodes apart with.
fn fine_key(point: Point) -> Point {
    (round(point.0, 9), round(point.1, 9))
}

/// Groups of points in which each is close to another one of its group.
struct Groups {
    middles: Vec<Point>,
}

impl Groups {
    fn of(points: Vec<Point>) -> Groups {
        // The group of a point is the number of the first point in it.
        let mut group: Vec<usize> = (0..points.len()).collect();
        for i in 0..points.len() {
            for j in i + 1..points.len() {
                if group[i] != group[j] && distance(points[i], points[j]) <= CLOSE {
                    let (first, second) = (group[i].min(group[j]), group[i].max(group[j]));
                    group.iter_mut().filter(|number| **number == second).for_each(|number| *number = first);
                }
            }
        }
        let middle = |number: usize| {
            let members: Vec<Point> = (0..points.len()).filter(|i| group[*i] == number).map(|i| points[i]).collect();
            let mean = |axis: fn(&Point) -> f64| sum(members.iter().map(axis)) / members.len() as f64;
            // Where a cut runs between two strips, the last digit of this decides which of the two it takes.
            (!members.is_empty()).then(|| (mean(|point| point.0), mean(|point| point.1)))
        };
        Groups { middles: (0..points.len()).filter_map(middle).collect() }
    }

    /// The nearest middle of a group, or the point itself when none is close.
    fn snap(&self, point: Point) -> Point {
        let (mut best, mut nearest) = (point, CLOSE);
        for middle in &self.middles {
            let distance = distance(point, *middle);
            if distance <= nearest {
                (best, nearest) = (*middle, distance);
            }
        }
        best
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn close_ends_become_one_node() {
        let corner = Trace::of(&[((0.0, 0.0), (50.0, 0.0)), ((51.0, 2.0), (50.0, 60.0))]);
        assert_eq!(corner.edges.len(), 2);
        let node = corner.nodes[1];
        assert_eq!((node.at, node.degree, node.joint), ((50.5, 1.0), 2, Joint::Ends));
    }

    #[test]
    fn an_end_beside_a_stroke_cuts_it() {
        let tee = Trace::of(&[((0.0, 0.0), (100.0, 0.0)), ((40.0, 2.0), (40.0, 60.0))]);
        let pieces: Vec<(Line, usize)> = tee.edges.iter().map(|edge| (edge.line, edge.stroke)).collect();
        let node = (40.0, 0.0);
        assert_eq!(pieces, [(((0.0, 0.0), node), 1), ((node, (100.0, 0.0)), 1), ((node, (40.0, 60.0)), 2)]);
        assert_eq!((tee.nodes[1].joint, tee.degree_at(node), tee.degree_at((7.0, 7.0))), (Joint::Tee, 3, 1));
    }

    #[test]
    fn strokes_that_cross_are_cut_there() {
        let cross = Trace::of(&[((0.0, 0.0), (100.0, 0.0)), ((50.0, -50.0), (50.0, 50.0))]);
        assert_eq!(cross.edges.len(), 4);
        let node = cross.nodes.iter().find(|node| node.degree == 4).expect("the middle");
        assert_eq!((node.at, node.joint), ((50.0, 0.0), Joint::Crossing));
    }

    /// Counted by the original on the same strokes.
    #[test]
    fn the_net_of_the_drawing() {
        let whole = Trace::whole();
        let count = |joint: Joint| whole.nodes.iter().filter(|node| node.joint == joint).count();
        assert_eq!((whole.edges.len(), whole.nodes.len()), (83, 48));
        assert_eq!([Joint::Ends, Joint::Tee, Joint::Crossing].map(count), [38, 9, 1]);
        assert!(whole.nodes.iter().all(|node| node.degree >= 2));
    }

    #[test]
    fn a_part_of_the_strokes_is_cut_as_the_whole_is() {
        let whole = Trace::whole();
        let part = Trace::of_strokes(&[2, 31]);
        assert!(part.edges.iter().all(|edge| whole.edges.contains(edge)));
        assert!(part.nodes.iter().all(|node| node.degree <= whole.degree_at(node.at)));
    }
}
