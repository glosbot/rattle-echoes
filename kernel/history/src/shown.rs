// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Bodies and sketches as steps hand them on: each with its own surfaces and with the names of its faces.

use body::{Body, Mesh, Shapes, Topology, topology};
use geom::{Frame, Segment};
use io::store;
use num::{Matrix, Result};
use std::collections::BTreeMap;

/// The names of a face: what it was made as. Several, when several faces became one.
pub type Origins = Vec<String>;

/// A body with its faces and their names, on the shapes of a [`Work`](crate::Work).
#[derive(Clone, Debug, PartialEq)]
pub struct Named {
    /// The body.
    pub body: Body,
    /// Its faces and edges.
    pub topology: Topology,
    /// For each face what it was made as, in rising order.
    pub names: Vec<Origins>,
    /// Faces that this step put in the place of an edge: the face, the name of the body, the number of the edge in it.
    pub grown: Vec<(u32, String, u32)>,
}

/// A body as it is after a step. It belongs to nobody else: its surfaces are only its own.
#[derive(Clone, Debug)]
pub struct Shown {
    /// Its surfaces and borders, and no others.
    pub shapes: Shapes,
    /// The body.
    pub body: Body,
    /// Its faces and edges.
    pub topology: Topology,
    /// For each face what it was made as, in rising order.
    pub names: Vec<Origins>,
    /// The SHA-256 of all this. Two bodies with the same one are the same, bit for bit.
    pub hash: String,
}

/// An area between lines and arcs in a plane, whose sides have names.
#[derive(Clone, Debug, PartialEq)]
pub struct Drawn {
    /// The plane.
    pub place: Frame,
    /// The outer border counter-clockwise, then the holes clockwise: each side with its name, unlike all others.
    pub borders: Vec<Vec<(String, Segment)>>,
}

impl Named {
    /// The same body with surfaces of its own.
    pub(crate) fn shown(self, shapes: &Shapes) -> Result<Shown> {
        let mut places = BTreeMap::new();
        let mut own = Shapes::default();
        let Mesh { points, triangles, surfaces } = self.body.mesh;
        let mut number = |old: u32| {
            *places.entry(old).or_insert_with(|| {
                own.surfaces.push(shapes.surfaces[old as usize].clone());
                own.surfaces.len() as u32 - 1
            })
        };
        let surfaces = surfaces.into_iter().map(&mut number).collect();
        let mut topology = self.topology;
        topology.faces.iter_mut().for_each(|face| face.surface = number(face.surface));
        for border in &shapes.borders {
            if let [Some(&a), Some(&b)] = border.surfaces.map(|old| places.get(&old)) {
                let surfaces = [a.min(b), a.max(b)];
                own.borders.push(body::Border { surfaces, curve: border.curve.clone() });
            }
        }
        let body = Body { mesh: Mesh { points, triangles, surfaces }, solid: self.body.solid };
        Shown::new(own, body, topology, self.names)
    }
}

impl Shown {
    pub(crate) fn new(shapes: Shapes, body: Body, topology: Topology, names: Vec<Origins>) -> Result<Shown> {
        let mut shown = Shown { shapes, body, topology, names, hash: String::new() };
        let mut hash = io::Sha256::new();
        hash.update(&shown.file("")?);
        for name in shown.names.iter().flat_map(|origins| origins.iter().map(String::as_str).chain([""])) {
            hash.update(&(name.len() as u32).to_le_bytes());
            hash.update(name.as_bytes());
        }
        shown.hash = hash.hex();
        Ok(shown)
    }

    /// The body as a file of `io::store`, every number with all its bits.
    pub fn file(&self, name: &str) -> Result<Vec<u8>> {
        let part = io::Part { name, body: &self.body, look: None, faces: Vec::new() };
        let item = io::Item { name, part: 0, place: None };
        let scene = io::Scene {
            name: "",
            program: "",
            shapes: &self.shapes,
            looks: Vec::new(),
            parts: vec![part],
            items: vec![item],
        };
        Ok(store::write(&scene, &[Some(&self.topology)], None)?)
    }

    /// Puts the body on other shapes, beside what is there. Surfaces that are there already are used again.
    pub fn put_on(&self, shapes: &mut Shapes) -> Result<Named> {
        let first = shapes.surfaces.is_empty();
        let mut shared = false;
        let numbers: Vec<u32> = (0..)
            .zip(&self.shapes.surfaces)
            .map(|(old, surface)| {
                if first {
                    shapes.surfaces.push(surface.clone());
                    return old;
                }
                let before = shapes.surfaces.len();
                let number = shapes.number(surface.clone());
                shared |= shapes.surfaces.len() == before;
                number
            })
            .collect();
        for border in &self.shapes.borders {
            let [a, b] = border.surfaces.map(|old| numbers[old as usize]);
            let border = body::Border { surfaces: [a.min(b), a.max(b)], curve: border.curve.clone() };
            if !shapes.borders.contains(&border) {
                shapes.borders.push(border);
            }
        }
        let mut body = self.body.clone();
        body.mesh.surfaces.iter_mut().for_each(|surface| *surface = numbers[*surface as usize]);
        // A surface that was there can have its normal on the other side
        let topology = if shared {
            topology(shapes, &body)?
        } else {
            let mut own = self.topology.clone();
            own.faces.iter_mut().for_each(|face| face.surface = numbers[face.surface as usize]);
            own
        };
        Ok(Named { body, topology, names: self.names.clone(), grown: Vec::new() })
    }
}

impl Drawn {
    /// The borders as the steps of `feature` take them.
    pub fn outlines(&self) -> Vec<sketch::Border> {
        let mut number = 0;
        let mut one = |(_, segment): &(String, Segment)| {
            number += 1;
            (number - 1, segment.clone())
        };
        self.borders.iter().map(|border| border.iter().map(&mut one).collect()).collect()
    }

    /// The sides in the order of [`outlines`](Drawn::outlines), in the coordinates of the design.
    pub fn sides(&self) -> impl Iterator<Item = (&str, &Segment)> {
        self.borders.iter().flatten().map(|(name, segment)| (name.as_str(), segment))
    }

    /// The same sketch somewhere else. The matrix only moves and turns.
    pub fn moved(&self, matrix: &Matrix) -> Drawn {
        let Frame { origin, x, y, z } = self.place;
        let place =
            Frame { origin: matrix.point(origin), x: matrix.vector(x), y: matrix.vector(y), z: matrix.vector(z) };
        Drawn { place, borders: self.borders.clone() }
    }
}
