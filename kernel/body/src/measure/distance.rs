// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The smallest distance between two bodies.

use super::Tree;
use super::nearest::{foot_in_triangle, nearest_on_line, square};
use num::{Vec3, side_of_plane};
use std::cmp::Ordering;

/// The smallest distance between two bodies.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gap {
    /// In millimetres, never negative: 0 also where the bodies overlap.
    pub distance: f64,
    /// The nearest points, on the first and on the second body. With a distance of 0 both are the same common point.
    pub points: [Vec3; 2],
}

/// A tree with no more nodes than this has only a few triangles.
const FEW: usize = 7;

impl Tree {
    /// The smallest distance to another body, a line or a point (see `Tree::line`). A solid is full: the distance is
    /// 0 for whatever lies inside it. Where only the surface counts, `nearest` answers for a point.
    ///
    /// It is measured between the facets. Each curved surface can make it wrong by up to 0.002 mm.
    pub fn gap(&self, other: &Tree) -> Gap {
        // Going to and fro between the two finds a good pair at once, mostly the best one.
        let mut best = Best { square: f64::INFINITY, points: [Vec3::ZERO; 2] };
        let mut p = self.bounds().middle();
        for _ in 0..20 {
            let q = other.nearest(p).point;
            p = self.nearest(q).point;
            if !best.improve(p, q) {
                break;
            }
        }
        self.search(other, best.points).pairs([0, 0], &mut best);
        if best.square > 0.0 {
            for (solid, guest) in [(self, other), (other, self)] {
                if solid.closed
                    && let Some(&inside) = guest.pieces.iter().find(|&&p| solid.encloses(p))
                {
                    return Gap { distance: 0.0, points: [inside; 2] };
                }
            }
        }
        Gap { distance: best.square.sqrt(), points: best.points }
    }

    /// The smallest distance between the facets of both when it is below `reach`, and none otherwise. That is far quicker
    /// than `gap` for two skins with the same distance everywhere. What lies inside a solid does not count here.
    pub fn gap_within(&self, other: &Tree, reach: f64) -> Option<Gap> {
        if reach <= 0.0 {
            return None;
        }
        let limit = reach * reach;
        let q = other.nearest(self.bounds().middle()).point;
        let p = self.nearest(q).point;
        let mut best = Best { square: limit, points: [p, q] };
        best.improve(p, q);
        self.search(other, [p, q]).pairs([0, 0], &mut best);
        (best.square < limit).then(|| Gap { distance: best.square.sqrt(), points: best.points })
    }

    /// Places on both that are at most `reach` apart, one from each of them. For each few triangles of this tree that
    /// are so near it is their nearest pair. `gap` is what the function above has found.
    pub(super) fn pairs_within(&self, other: &Tree, gap: &Gap, reach: f64) -> Vec<[Vec3; 2]> {
        let search = self.search(other, gap.points);
        let limit = reach * reach;
        let nearest = |node: usize| {
            let mut best = Best { square: limit, points: gap.points };
            if !best.beats(search.least([node, 0])) {
                search.pairs([node, 0], &mut best);
            }
            (best.square < limit).then_some(best.points)
        };
        (0..self.nodes.len()).filter(|&node| self.nodes[node].count > 0).filter_map(nearest).collect()
    }

    /// No two points are nearer than the bodies are apart along any one direction. The direction of a pair that is
    /// nearly the best one therefore proves at once, for most of both bodies, that nothing there is nearer.
    ///
    /// That looks at every triangle once. For a few triangles against many it would take longer than the search itself,
    /// so there only the boxes tell what can be left out.
    fn search<'a>(&'a self, other: &'a Tree, [from, to]: [Vec3; 2]) -> Search<'a> {
        if self.nodes.len().min(other.nodes.len()) <= FEW {
            return Search { trees: [self, other], reach: None };
        }
        let along = (to - from).unit().unwrap_or(Vec3::ZERO);
        Search { trees: [self, other], reach: Some([self.reach(from, along), other.reach(from, -along)]) }
    }

    /// For each node how far its triangles reach along a direction, counted from a point.
    fn reach(&self, from: Vec3, along: Vec3) -> Vec<f64> {
        let mut reach = vec![f64::NEG_INFINITY; self.nodes.len()];
        for node in (0..self.nodes.len()).rev() {
            let here = self.nodes[node];
            let start = here.start as usize;
            reach[node] = if here.count == 0 {
                reach[node + 1].max(reach[start])
            } else {
                let corners = self.triangles[start..start + here.count as usize].iter().flatten();
                corners.fold(f64::NEG_INFINITY, |far, &p| far.max((p - from).dot(along)))
            };
        }
        reach
    }
}

struct Best {
    square: f64,
    points: [Vec3; 2],
}

impl Best {
    fn improve(&mut self, p: Vec3, q: Vec3) -> bool {
        let square = square(p - q);
        let better = square < self.square;
        if better {
            *self = Best { square, points: [p, q] };
        }
        better
    }

    /// Whether a pair that is at least this far apart can be left out. The last digits do not count, or bodies with
    /// parallel faces would be compared triangle by triangle.
    fn beats(&self, least: f64) -> bool {
        least * (1.0 + 1e-12) >= self.square
    }
}

struct Search<'a> {
    trees: [&'a Tree; 2],
    /// What `Tree::reach` says of both.
    reach: Option<[Vec<f64>; 2]>,
}

