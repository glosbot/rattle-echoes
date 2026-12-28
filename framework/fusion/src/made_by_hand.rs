// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A body that a model puts together from corners, edges and faces.

use crate::body_definition::{
    BRepBodyDefinition, BRepCoEdgeDefinition, BRepEdgeDefinition, BRepFaceDefinition, BRepLoopDefinition,
    BRepLumpDefinition, BRepShellDefinition, BRepVertexDefinition,
};
use crate::curve::is_whole;
use crate::{Base, Curve3D, Error, Object, Result, Surface, Take};
use ::body::exact::{self, Edge, Face, Loop, Shell, Side};
use ::body::{Body, Mesh, Shapes, faces};
use geom::DISTANCE;
use num::Vec3;

/// Parts that meet may be this far apart, in millimetres: what the kernel promises for every triangle. A wider gap is
/// refused, never closed.
const APART: f64 = DISTANCE;

/// The body in the coordinates of the model, on the very curves and surfaces that the model gave. It is a solid when its
/// faces close it, and then they look outwards, however the model has turned them.
///
/// Refused, with the place and the size: an edge that ends more than `APART` from its corner or runs farther than that
/// from a face beside it.
pub(crate) fn body(shapes: &mut Shapes, definition: &BRepBodyDefinition) -> Result<Body> {
    let mut parts = Parts::default();
    parts.read(definition)?;
    parts.touch()?;
    let closed = parts.turn(definition)?;
    let mut body = faces::body(shapes, &parts.whole)?;
    if closed {
        let gap = |text| Error::refused(format!("the faces do not close the body: {text}"));
        body.mesh.check().map_err(gap)?;
        if is_inside_out(&body.mesh) {
            body.mesh.triangles.iter_mut().for_each(|corners| corners.swap(1, 2));
        }
        body.solid = true;
    }
    Ok(body)
}

#[derive(Default)]
struct Parts {
    whole: exact::Body,
    /// The definitions behind the corners and the edges of the body.
    corners: Vec<Base>,
    edges: Vec<Base>,
}

/// What a list of definitions holds.
fn all<T: Object>(list: &impl Object) -> Result<Vec<T>> {
    list.base().list()?.borrow().iter().map(T::take).collect()
}

fn single<T: Object>(list: &impl Object, what: &str) -> Result<T> {
    let mut all = all::<T>(list)?;
    match (all.pop(), all.is_empty()) {
        (Some(one), true) => Ok(one),
        (None, _) => Err(Error::refused(format!("the definition of the body has no {what}"))),
        _ => Err(Error::missing(&format!("a body of several {what}s made by hand"), "body")),
    }
}

impl Parts {
    fn read(&mut self, definition: &BRepBodyDefinition) -> Result<()> {
        let lump: BRepLumpDefinition = single(&definition.lump_definitions()?, "lump")?;
        let shell: BRepShellDefinition = single(&lump.shell_definitions()?, "shell")?;
        all(&shell.face_definitions()?)?.iter().try_for_each(|face| self.face(face))
    }

    fn face(&mut self, face: &BRepFaceDefinition) -> Result<()> {
        let mut loops = Vec::new();
        for border in all::<BRepLoopDefinition>(&face.loop_definitions()?)? {
            let sides = all(&border.b_rep_co_edge_definitions()?)?;
            let sides = sides.iter().map(|side| self.side(side)).collect::<Result<Vec<_>>>()?;
            self.is_closed(&sides)?;
            loops.push(Loop::Edges(sides));
        }
        let surface = face.field::<Surface>("_surfaceGeometry")?.exact()?.clone();
        let flipped = face.field("_isParamReversed")?;
        self.whole.faces.push(Face { name: String::new(), color: None, surface, flipped, loops });
        Ok(())
    }

    fn side(&mut self, side: &BRepCoEdgeDefinition) -> Result<Side> {
        let edge = self.edge(&side.field("_edgeDefinition")?)?;
        Ok(Side { edge, forward: !side.field::<bool>("_isOpposedToEdge")? })
    }

