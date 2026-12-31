// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Solids and surface bodies as exact faces, the way a STEP file holds them, and the tree of parts around them.
//!
//! Lengths are in millimetres, angles in radians.
//!
//! How the pieces of a `Body` hang together:
//! - `corners`, `edges` and `faces` are tables, and the numbers in loops and shells point into them. What two faces share
//!   is there once, so neighbours meet in the same `Edge`, and edges meet in the same corner.
//! - A face is a piece of a `Surface`, cut out by its loops. A loop is walked so that the face lies on its left when one
//!   looks at the face from outside. So in a closed shell every edge is walked twice, once in each direction. Only where
//!   a solid touches itself along an edge is it walked four times or more, as often forwards as back.
//! - An edge can be walked twice by one face: the seam of a cylinder, where the surface meets itself.

use geom::{Segment, Surface};
use num::{Matrix, Vec3};

/// The parts of a file and where they are. The same product can be there many times.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Model {
    /// Each product once; `Instance::product` and `roots` are numbers in this list.
    pub products: Vec<Product>,
    /// The products that are in no other one.
    pub roots: Vec<usize>,
}

/// A part, an assembly, or both.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Product {
    /// Free text; several products can have the same name.
    pub name: String,
    /// In the coordinates of the product.
    pub bodies: Vec<Body>,
    /// Products inside this one. No product is inside itself, also not through others.
    pub parts: Vec<Instance>,
}

/// One product at its place in another one.
#[derive(Clone, Debug, PartialEq)]
pub struct Instance {
    /// The name of this use, such as "left foot"; empty where the file has none.
    pub name: String,
    /// Its number in `Model::products`.
    pub product: usize,
    /// From the coordinates of the product to those of the product around it.
    pub place: Matrix,
}

/// A color with its name.
#[derive(Clone, Debug, PartialEq)]
pub struct Color {
    /// What the program calls it, such as "Steel - Satin". Empty where the file has none.
    pub name: String,
    /// Red, green and blue from 0 to 1, as on a screen (sRGB).
    pub rgb: [f64; 3],
    /// 1 is solid, 0 is invisible.
    pub opacity: f64,
}

/// A solid or a surface body, as tables of faces, edges and corners.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Body {
    /// Free text.
    pub name: String,
    /// For all faces that have none of their own.
    pub color: Option<Color>,
    /// A solid has an outer shell, then one shell for each hollow inside. Without this the body is a surface body with
    /// one shell, open or closed.
    pub solid: bool,
    /// Every face is in one shell.
    pub shells: Vec<Shell>,
    /// `Shell::faces` names them by number.
    pub faces: Vec<Face>,
    /// `Side::edge` names them by number.
    pub edges: Vec<Edge>,
    /// In millimetres, in the coordinates of the product.
    pub corners: Vec<Vec3>,
    /// The largest distance, in millimetres, between a corner and the end of an edge there. Programs write files whose
    /// curves do not end exactly in the corner; the corner is what the edges share.
    pub gap: f64,
}

/// Faces that hang together.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shell {
    /// Every edge of its faces is walked as often forwards as back.
    pub closed: bool,
    /// Their numbers in `Body::faces`.
    pub faces: Vec<u32>,
}

/// A piece of a surface.
#[derive(Clone, Debug, PartialEq)]
pub struct Face {
    /// Free text, mostly empty.
    pub name: String,
    /// Where it differs from the body's.
    pub color: Option<Color>,
    /// The surface may reach further than the face; the loops say where the face ends.
    pub surface: Surface,
    /// Outside is where the normal of the surface points; when flipped, the other side. For a hollow, outside is the
    /// hollow itself.
    pub flipped: bool,
    /// Holes and outline in any order: on a cylinder no loop is the outer one. Without a loop it is the whole surface.
    pub loops: Vec<Loop>,
}

/// A closed border of a face.
#[derive(Clone, Debug, PartialEq)]
pub enum Loop {
    /// Each begins where the one before ends, and the first where the last ends.
    Edges(Vec<Side>),
    /// Only a point, such as the tip of a cone or the pole of a whole sphere.
    Corner(u32),
}

/// An edge as a loop walks it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Side {
    /// Its number in `Body::edges`.
    pub edge: u32,
    /// From the start of the edge to its end.
    pub forward: bool,
}

/// A piece of a curve between two corners.
#[derive(Clone, Debug, PartialEq)]
pub struct Edge {
    /// Runs from the corner `start` to the corner `end`. Angles are no more than one turn apart.
    pub curve: Segment,
    /// Its number in `Body::corners`.
    pub start: u32,
    /// The same corner as `start` when the edge is a closed curve.
    pub end: u32,
}

/// A body as it lies in the whole model.
#[derive(Clone, Debug)]
pub struct Placed<'a> {
    /// In the coordinates of its product.
    pub body: &'a Body,
    /// From there to the coordinates of the model.
    pub place: Matrix,
    /// The names of the products and instances from the root to the body.
    pub path: Vec<&'a str>,
}

impl Model {
    /// All bodies in place, root by root. `None` when there would be more than `limit`: a small file can describe a
    /// product with a thousand parts of a thousand parts each. `None` also for a number of a product that does not exist,
    /// and for a product inside itself.
    pub fn placed(&self, limit: usize) -> Option<Vec<Placed<'_>>> {
        let mut result = Vec::new();
        let mut steps = 0;
        let mut waiting: Vec<(usize, Matrix, Vec<&str>)> = Vec::new();
        for &root in self.roots.iter().rev() {
            waiting.push((root, Matrix::IDENTITY, Vec::new()));
        }
        while let Some((index, place, mut path)) = waiting.pop() {
            let product = self.products.get(index)?;
            path.push(&product.name);
            // Names of products and of their uses take turns, so a longer way has a product twice.
            if path.len() > 2 * self.products.len() {
                return None;
            }
            steps += 1 + product.bodies.len() + product.parts.len();
            if steps > limit {
                return None;
            }
            for body in &product.bodies {
                result.push(Placed { body, place, path: path.clone() });
            }
            for part in product.parts.iter().rev() {
                let mut path = path.clone();
                path.push(&part.name);
                waiting.push((part.product, part.place.then(&place), path));
            }
        }
        Some(result)
    }
}