impl Search<'_> {
    /// No points of these two nodes are nearer to each other than this; its square.
    fn least(&self, nodes: [usize; 2]) -> f64 {
        let between = self.reach.as_ref().map_or(0.0, |[one, two]| -one[nodes[0]] - two[nodes[1]]);
        let boxes = self.trees[0].nodes[nodes[0]].bounds.square_to(&self.trees[1].nodes[nodes[1]].bounds);
        if between > 0.0 { boxes.max(between * between) } else { boxes }
    }

    fn pairs(&self, nodes: [usize; 2], best: &mut Best) {
        let here = [self.trees[0].nodes[nodes[0]], self.trees[1].nodes[nodes[1]]];
        if here[0].count > 0 && here[1].count > 0 {
            let of = |i: usize| {
                let start = here[i].start as usize;
                &self.trees[i].triangles[start..start + here[i].count as usize]
            };
            for a in of(0) {
                for b in of(1) {
                    between_triangles(a, b, best);
                }
            }
            return;
        }
        // Split the larger of the two boxes.
        let size = |i: usize| {
            if here[i].count > 0 { -1.0 } else { square(here[i].bounds.size()) }
        };
        let split = if size(0) >= size(1) { 0 } else { 1 };
        let mut one = nodes;
        let mut two = nodes;
        one[split] += 1;
        two[split] = here[split].start as usize;
        let (least_one, least_two) = (self.least(one), self.least(two));
        let order = [(least_one, one), (least_two, two)];
        for (least, next) in if least_one <= least_two { order } else { [order[1], order[0]] } {
            if !best.beats(least) {
                self.pairs(next, best);
            }
        }
    }
}

fn between_triangles(a: &[Vec3; 3], b: &[Vec3; 3], best: &mut Best) {
    // The planes of the triangles tell most pairs apart that are too far from each other.
    if best.beats(beside(a, b)) || best.beats(beside(b, a)) {
        return;
    }
    for i in 0..3 {
        for j in 0..3 {
            let (p, q) = nearest_on_lines([a[i], a[(i + 1) % 3]], [b[j], b[(j + 1) % 3]]);
            best.improve(p, q);
        }
    }
    for i in 0..3 {
        if let Some(q) = foot_in_triangle(a[i], b) {
            best.improve(a[i], q);
        }
        if let Some(p) = foot_in_triangle(b[i], a) {
            best.improve(p, b[i]);
        }
    }
    for i in 0..3 {
        if let Some(p) = crossing(a[i], a[(i + 1) % 3], b).or_else(|| crossing(b[i], b[(i + 1) % 3], a)) {
            best.improve(p, p);
        }
    }
}

/// The square of the distance between the plane of `a` and the triangle `b`, 0 when the plane cuts it.
fn beside(a: &[Vec3; 3], b: &[Vec3; 3]) -> f64 {
    let normal = (a[1] - a[0]).cross(a[2] - a[0]);
    let size = square(normal);
    let [x, y, z] = b.map(|p| (p - a[0]).dot(normal));
    let least = x.min(y).min(z).max(-(x.max(y).max(z)));
    if least > 0.0 && size > 0.0 { least * least / size } else { 0.0 }
}

/// Where the line from p to q passes through the triangle, when p and q lie on different sides of it.
fn crossing(p: Vec3, q: Vec3, &[a, b, c]: &[Vec3; 3]) -> Option<Vec3> {
    let (start, end) = (side_of_plane(a, b, c, p), side_of_plane(a, b, c, q));
    if start == Ordering::Equal || end != start.reverse() {
        return None;
    }
    // Seen from p the triangle turns one way, so q must lie on the same side of all three planes through p.
    let around = [side_of_plane(p, a, b, q), side_of_plane(p, b, c, q), side_of_plane(p, c, a, q)];
    if around.contains(&start) {
        return None;
    }
    let normal = (b - a).cross(c - a);
    let (before, behind) = ((p - a).dot(normal), (q - a).dot(normal));
    if before == behind { Some(p) } else { Some(p + (q - p) * (before / (before - behind)).clamp(0.0, 1.0)) }
}

/// The nearest points of two lines from point to point, either of which may be a single point.
fn nearest_on_lines([a, b]: [Vec3; 2], [c, d]: [Vec3; 2]) -> (Vec3, Vec3) {
    let (u, v, w) = (b - a, d - c, a - c);
    let (uu, uv, vv) = (u.dot(u), u.dot(v), v.dot(v));
    let (uw, vw) = (u.dot(w), v.dot(w));
    let across = uu * vv - uv * uv;
    let s = if across > 0.0 { ((uv * vw - vv * uw) / across).clamp(0.0, 1.0) } else { 0.0 };
    let q = nearest_on_line(a + u * s, c, d);
    (nearest_on_line(q, a, b), q)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_whose_extensions_would_meet() {
        // The second line crosses the x axis at 1.5, half a millimetre behind the end of the first.
        let one = [Vec3::ZERO, Vec3::X];
        let two = [Vec3::new(0.5, -1.0, 0.0), Vec3::new(3.5, 2.0, 0.0)];
        for one in [one, [one[1], one[0]]] {
            for two in [two, [two[1], two[0]]] {
                let (p, q) = nearest_on_lines(one, two);
                assert!((p - Vec3::X).length() < 1e-15, "{p:?}");
                assert!((q - Vec3::new(1.25, -0.25, 0.0)).length() < 1e-15, "{q:?}");
            }
        }
    }
}