    fn edge(&mut self, edge: &BRepEdgeDefinition) -> Result<u32> {
        // An edge is mostly used again soon after it was made.
        if let Some(place) = self.edges.iter().rposition(|known| known == edge.base()) {
            return Ok(place as u32);
        }
        let start = self.corner(&edge.field("_startVertex")?)?;
        let end = self.corner(&edge.field("_endVertex")?)?;
        let mut curve = edge.field::<Curve3D>("_modelSpaceCurve")?.segment()?.clone();
        if curve.curve.period().is_some() && is_whole(&curve) {
            // A circle of Fusion has no beginning
            let turn = curve.end - curve.start;
            curve.start = curve.curve.nearest(self.whole.corners[start as usize]);
            curve.end = curve.start + turn;
        }
        for (corner, t) in [(start, curve.start), (end, curve.end)] {
            let place = self.whole.corners[corner as usize];
            let gap = (place - curve.curve.point(t)).length();
            if gap > APART {
                return Err(apart("an edge ends", gap, "its vertex", place));
            }
            self.whole.gap = self.whole.gap.max(gap);
        }
        self.whole.edges.push(Edge { curve, start, end });
        self.edges.push(edge.base().clone());
        Ok(self.edges.len() as u32 - 1)
    }

    fn corner(&mut self, corner: &BRepVertexDefinition) -> Result<u32> {
        if let Some(place) = self.corners.iter().rposition(|known| known == corner.base()) {
            return Ok(place as u32);
        }
        self.whole.corners.push(corner.position()?.mm()?);
        self.corners.push(corner.base().clone());
        Ok(self.corners.len() as u32 - 1)
    }

    /// Every edge lies on the faces that it borders.
    fn touch(&self) -> Result<()> {
        for (number, face) in self.whole.faces.iter().enumerate() {
            let finder = match &face.surface {
                geom::Surface::Spline(spline) => Some(spline.finder()),
                _ => None,
            };
            for side in sides(face) {
                let edge = &self.whole.edges[side.edge as usize].curve;
                let stops = edge.facets(DISTANCE, &[])?;
                let between = stops.windows(2).map(|t| (t[0] + t[1]) / 2.0);
                for p in stops.iter().copied().chain(between).map(|t| edge.curve.point(t)) {
                    let foot = finder.as_ref().map_or_else(|| face.surface.nearest(p), |finder| finder.nearest(p));
                    let gap = (face.surface.point(foot.u, foot.v) - p).length();
                    if gap.is_nan() || gap > APART {
                        return Err(apart("an edge runs", gap, &format!("face {number}"), p));
                    }
                }
            }
        }
        Ok(())
    }

    /// The corners from which and to which a side goes.
    fn ends(&self, side: &Side) -> [u32; 2] {
        let edge = &self.whole.edges[side.edge as usize];
        if side.forward { [edge.start, edge.end] } else { [edge.end, edge.start] }
    }

    fn is_closed(&self, sides: &[Side]) -> Result<()> {
        let next = sides.iter().cycle().skip(1);
        if sides.is_empty() || sides.iter().zip(next).any(|(a, b)| self.ends(a)[1] != self.ends(b)[0]) {
            return Err(Error::refused("the edges of a loop do not follow each other"));
        }
        Ok(())
    }

