// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What the writers take.

use crate::Error;
use crate::exact::Color;
use body::{Body, Shapes};
use num::{Matrix, Vec3};

/// What the writers of STL, 3MF, GLB and STEP take: bodies with their names and looks, and the places where they stand.
#[derive(Clone, Debug)]
pub struct Scene<'a> {
    /// The title of the file.
    pub name: &'a str,
    /// The program that writes the file, with its version. The formats have a line for it.
    pub program: &'a str,
    /// The surfaces that the triangles of the bodies name.
    pub shapes: &'a Shapes,
    /// The looks that parts and faces name by their number.
    pub looks: Vec<Look>,
    /// Each body once, also when it stands in many places.
    pub parts: Vec<Part<'a>>,
    /// What stands in the scene; a part that no item names is not there.
    pub items: Vec<Item<'a>>,
}

/// A body with its name and look.
#[derive(Clone, Debug)]
pub struct Part<'a> {
    /// The name of the body in the file.
    pub name: &'a str,
    /// In its own coordinates, in millimetres.
    pub body: &'a Body,
    /// Its number in `looks`.
    pub look: Option<usize>,
    /// Faces with a look of their own: the number of the face in `body::Topology`, and that of the look.
    pub faces: Vec<(u32, usize)>,
}

/// A body at its place.
#[derive(Clone, Debug)]
pub struct Item<'a> {
    /// The name of the body at this place.
    pub name: &'a str,
    /// Its number in `parts`.
    pub part: usize,
    /// Where the body goes; `None` where it stays.
    pub place: Option<Matrix>,
}

/// How a surface looks, in the terms of glTF.
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    /// Its name is the name of the look.
    pub color: Color,
    /// From 0, a plastic, to 1, a metal.
    pub metalness: f64,
    /// From 0, a mirror, to 1.
    pub roughness: f64,
}

impl Part<'_> {
    /// Its triangles hold together, and `looks` is the number of looks there are.
    pub(crate) fn check(&self, looks: usize) -> Result<(), Error> {
        let wrong = |what: &str| Err(Error::new(self.name, what));
        let mesh = &self.body.mesh;
        let count = mesh.points.len();
        if mesh.triangles.is_empty() {
            return wrong("the body has no triangles");
        }
        if mesh.triangles.iter().flatten().any(|&corner| corner as usize >= count) {
            return wrong("a triangle names a point that the body does not have");
        }
        if !mesh.points.iter().all(is_finite) {
            return wrong("a point is not a number");
        }
        let faces = self.faces.iter().map(|(_, look)| look);
        if self.look.iter().chain(faces).any(|&look| look >= looks) {
            return wrong("the body names a look that is not in the list");
        }
        Ok(())
    }
}

impl Scene<'_> {
    /// Everything that all writers rely on.
    pub(crate) fn check(&self) -> Result<(), Error> {
        let wrong = |place: &str, what: &str| Err(Error::new(place, what));
        if self.items.is_empty() {
            return wrong(self.name, "there is nothing to write");
        }
        for look in &self.looks {
            let [r, g, b] = look.color.rgb;
            if ![r, g, b, look.color.opacity, look.metalness, look.roughness].iter().all(|x| x.is_finite()) {
                return wrong(&look.color.name, "a number of this look is not a number");
            }
        }
        for part in &self.parts {
            part.check(self.looks.len())?;
        }
        for item in &self.items {
            if item.part >= self.parts.len() {
                return wrong(item.name, "this body is not in the list of parts");
            }
            let place = item.place.unwrap_or(Matrix::IDENTITY);
            if ![place.x, place.y, place.z, place.origin].iter().all(is_finite) || place.determinant() == 0.0 {
                return wrong(item.name, "the place of the body is not a place");
            }
        }
        Ok(())
    }
}

fn is_finite(p: &Vec3) -> bool {
    p.x.is_finite() && p.y.is_finite() && p.z.is_finite()
}
