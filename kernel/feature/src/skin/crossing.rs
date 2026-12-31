// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Does a skin cross itself? Its facets are asked, all against all: an edge of one that goes through another one.
//!
//! Facets lie up to `DISTANCE` beside their surface, so two walls that only touch, or nearly do, can cross by twice
//! that at a small angle. Such a crossing is passed over. What is not noticed either: walls that lie exactly in one
//! another.
//!
//! Where points of one wall lie on another one, the walls touch there or go through each other, and the facets alone do
//! not say which. Then the skin is moved by a hair to its one side and to its other one. Walls that only touch come
//! apart on one of these ways; walls that cross do so on both.

use geom::DISTANCE;
use num::{Vec3, side_of_plane};

/// Walls that cross by less than this, in millimetres, only touch.
const TOUCH: f64 = 1e-5;
/// The sine of the angle below which facets of touching walls may cross by twice `DISTANCE`: 5 degrees.
const SHALLOW: f64 = 0.087;
/// Facets that a plane keeps apart by more than this, in millimetres, neither cross nor touch: twice `TOUCH`.
const APART: f64 = 2e-5;
/// The hair by which a skin is moved to see whether walls that touch also cross, in millimetres.
const HAIR: f64 = 1e-4;
/// At most so many crossings are looked at then.
const MANY: usize = 1000;
/// At most so many facets are in a leaf of the tree.
const LEAF: usize = 4;

/// The facets of a skin, and where each of them lies along the loft.
pub(super) struct Facets<'a> {
    pub points: &'a [Vec3],
    pub triangles: &'a [[u32; 3]],
    pub surfaces: &'a [u32],
}

/// Two facets that cross, and where.
pub(super) struct Crossing {
    pub facets: [usize; 2],
    pub place: Vec3,
}

/// What a facet is asked again and again.
struct Plate {
    corners: [Vec3; 3],
    /// Of length one. None where the corners lie on one line.
    normal: Option<Vec3>,
    /// At least as long as each of its edges.
    long: f64,
}

struct Found {
    all: Vec<Crossing>,
    /// Somewhere walls touch without crossing.
    touches: bool,
}

struct Leaf {
    low: Vec3,
    high: Vec3,
    /// The facets of this part in the order of the tree.
    from: usize,
    to: usize,
    /// The numbers of its halves.
    parts: Option<[usize; 2]>,
}

struct Tree {
    order: Vec<usize>,
    leaves: Vec<Leaf>,
}

