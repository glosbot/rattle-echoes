// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The smallest distance between two things: found on the facets, then taken to the exact surfaces and edges.

use super::approach::{Side, approach};
use super::check::corners;
use super::check::has_triangles;
use super::{Bounds, Gap, SAME, Tree};
use crate::{Mesh, Shapes, Topology};
use geom::Segment;
use num::{Error, Matrix, Result, Vec3};
use std::borrow::Cow;

/// The facets of an edge stay this close to it, in mm: as close as those of a body to its surfaces.
const FACETS: f64 = 0.002;
/// The way to the exact places begins at so many pairs of places on the facets at the most.
const STARTS: usize = 8;

/// One of the two things between which [`apart`] measures.
#[derive(Clone, Debug)]
pub enum Thing<'a> {
    /// A solid, which is full, or a surface body.
    Body {
        /// The surfaces on which it lies.
        shapes: &'a Shapes,
        /// Its triangles.
        mesh: &'a Mesh,
        /// Its faces and edges.
        topology: &'a Topology,
        /// The tree of `mesh`.
        tree: &'a Tree,
    },
    /// One face of a body, without the body behind it.
    Face {
        /// The surfaces on which the body lies.
        shapes: &'a Shapes,
        /// The triangles of the body.
        mesh: &'a Mesh,
        /// The faces and edges of the body.
        topology: &'a Topology,
        /// A number in `Topology::faces`.
        face: usize,
    },
    /// An edge, or any other piece of a curve.
    Edge(Segment),
    /// A corner, or any other point.
    Point(Vec3),
    /// A line without ends.
    Axis {
        /// A point on it.
        origin: Vec3,
        /// Where it leads, with length 1.
        direction: Vec3,
    },
}

/// The smallest distance between two things, and the nearest places on them, in the coordinates of the first one.
/// `place` takes the coordinates of the second one there.
///
/// It is 0 where they touch or overlap, and for whatever lies inside a solid. Up to 1e-6 mm count as 0.
///
/// The facets tell where the two are nearest, and from there the way leads to the nearest places on the exact surfaces
/// and edges. Where the facets are almost equally near in several places, any of these can be the right one, and up to
/// eight of them are tried, as far from each other as they lie. With still more places that differ by less than
/// 0.004 mm for each of the two that is curved, the distance can be too large by as much.
///
/// A `Limit` between two axes. Refused when `place` does more than to move and turn.
pub fn apart(one: &Thing, two: &Thing, place: &Matrix) -> Result<Gap> {
    if place.even_scale() != Some(1.0) || !place.origin.is_finite() {
        return Err(Error::refused("a distance is measured only between things that keep their size"));
    }
    let back = back(place);
    let (gap, rivals) = on_facets(one, two, place, &back)?;
    let [p, q] = gap.points;
    let sides = [Side::new(one, Matrix::IDENTITY, Matrix::IDENTITY), Side::new(two, *place, back)];
    if gap.distance == 0.0 && (sides[0].is_deep(p) || sides[1].is_deep(q)) {
        return Ok(gap);
    }
    let mut best = Gap { distance: f64::INFINITY, points: gap.points };
    for from in spread(gap.points, &rivals) {
        let [p, q] = approach(&sides, from)?;
        let distance = (p - q).length();
        if distance <= SAME {
            return Ok(Gap { distance: 0.0, points: [p; 2] });
        }
        if distance < best.distance {
            best = Gap { distance, points: [p, q] };
        }
    }
    Ok(best)
}

/// The first pair, and of the others those that lie farthest from all before them.
fn spread(first: [Vec3; 2], rivals: &[[Vec3; 2]]) -> Vec<[Vec3; 2]> {
    let beside = |a: &[Vec3; 2], b: &[Vec3; 2]| (a[0] - b[0]).length() + (a[1] - b[1]).length();
    let mut chosen = vec![first];
    let mut alone: Vec<f64> = rivals.iter().map(|rival| beside(rival, &first)).collect();
    while chosen.len() < STARTS {
        let farthest = (0..rivals.len()).max_by(|&a, &b| alone[a].total_cmp(&alone[b]));
        let Some(next) = farthest.filter(|&rival| alone[rival] > SAME).map(|rival| rivals[rival]) else { break };
        chosen.push(next);
        for (alone, rival) in alone.iter_mut().zip(rivals) {
            *alone = alone.min(beside(rival, &next));
        }
    }
    chosen
}

