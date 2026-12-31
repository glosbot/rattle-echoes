// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The placed copies of bodies for [`clashes`](super::clashes) and [`faces_within`](super::faces_within): the work on
//! a body is done once for all its copies.

use super::apart::Thing;
use super::{Bounds, Tree};
use crate::{Body, Border, Mesh, Shapes, Topology, topology};
use num::{Error, Matrix, Result, Vec3};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

/// The mirror at the plane x = 0, which turns a mirrored placement into one that only moves and turns.
const MIRROR: Matrix = Matrix { x: Vec3 { x: -1.0, y: 0.0, z: 0.0 }, y: Vec3::Y, z: Vec3::Z, origin: Vec3::ZERO };

/// A body, or its mirror image, with what is worked out of it once.
pub(super) struct Proto<'a> {
    pub shapes: Cow<'a, Shapes>,
    pub body: Cow<'a, Body>,
    pub tree: Tree,
    /// Filled by [`Proto::finish`].
    pub topology: Option<Topology>,
}

/// One copy of a body where it stands.
pub(super) struct Placed {
    /// A number in the list of protos.
    pub proto: usize,
    /// From the coordinates of the proto to the world; it only moves and turns.
    pub place: Matrix,
    /// The box around the facets there.
    pub bounds: Bounds,
}

impl Placed {
    /// The copies of these parts, and the bodies that they are copies of. With `solids`, only solids are taken.
    pub fn all<'a>(
        shapes: &'a Shapes,
        parts: &[(&'a Body, Matrix)],
        solids: bool,
    ) -> Result<(Vec<Proto<'a>>, Vec<Placed>)> {
        let mut protos: Vec<Proto<'a>> = Vec::new();
        let mut known = BTreeMap::new();
        let mut placed = Vec::with_capacity(parts.len());
        for (number, &(body, place)) in parts.iter().enumerate() {
            let scale = place.even_scale().filter(|s| (s.abs() - 1.0).abs() == 0.0 && place.origin.is_finite());
            let Some(scale) = scale else {
                return Err(Error::refused(format!("part {number}: a matrix may only move, turn and mirror")));
            };
            if solids && !body.solid {
                return Err(Error::refused(format!("part {number} is a surface body, which has no volume to overlap")));
            }
            if body.mesh.triangles.is_empty() {
                return Err(Error::refused(format!("part {number} is an empty body")));
            }
            let mirrored = scale < 0.0;
            let key = (std::ptr::from_ref(body) as usize, mirrored);
            let proto = match known.get(&key) {
                Some(&proto) => proto,
                None => {
                    let (shapes, body) = if mirrored {
                        let mut own = Shapes::default();
                        let body = put(shapes, body, &MIRROR, &mut own)?;
                        (Cow::Owned(own), Cow::Owned(body))
                    } else {
                        (Cow::Borrowed(shapes), Cow::Borrowed(body))
                    };
                    let tree = Tree::new(&body.mesh)?;
                    if solids && !tree.closed {
                        return Err(Error::refused(format!("part {number} is not closed: it has no volume")));
                    }
                    protos.push(Proto { shapes, body, tree, topology: None });
                    known.insert(key, protos.len() - 1);
                    protos.len() - 1
                }
            };
            // The mirror is its own way back, so this leads from the mirrored body to where the part stands.
            let place = if mirrored { MIRROR.then(&place) } else { place };
            let mut bounds = Bounds::NOTHING;
            for &p in &protos[proto].body.mesh.points {
                bounds.add(place.point(p));
            }
            if !(bounds.min.is_finite() && bounds.max.is_finite()) {
                return Err(Error::argument(format!("part {number} has a corner that is not a finite number")));
            }
            placed.push(Placed { proto, place, bounds });
        }
        Ok((protos, placed))
    }

    /// The tree of the triangles where the copy stands.
    pub fn tree(&self, protos: &[Proto]) -> Result<Tree> {
        let tree = &protos[self.proto].tree;
        let triangles: Vec<[Vec3; 3]> = tree.triangles.iter().map(|t| t.map(|p| self.place.point(p))).collect();
        let pieces = tree.pieces.iter().map(|&p| self.place.point(p)).collect();
        Ok(Tree::build(&triangles, tree.closed, pieces))
    }

    /// The copy as a thing to measure from, in the coordinates of its proto. [`Proto::finish`] has to have run.
    pub fn thing<'b>(&self, protos: &'b [Proto]) -> Result<Thing<'b>> {
        let proto = &protos[self.proto];
        let topology =
            proto.topology.as_ref().ok_or_else(|| Error::broken("the faces of a body are not worked out"))?;
        Ok(Thing::Body { shapes: &proto.shapes, mesh: &proto.body.mesh, topology, tree: &proto.tree })
    }

    /// The body where the copy stands, on the table `into`.
    pub fn body(&self, protos: &[Proto], into: &mut Shapes) -> Result<Body> {
        let proto = &protos[self.proto];
        put(&proto.shapes, &proto.body, &self.place, into)
    }
}

impl Proto<'_> {
    /// Works out the faces and edges of a proto, once.
    pub fn finish(protos: &mut [Proto], number: usize) -> Result<()> {
        let proto = &mut protos[number];
        if proto.topology.is_none() {
            proto.topology = Some(topology(&proto.shapes, &proto.body)?);
        }
        Ok(())
    }
}

/// The body moved by a matrix that keeps sizes, with its surfaces and stored borders in the table `into`.
fn put(shapes: &Shapes, body: &Body, matrix: &Matrix, into: &mut Shapes) -> Result<Body> {
    let old: BTreeSet<u32> = body.mesh.surfaces.iter().copied().collect();
    let mut numbers = BTreeMap::new();
    let mut taken = BTreeSet::new();
    for &old in &old {
        let surface = shapes.surfaces.get(old as usize);
        let surface = surface.ok_or_else(|| Error::argument("a body belongs to another table of surfaces"))?;
        let surface = surface.moved(matrix).ok_or_else(|| Error::broken("a surface does not follow its body"))?;
        let mut new = into.number(surface.clone());
        // The parts of a divided face have numbers of their own for one surface, and have to keep that.
        if !taken.insert(new) {
            new = into.surfaces.len() as u32;
            into.surfaces.push(surface);
        }
        numbers.insert(old, new);
    }
    for border in &shapes.borders {
        if let [Some(&a), Some(&b)] = border.surfaces.map(|old| numbers.get(&old)) {
            let curve = border.curve.moved(matrix).ok_or_else(|| Error::broken("a border does not follow its body"))?;
            let border = Border { surfaces: [a.min(b), a.max(b)], curve };
            if !into.borders.contains(&border) {
                into.borders.push(border);
            }
        }
    }
    let mut triangles = body.mesh.triangles.clone();
    if matrix.determinant() < 0.0 {
        triangles.iter_mut().for_each(|t| t.swap(1, 2));
    }
    let points = body.mesh.points.iter().map(|p| matrix.point(*p)).collect();
    let surfaces = body.mesh.surfaces.iter().map(|old| numbers[old]).collect();
    Ok(Body { mesh: Mesh { points, triangles, surfaces }, solid: body.solid })
}