impl Facets<'_> {
    fn corners(&self, i: usize) -> [Vec3; 3] {
        self.triangles[i].map(|point| self.points[point as usize])
    }

    /// The first crossing that is found.
    pub fn crossing(&self) -> Option<Crossing> {
        if let Some(fold) = self.fold() {
            return Some(fold);
        }
        let mut found = self.crossings(1);
        if found.all.is_empty() && found.touches {
            return self.through();
        }
        found.all.pop()
    }

    /// A crossing that stays when the skin is moved to its one side and to its other one.
    fn through(&self) -> Option<Crossing> {
        let mut ways = vec![Vec3::ZERO; self.points.len()];
        for (i, triangle) in self.triangles.iter().enumerate() {
            let [a, b, c] = self.corners(i);
            let normal = (b - a).cross(c - a);
            triangle.iter().for_each(|&point| ways[point as usize] = ways[point as usize] + normal);
        }
        let moved = |by: f64| -> Vec<Crossing> {
            let way = |way: &Vec3| way.unit().unwrap_or(Vec3::ZERO) * by;
            let points: Vec<Vec3> = self.points.iter().zip(&ways).map(|(point, own)| *point + way(own)).collect();
            Facets { points: &points, ..*self }.crossings(MANY).all
        };
        // Where facets lie flat on each other the hair says nothing
        let steep = |crossing: &Crossing| {
            let normal = |i: usize| {
                let [a, b, c] = self.corners(i);
                (b - a).cross(c - a).unit()
            };
            let [one, two] = crossing.facets.map(normal);
            one.zip(two).is_some_and(|(one, two)| one.cross(two).length() >= SHALLOW)
        };
        let mut inside = moved(-HAIR);
        inside.retain(steep);
        if inside.is_empty() {
            return None;
        }
        let long = |crossing: &Crossing| {
            crossing
                .facets
                .iter()
                .map(|&i| {
                    let [a, b, c] = self.corners(i);
                    (b - a).length().max((c - b).length()).max((a - c).length())
                })
                .fold(0.0, f64::max)
        };
        let mut outside = moved(HAIR);
        outside.retain(steep);
        inside
            .into_iter()
            .find(|one| outside.iter().any(|two| (one.place - two.place).length() <= long(one).max(long(two))))
    }

    /// The first crossings, at most `most`.
    fn crossings(&self, most: usize) -> Found {
        let plates: Vec<Plate> = (0..self.triangles.len()).map(|i| Plate::new(self.corners(i))).collect();
        let tree = Tree::new(&plates);
        let mut found = Found { all: Vec::new(), touches: false };
        let mut waiting = vec![(0, 0)];
        while let Some((a, b)) = waiting.pop() {
            let (one, two) = (&tree.leaves[a], &tree.leaves[b]);
            if a != b && !meets(one, two) {
                continue;
            }
            match (one.parts, two.parts) {
                (Some([c, d]), Some(_)) if a == b => waiting.extend([(c, c), (d, d), (c, d)]),
                (Some([c, d]), None) => waiting.extend([(c, b), (d, b)]),
                (None, Some([c, d])) => waiting.extend([(a, c), (a, d)]),
                (Some([c, d]), Some([e, f])) => waiting.extend([(c, e), (c, f), (d, e), (d, f)]),
                (None, None) => {
                    for i in one.from..one.to {
                        for k in if a == b { i + 1 } else { two.from }..two.to {
                            let facets = [tree.order[i], tree.order[k]];
                            let [first, second] = facets.map(|facet| &plates[facet]);
                            if first.leaves(second) || second.leaves(first) {
                                continue;
                            }
                            if let Some(place) = self.cross(facets, [first, second]) {
                                found.all.push(Crossing { facets, place });
                                if found.all.len() >= most {
                                    return found;
                                }
                            } else if !found.touches {
                                found.touches = self.touch(facets);
                            }
                        }
                    }
                }
            }
        }
        found
    }

    /// Does a corner of one facet lie on the other one, or an edge on an edge, without being the same point?
    fn touch(&self, [one, two]: [usize; 2]) -> bool {
        let (first, second) = (self.triangles[one], self.triangles[two]);
        if first.iter().any(|point| second.contains(point)) {
            return false;
        }
        let (first, second) = (self.corners(one), self.corners(two));
        let on = |points: [Vec3; 3], facet: [Vec3; 3]| points.iter().any(|point| lies_on(*point, facet));
        let edges = |[a, b, c]: [Vec3; 3]| [[a, b], [b, c], [c, a]];
        on(first, second)
            || on(second, first)
            || edges(first).iter().any(|one| edges(second).iter().any(|two| meet(*one, *two)))
    }

    /// Where a face turns back on itself: neighbours on one surface that look against each other.
    fn fold(&self) -> Option<Crossing> {
        let mut sides: Vec<(u32, u32, usize)> = Vec::new();
        for (i, triangle) in self.triangles.iter().enumerate() {
            for k in 0..3 {
                let (a, b) = (triangle[k], triangle[(k + 1) % 3]);
                sides.push((a.min(b), a.max(b), i));
            }
        }
        sides.sort_unstable();
        for pair in sides.windows(2) {
            let ((a, b, one), (c, d, two)) = (pair[0], pair[1]);
            if (a, b) != (c, d) || self.surfaces[one] != self.surfaces[two] {
                continue;
            }
            let normal = |i: usize| {
                let [a, b, c] = self.corners(i);
                (b - a).cross(c - a)
            };
            let height = |i: usize, normal: Vec3| {
                let [a, b, c] = self.corners(i);
                let long = (b - a).length().max((c - b).length()).max((a - c).length());
                if long > 0.0 { normal.length() / long } else { 0.0 }
            };
            let (n, m) = (normal(one), normal(two));
            if n.dot(m) < -0.5 * n.length() * m.length() && height(one, n).min(height(two, m)) > 2.0 * DISTANCE {
                let place = (self.points[a as usize] + self.points[b as usize]) / 2.0;
                return Some(Crossing { facets: [one, two], place });
            }
        }
        None
    }

    fn cross(&self, [one, two]: [usize; 2], [first_plate, second_plate]: [&Plate; 2]) -> Option<Vec3> {
        let (first, second) = (self.triangles[one], self.triangles[two]);
        let shared = first.iter().filter(|point| second.contains(point)).count();
        if shared > 1 {
            return None;
        }
        for (from, to, own, other) in
            [(first, second, first_plate, second_plate), (second, first, second_plate, first_plate)]
        {
            let (Some(turned), Some(normal)) = (own.normal, other.normal) else { continue };
            let heights = own.corners.map(|corner| (corner - other.corners[0]).dot(normal));
            let is_shallow = normal.cross(turned).length() < SHALLOW;
            for k in 0..3 {
                let (i, next) = (k, (k + 1) % 3);
                // Both ends have to lie so far from the plane, on its two sides
                let deep = heights[i].abs().min(heights[next].abs());
                let too_near = deep <= TOUCH || is_shallow && deep <= 2.0 * DISTANCE;
                if too_near || heights[i] * heights[next] > 0.0 || to.contains(&from[i]) || to.contains(&from[next]) {
                    continue;
                }
                if pierce([own.corners[i], own.corners[next]], other.corners) {
                    let share = heights[i].abs() / (heights[i].abs() + heights[next].abs());
                    return Some(own.corners[i] + (own.corners[next] - own.corners[i]) * share);
                }
            }
        }
        None
    }
}

impl Plate {
    fn new([a, b, c]: [Vec3; 3]) -> Plate {
        let edges = [b - a, c - b, a - c];
        let long = edges.iter().map(|edge| edge.dot(*edge)).fold(0.0, f64::max).sqrt();
        Plate { corners: [a, b, c], normal: edges[0].cross(c - a).unit(), long }
    }

