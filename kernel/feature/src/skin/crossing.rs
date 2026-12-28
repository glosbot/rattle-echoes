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
        let tree = self.tree();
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
                            if let Some(place) = self.cross(facets) {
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

    fn cross(&self, [one, two]: [usize; 2]) -> Option<Vec3> {
        let (first, second) = (self.triangles[one], self.triangles[two]);
        let shared = first.iter().filter(|point| second.contains(point)).count();
        if shared > 1 {
            return None;
        }
        for (from, to) in [(first, second), (second, first)] {
            let plane = to.map(|point| self.points[point as usize]);
            for k in 0..3 {
                let (a, b) = (from[k], from[(k + 1) % 3]);
                if to.contains(&a) || to.contains(&b) {
                    continue;
                }
                let edge = [a, b].map(|point| self.points[point as usize]);
                let third = self.points[from[(k + 2) % 3] as usize];
                if let Some(place) = pierce(edge, third, plane) {
                    return Some(place);
                }
            }
        }
        None
    }

    fn tree(&self) -> Tree {
        let boxes: Vec<(Vec3, Vec3)> = (0..self.triangles.len())
            .map(|i| {
                let [a, b, c] = self.corners(i);
                (least(least(a, b), c), most(most(a, b), c))
            })
            .collect();
        let mut tree = Tree { order: (0..boxes.len()).collect(), leaves: Vec::new() };
        tree.grow(&boxes, 0, boxes.len());
        tree
    }
}

impl Tree {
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
            self.order[from..to].sort_by(|&a, &b| along(a).total_cmp(&along(b)));
            let half = (from + to) / 2;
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

/// Where an edge goes through the inside of a facet. None where it only touches it. `third` is the third corner of the
/// facet with the edge.
fn pierce([a, b]: [Vec3; 2], third: Vec3, [p, q, r]: [Vec3; 3]) -> Option<Vec3> {
    let (above, below) = (side_of_plane(p, q, r, a), side_of_plane(p, q, r, b));
    if above.is_eq() || below.is_eq() || above == below {
        return None;
    }
    let sides = [side_of_plane(a, b, p, q), side_of_plane(a, b, q, r), side_of_plane(a, b, r, p)];
    if sides[0].is_eq() || sides.iter().any(|side| *side != sides[0]) {
        return None;
    }
    let (normal, own) = ((q - p).cross(r - p).unit()?, (b - a).cross(third - a).unit()?);
    let (high, low) = ((a - p).dot(normal).abs(), (b - p).dot(normal).abs());
    let deep = high.min(low);
    if deep <= TOUCH || normal.cross(own).length() < SHALLOW && deep <= 2.0 * DISTANCE {
        return None;
    }
    Some(a + (b - a) * (high / (high + low)))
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
