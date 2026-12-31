// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A body, prepared for many questions.

use crate::boxes::Boxes;
use crate::ground::Ground;
use crate::rail::Rail;
use crate::{Bend, Spot};
use body::measure::{Bounds, Thing, Tree};
use body::{Body, Shapes, Topology, Trimmed};
use num::{Error, Result, Vec3};

/// A body that is looked at. Make it once and ask it often.
pub struct Subject<'a> {
    pub(crate) shapes: &'a Shapes,
    pub(crate) body: &'a Body,
    pub(crate) topology: &'a Topology,
    /// The number of the face of every triangle.
    pub(crate) owner: Vec<u32>,
    pub(crate) boxes: Boxes,
    pub(crate) grounds: Vec<Ground<'a>>,
    /// One for every edge.
    pub(crate) rails: Vec<Rail<'a>>,
    pub(crate) trimmed: Trimmed<'a>,
    pub(crate) tree: Tree,
}

impl<'a> Subject<'a> {
    /// `topology` is that of the body, as `body::topology` gives it. A body without triangles is refused; a topology of
    /// another body is an `Argument`.
    pub fn new(shapes: &'a Shapes, body: &'a Body, topology: &'a Topology) -> Result<Subject<'a>> {
        let foreign = || Error::argument("the topology does not belong to this body");
        let tree = Tree::new(&body.mesh)?;
        let mut owner = vec![u32::MAX; body.mesh.triangles.len()];
        let mut grounds = Vec::with_capacity(topology.faces.len());
        for (number, face) in (0..).zip(&topology.faces) {
            let surface = shapes.surfaces.get(face.surface as usize).ok_or_else(foreign)?;
            grounds.push(Ground::new(surface, face.reversed));
            for &t in &face.triangles {
                *owner.get_mut(t as usize).ok_or_else(foreign)? = number;
            }
        }
        if owner.contains(&u32::MAX) {
            return Err(foreign());
        }
        let trimmed = Trimmed::new(shapes, body, topology, None)?;
        let rails = topology.edges.iter().map(|edge| Rail::new(&edge.curve)).collect();
        Ok(Subject { shapes, body, topology, owner, boxes: Boxes::new(&body.mesh), grounds, rails, trimmed, tree })
    }

    /// The surfaces on which it lies.
    pub fn shapes(&self) -> &'a Shapes {
        self.shapes
    }

    /// The body itself.
    pub fn body(&self) -> &'a Body {
        self.body
    }

    /// Its faces and edges.
    pub fn topology(&self) -> &'a Topology {
        self.topology
    }

    /// The box around its triangles.
    pub fn bounds(&self) -> Bounds {
        self.tree.bounds()
    }

    /// The same for the functions of `body::measure`.
    pub(crate) fn thing(&self) -> Thing<'_> {
        Thing::Body { shapes: self.shapes, mesh: &self.body.mesh, topology: self.topology, tree: &self.tree }
    }

    /// The place of a face that is nearest to a point close to it, on the exact surface. An `Argument` for a face that is
    /// not there, a `Limit` in a tip, where the face has no direction.
    pub fn spot(&self, face: u32, p: Vec3) -> Result<Spot> {
        let ground = self.ground(face)?;
        let foot = ground.place(p);
        let normal = ground.out(foot.u, foot.v).ok_or_else(|| Error::limit("the face has no direction in its tip"))?;
        Ok(Spot { face, u: foot.u, v: foot.v, point: ground.surface.point(foot.u, foot.v), normal, area: 0.0 })
    }

    pub(crate) fn ground(&self, face: u32) -> Result<&Ground<'a>> {
        self.grounds.get(face as usize).ok_or_else(|| Error::argument("the body has no such face"))
    }

    /// How a face bends at a place. `None` in a tip, and where a spline surface has no normal.
    pub fn bend(&self, spot: &Spot) -> Result<Option<Bend>> {
        let ground = self.ground(spot.face)?;
        Ok(Bend::of(ground.surface, spot.u, spot.v, ground.reversed))
    }

    /// The largest measure of its box: no straight way through the body is longer than twice this.
    pub(crate) fn size(&self) -> f64 {
        let size = self.bounds().size();
        size.x + size.y + size.z
    }
}