    /// Turns the faces until neighbours look to the same side. True when no edge is left open.
    ///
    /// A plane face looks to the side from which its border runs counterclockwise. What a model says about the normal is
    /// not needed for that, and designs give a border that goes with the normal of the plane to a face against it.
    fn turn(&mut self, definition: &BRepBodyDefinition) -> Result<bool> {
        for number in 0..self.whole.faces.len() {
            if let geom::Surface::Plane { frame } = &self.whole.faces[number].surface {
                let flipped = self.area(number)?.dot(frame.z) < 0.0;
                self.whole.faces[number].flipped = flipped;
            }
        }
        let mut beside: Vec<Vec<(usize, bool)>> = vec![Vec::new(); self.whole.edges.len()];
        for (number, face) in self.whole.faces.iter().enumerate() {
            for side in sides(face) {
                beside[side.edge as usize].push((number, side.forward));
            }
        }
        if beside.iter().any(|faces| faces.len() > 2) {
            return Err(Error::refused("more than two faces meet at an edge"));
        }
        let turned = self.turned(&beside)?;
        if turned.contains(&true) && !definition.do_full_healing()? {
            return Err(Error::refused("two faces beside each other look to different sides"));
        }
        for (face, _) in self.whole.faces.iter_mut().zip(turned).filter(|(_, turned)| *turned) {
            face.flipped = !face.flipped;
            for border in &mut face.loops {
                if let Loop::Edges(sides) = border {
                    sides.reverse();
                    sides.iter_mut().for_each(|side| side.forward = !side.forward);
                }
            }
        }
        let closed = beside.iter().all(|faces| faces.len() == 2);
        self.whole.shells = vec![Shell { closed, faces: (0..self.whole.faces.len() as u32).collect() }];
        Ok(closed)
    }

    /// Which faces have to be turned over so that all look to the side of the first one: then the two faces beside an
    /// edge run along it in opposite directions. `beside` has the faces of every edge, and whether they go forward.
    fn turned(&self, beside: &[Vec<(usize, bool)>]) -> Result<Vec<bool>> {
        let mut turned: Vec<Option<bool>> = vec![None; self.whole.faces.len()];
        for first in 0..turned.len() {
            if turned[first].is_some() {
                continue;
            }
            turned[first] = Some(false);
            let mut waiting = vec![(first, false)];
            while let Some((number, own)) = waiting.pop() {
                for side in sides(&self.whole.faces[number]) {
                    let [a, b] = beside[side.edge as usize][..] else { continue };
                    let (other, forward) = if a == (number, side.forward) { b } else { a };
                    let turn = own ^ (forward == side.forward);
                    match turned[other] {
                        None => {
                            turned[other] = Some(turn);
                            waiting.push((other, turn));
                        }
                        Some(before) if before != turn => {
                            return Err(Error::refused("the faces of the body have no common outside"));
                        }
                        Some(_) => {}
                    }
                }
            }
        }
        Ok(turned.into_iter().map(|turned| turned == Some(true)).collect())
    }

    /// Twice the area of a plane face, along the axis around which its border runs counterclockwise.
    fn area(&self, number: usize) -> Result<Vec3> {
        let mut area = Vec3::ZERO;
        for side in sides(&self.whole.faces[number]) {
            let curve = &self.whole.edges[side.edge as usize].curve;
            let origin = self.whole.corners[0];
            let stops = curve.facets(DISTANCE, &[])?;
            let points: Vec<Vec3> = stops.iter().map(|t| curve.curve.point(*t) - origin).collect();
            let along = points.windows(2).fold(Vec3::ZERO, |sum, step| sum + step[0].cross(step[1]));
            area = if side.forward { area + along } else { area - along };
        }
        Ok(area)
    }
}

fn apart(what: &str, gap: f64, from: &str, place: Vec3) -> Error {
    let Vec3 { x, y, z } = place;
    Error::refused(format!("{what} {gap:.6} mm away from {from}, at {x:.4}, {y:.4}, {z:.4} mm"))
}

/// All edges that a face runs along.
fn sides(face: &Face) -> impl Iterator<Item = &Side> {
    face.loops.iter().filter_map(|border| if let Loop::Edges(sides) = border { Some(sides) } else { None }).flatten()
}

fn is_inside_out(mesh: &Mesh) -> bool {
    let origin = mesh.points.first().copied().unwrap_or(Vec3::ZERO);
    let part = |t: &[u32; 3]| -> f64 {
        let [a, b, c] = t.map(|i| mesh.points[i as usize] - origin);
        a.dot(b.cross(c))
    };
    mesh.triangles.iter().map(part).sum::<f64>() < 0.0
}