/// Goes back where a matrix came from that only moves and turns.
pub(super) fn back(place: &Matrix) -> Matrix {
    let Matrix { x, y, z, origin } = *place;
    let turn = Matrix {
        x: Vec3::new(x.x, y.x, z.x),
        y: Vec3::new(x.y, y.y, z.y),
        z: Vec3::new(x.z, y.z, z.z),
        origin: Vec3::ZERO,
    };
    Matrix { origin: -turn.vector(origin), ..turn }
}

/// The gap between the facets, and the pairs of places on them that may be as near on the exact things.
fn on_facets(one: &Thing, two: &Thing, place: &Matrix, back: &Matrix) -> Result<(Gap, Vec<[Vec3; 2]>)> {
    let both = |a: &Tree, b: &Tree| {
        let gap = a.gap(b);
        // The facets of either can lie beside it at the right place, and at the one that seems to be nearer.
        (gap, a.pairs_within(b, &gap, gap.distance + 4.0 * FACETS))
    };
    // What is smaller, or has no ends, goes to where the other one is.
    let (gap, rivals) = match (one.tree()?, two.tree()?) {
        (None, None) => return Err(Error::limit("the distance between two axes is not measured")),
        (Some(a), None) => return Ok(both(&a, &two.line(place, a.bounds())?)),
        (None, Some(b)) => both(&one.line(back, b.bounds())?, &b),
        (Some(a), Some(b)) if *place == Matrix::IDENTITY => return Ok(both(&a, &b)),
        (Some(a), Some(b)) if b.triangles.len() <= a.triangles.len() => return Ok(both(&a, &b.moved(place))),
        (Some(a), Some(b)) => both(&a.moved(back), &b),
    };
    let there = |points: [Vec3; 2]| points.map(|p| place.point(p));
    Ok((Gap { points: there(gap.points), ..gap }, rivals.into_iter().map(there).collect()))
}

impl Thing<'_> {
    /// Its facets, in its own coordinates. `None` for an axis, which has no ends.
    fn tree(&self) -> Result<Option<Cow<'_, Tree>>> {
        let none = || Error::argument("an edge or a point has a coordinate that is not a finite number");
        let line = |points: &[Vec3]| Tree::line(points).ok_or_else(none);
        Ok(Some(match self {
            Thing::Body { tree, .. } => Cow::Borrowed(*tree),
            Thing::Face { mesh, topology, face, .. } => {
                let face = topology.faces.get(*face);
                let face = face.filter(|face| !face.triangles.is_empty() && has_triangles(mesh, &face.triangles));
                let face = face.ok_or_else(|| Error::broken("the face does not belong to this body"))?;
                let triangles: Vec<[Vec3; 3]> = face.triangles.iter().map(|&t| corners(mesh, t as usize)).collect();
                Cow::Owned(Tree::build(&triangles, false, vec![triangles[0][0]]))
            }
            Thing::Edge(edge) => {
                let points: Vec<Vec3> = edge.facets(FACETS, &[])?.into_iter().map(|t| edge.curve.point(t)).collect();
                Cow::Owned(line(&points)?)
            }
            Thing::Point(p) => Cow::Owned(line(&[*p])?),
            Thing::Axis { .. } => return Ok(None),
        }))
    }

    /// The part of an axis that passes by a box, in the coordinates to which `place` leads.
    fn line(&self, place: &Matrix, beside: Bounds) -> Result<Tree> {
        let Thing::Axis { origin, direction } = self else { return Err(Error::broken("only an axis has no ends")) };
        let (origin, direction) = (place.point(*origin), place.vector(*direction));
        let middle = origin + direction * (beside.middle() - origin).dot(direction);
        let half = direction * beside.size().length();
        Tree::line(&[middle - half, middle + half]).ok_or_else(|| Error::argument("an axis is not finite"))
    }
}

impl Tree {
    /// The same in another place.
    fn moved(&self, place: &Matrix) -> Tree {
        let triangles: Vec<[Vec3; 3]> = self.triangles.iter().map(|t| t.map(|p| place.point(p))).collect();
        let mut tree = Tree::build(&triangles, self.closed, self.pieces.iter().map(|&p| place.point(p)).collect());
        for number in &mut tree.numbers {
            *number = self.numbers[*number as usize];
        }
        tree
    }
}
