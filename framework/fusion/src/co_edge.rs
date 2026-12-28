// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The way around a border of a face, edge by edge.

use crate::base::class;
use crate::collection::{inside, pick};
use crate::loft::assume;
use crate::table::table;
use crate::table::{Class, call, get};
use crate::{BASE, BRepEdge, BRepLoop, Base, Collection, Give, Item, Object, Result};

class!(
    /// The edges of a border in the order in which they follow each other. Seen from outside of the body, the face lies
    /// on the left of this way: it goes counter-clockwise around the face and clockwise around a hole.
    BRepCoEdges: Base, BREP_CO_EDGES
);

pub static BREP_CO_EDGES: Class = table!(
    fusion,
    "BRepCoEdges",
    Some(&BASE),
    &[
        get("count", |o| BRepCoEdges::of(o).count().give()),
        call("item", &["index"], |o, a| BRepCoEdges::of(o).at(a.at(0)?).give()),
    ],
);

impl BRepLoop {
    /// Where Fusion begins and which way it goes is not known, and the report says so.
    pub fn co_edges(&self) -> Result<BRepCoEdges> {
        self.app()?.change(|session| {
            assume(session, "BRepLoop.coEdges: which edge is the first, and that the face lies on the left of the way");
            Ok(())
        })?;
        self.same()
    }
}

impl Collection for BRepCoEdges {
    type Part = BRepCoEdge;

    fn count(&self) -> Result<usize> {
        let Item::Loop(_, _, face, border) = *self.0.item() else {
            return Err(self.strange());
        };
        let (_, _, topology) = self.shape()?;
        let face = topology.faces.get(face as usize).ok_or_else(|| self.strange())?;
        Ok(face.loops.get(border as usize).ok_or_else(|| self.strange())?.edges.len())
    }

    fn item(&self, index: usize) -> Result<BRepCoEdge> {
        let Item::Loop(id, version, face, border) = *self.0.item() else {
            return Err(self.strange());
        };
        self.other(Item::CoEdge(id, version, [face, border, inside(index, self.count()?)?]))
    }
}

class!(
    /// An edge as the border of one of its two faces.
    BRepCoEdge: Base, BREP_CO_EDGE
);

pub static BREP_CO_EDGE: Class = table!(
    fusion,
    "BRepCoEdge",
    Some(&BASE),
    &[
        get("edge", |o| BRepCoEdge::of(o).edge().give()),
        get("isOpposedToEdge", |o| BRepCoEdge::of(o).is_opposed_to_edge().give()),
    ],
);

impl BRepCoEdge {
    /// The number of its edge, and whether the way around the face goes from the end of the edge to its start.
    fn side(&self) -> Result<(u32, bool)> {
        let Item::CoEdge(_, _, [face, border, number]) = *self.0.item() else {
            return Err(self.strange());
        };
        let (_, _, topology) = self.shape()?;
        let face = topology.faces.get(face as usize).ok_or_else(|| self.strange())?;
        let border = face.loops.get(border as usize).ok_or_else(|| self.strange())?;
        pick(&border.edges, number as usize)
    }

    /// The edge itself, the same one for both of its faces.
    pub fn edge(&self) -> Result<BRepEdge> {
        let (id, version, _) = self.shape()?;
        self.other(Item::Edge(id, version, self.side()?.0))
    }

    /// Whether the edge starts where the way around the face leaves it.
    pub fn is_opposed_to_edge(&self) -> Result<bool> {
        Ok(self.side()?.1)
    }
}
