// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Strips along the strokes of the drawing and round discs at the nodes where they meet, all in one body.
//!
//! It is put together in memory (`TemporaryBRepManager`) and then comes into the component as one step of the history.
//! With a feature for each strip and each disc the original took about 3 s for each, 90 s for the panels base alone.

use crate::artwork::Size;
use crate::plane::{Line, Point, distance};
use crate::trace::Trace;
use cad::python::hypot;
use cad::*;

/// A disc is so much larger than the strips are wide that it covers the corners of strips that go on by this much. If it
/// only touched them, `booleanOperation` could hang.
pub const OVERLAP: f64 = 1.0;

/// How far a strip goes on behind the ends of its line, in millimetres.
#[derive(Clone, Copy, Debug)]
pub struct Beyond {
    /// At a node with other strips.
    pub at_node: f64,
    /// At a free end.
    pub at_free_end: f64,
}

/// The strips and discs of a layer. Lengths in millimetres.
#[derive(Clone, Debug)]
pub struct Lattice {
    /// The middle line of each strip.
    pub lines: Vec<Line>,
    /// The middle of each disc.
    pub nodes: Vec<Point>,
    /// How far each strip goes on behind the start and behind the end of its line.
    beyond: Vec<(f64, f64)>,
    half_width: f64,
}

impl Lattice {
    /// Strips along the pieces of a net, on a sign of this size.
    pub fn of(trace: &Trace, size: Size, half_width: f64, beyond: Beyond) -> Lattice {
        let shared = |end: Point| trace.degree_at(end) >= 2;
        let beyond = |end: Point| if shared(end) { beyond.at_node } else { beyond.at_free_end };
        let edges = &trace.edges;
        let nodes = trace.nodes.iter().filter(|node| node.degree >= 2);
        Lattice {
            lines: edges.iter().map(|edge| (size.place(edge.line.0), size.place(edge.line.1))).collect(),
            nodes: nodes.map(|node| size.place(node.at)).collect(),
            beyond: edges.iter().map(|edge| (beyond(edge.line.0), beyond(edge.line.1))).collect(),
            half_width,
        }
    }

    /// The same net with strips of another width, which go on by half of it behind a node.
    pub fn with_half_width(&self, half_width: f64) -> Lattice {
        let adapt = |beyond: f64| if beyond > 0.0 { half_width } else { 0.0 };
        let beyond = self.beyond.iter().map(|(start, end)| (adapt(*start), adapt(*end))).collect();
        Lattice { beyond, half_width, ..self.clone() }
    }

    /// Puts all together in memory, from the height `back` on. More than one lump means that strips which should meet do
    /// not; `what` begins the message about it, and `details` ends it.
    #[track_caller]
    pub fn in_one_piece(
        &self,
        near: &Component,
        back: f64,
        height: f64,
        what: &str,
        details: &str,
    ) -> Result<BRepBody> {
        let maker = TemporaryBRepManager::get(near)?;
        let mut parts = Vec::new();
        for (line, beyond) in self.lines.iter().zip(&self.beyond) {
            parts.push(maker.create_box(&self.strip(*line, *beyond, back, height)?)?);
        }
        let radius = mm(hypot(self.half_width, OVERLAP));
        for (x, y) in &self.nodes {
            let (bottom, top) = (point(mm(*x), mm(*y), mm(back)), point(mm(*x), mm(*y), mm(back + height)));
            parts.push(maker.create_cylinder_or_cone(&bottom, radius, &top, radius)?);
        }
        let mut parts = parts.into_iter();
        let Some(whole) = parts.next() else {
            return Err(Stop::runtime("a lattice without strips"));
        };
        for part in parts {
            maker.boolean_operation(&whole, &part, BooleanTypes::UnionBooleanType)?;
        }
        // The original takes a body whose lumps cannot be counted for a whole one.
        match attempt(whole.lumps().and_then(|lumps| lumps.count()))?.unwrap_or(1) {
            1 => Ok(whole),
            lumps => Err(Stop::runtime(format!(
                "{what} temp lattice union produced {lumps} disjoint lump(s), expected 1 — a strip/disc join has a real \
                 gap{details}"
            ))),
        }
    }

    /// The box of a strip.
    fn strip(&self, line: Line, beyond: (f64, f64), back: f64, height: f64) -> Result<OrientedBoundingBox3D> {
        let (from, to) = line;
        let length = distance(from, to);
        let (x, y) = ((to.0 - from.0) / length, (to.1 - from.1) / length);
        let start = (from.0 - x * beyond.0, from.1 - y * beyond.0);
        let end = (to.0 + x * beyond.1, to.1 + y * beyond.1);
        let middle = ((start.0 + end.0) / 2.0, (start.1 + end.1) / 2.0);
        Ok(OrientedBoundingBox3D::create(
            &point(mm(middle.0), mm(middle.1), mm(back + height / 2.0)),
            &vector(x, y, 0.0),
            &vector(-y, x, 0.0),
            mm(length + beyond.0 + beyond.1),
            mm(2.0 * self.half_width),
            mm(height),
        )?)
    }
}

/// Puts a body from memory into a component. A document with a history needs a base feature for it.
#[track_caller]
pub fn into_component(component: &Component, temporary: &BRepBody) -> Result<BRepBody> {
    let design = Design::cast(&*Application::get(component)?.active_product()?)?;
    let has_history = match design {
        Some(design) => design.design_type()? == DesignTypes::ParametricDesignType,
        None => false,
    };
    let bodies = component.b_rep_bodies()?;
    if !has_history {
        return bodies.add(temporary, None);
    }
    let feature = component.features()?.base_features()?.add()?;
    feature.start_edit()?;
    bodies.add(temporary, Some(&feature))?;
    feature.finish_edit()?;
    // What `add` gave back is stale once the feature is closed.
    feature.bodies()?.item(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::trace::Joint;

    #[test]
    fn a_corner_has_one_disc_and_two_flush_ends() {
        let size = Size { width: 738.502, height: 945.0 };
        let beyond = Beyond { at_node: 19.05, at_free_end: 0.0 };
        let lattice = Lattice::of(&Trace::of_strokes(&[2, 31]), size, 19.05, beyond);
        assert_eq!((lattice.lines.len(), lattice.nodes.len()), (2, 1));
        let ends = lattice.beyond.iter().map(|(start, end)| start + end).sum::<f64>();
        assert_eq!(ends, 2.0 * 19.05);
        assert_eq!(lattice.with_half_width(5.0).beyond.iter().map(|(a, b)| a + b).sum::<f64>(), 10.0);
    }

    #[test]
    fn an_end_on_another_stroke_always_makes_a_node_of_several_pieces() {
        // The original asks for both; one is enough.
        let trace = Trace::whole();
        assert!(trace.nodes.iter().filter(|node| node.joint == Joint::Tee).all(|node| node.degree >= 2));
        assert!(trace.edges.iter().all(|edge| distance(edge.line.0, edge.line.1) > 1e-9));
    }
}