    /// Does the plane of this facet, or one that stands on it in an edge, keep the other facet away from it?
    fn leaves(&self, other: &Plate) -> bool {
        let Some(normal) = self.normal else { return false };
        let [a, b, c] = other.corners;
        let heights = [a, b, c].map(|corner| (corner - self.corners[0]).dot(normal));
        if heights.iter().all(|&height| height > APART) || heights.iter().all(|&height| height < -APART) {
            return true;
        }
        (0..3).any(|k| {
            let from = self.corners[k];
            let inwards = normal.cross(self.corners[(k + 1) % 3] - from);
            [a, b, c].iter().all(|&corner| (corner - from).dot(inwards) < -APART * self.long)
        })
    }
}

impl Tree {
    fn new(plates: &[Plate]) -> Tree {
        let bounds = |Plate { corners: [a, b, c], .. }: &Plate| (least(least(*a, *b), *c), most(most(*a, *b), *c));
        let boxes: Vec<(Vec3, Vec3)> = plates.iter().map(bounds).collect();
        let mut tree = Tree { order: (0..boxes.len()).collect(), leaves: Vec::new() };
        tree.grow(&boxes, 0, boxes.len());
        tree
    }

    /// Adds the part of the tree for some facets and returns its number.
    fn grow(&mut self, boxes: &[(Vec3, Vec3)], from: usize, to: usize) -> usize {
        let far = Vec3::new(f64::INFINITY, f64::INFINITY, f64::INFINITY);
        let bounds = |own: &[usize]| {
            own.iter().fold((far, -far), |(low, high), &i| (least(low, boxes[i].0), most(high, boxes[i].1)))
        };
        let (low, high) = bounds(&self.order[from..to]);
        let number = self.leaves.len();
        self.leaves.push(Leaf { low, high, from, to, parts: None });
        if to - from > LEAF {
            let size = high - low;
            let along = |i: usize| {
                let middle = boxes[i].0 + boxes[i].1;
                if size.x >= size.y && size.x >= size.z {
                    middle.x
                } else if size.y >= size.z {
                    middle.y
                } else {
                    middle.z
                }
            };
            // Only the half to which each belongs counts, not the order in it
            let half = (from + to) / 2;
            self.order[from..to]
                .select_nth_unstable_by(half - from, |&a, &b| along(a).total_cmp(&along(b)).then(a.cmp(&b)));
            let one = self.grow(boxes, from, half);
            let two = self.grow(boxes, half, to);
            self.leaves[number].parts = Some([one, two]);
        }
        number
    }
}

fn least(a: Vec3, b: Vec3) -> Vec3 {
    Vec3::new(a.x.min(b.x), a.y.min(b.y), a.z.min(b.z))
}

fn most(a: Vec3, b: Vec3) -> Vec3 {
    Vec3::new(a.x.max(b.x), a.y.max(b.y), a.z.max(b.z))
}

fn meets(a: &Leaf, b: &Leaf) -> bool {
    a.low.x <= b.high.x
        && b.low.x <= a.high.x
        && a.low.y <= b.high.y
        && b.low.y <= a.high.y
        && a.low.z <= b.high.z
        && b.low.z <= a.high.z
}

/// Does an edge go through the inside of a facet? Not where it only touches it.
fn pierce([a, b]: [Vec3; 2], [p, q, r]: [Vec3; 3]) -> bool {
    let (above, below) = (side_of_plane(p, q, r, a), side_of_plane(p, q, r, b));
    if above.is_eq() || below.is_eq() || above == below {
        return false;
    }
    let sides = [side_of_plane(a, b, p, q), side_of_plane(a, b, q, r), side_of_plane(a, b, r, p)];
    sides[0].is_ne() && sides.iter().all(|side| *side == sides[0])
}

/// Is a point within `TOUCH` of a facet?
fn lies_on(point: Vec3, [a, b, c]: [Vec3; 3]) -> bool {
    let Some(normal) = (b - a).cross(c - a).unit() else { return false };
    (point - a).dot(normal).abs() <= TOUCH
        && [(a, b), (b, c), (c, a)].iter().all(|&(from, to)| {
            let inwards = normal.cross(to - from);
            (point - from).dot(inwards) >= -TOUCH * inwards.length()
        })
}

/// Do two edges come within `TOUCH` of each other, inside of both?
fn meet([a, b]: [Vec3; 2], [c, d]: [Vec3; 2]) -> bool {
    let (one, two) = (b - a, d - c);
    let across = one.cross(two);
    let square = across.dot(across);
    if square <= 1e-12 * one.dot(one) * two.dot(two) || (c - a).dot(across).abs() > TOUCH * square.sqrt() {
        return false;
    }
    let share = (c - a).cross(two).dot(across) / square;
    let other = (c - a).cross(one).dot(across) / square;
    (0.0..=1.0).contains(&share) && (0.0..=1.0).contains(&other)
}
