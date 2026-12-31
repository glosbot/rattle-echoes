// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What the designs put into a USD file, and how they show and prove what came back out of it.

use super::usd_text::{Found, Prim};
use crate::draw::{at, polygon, together};
use crate::{Look, Stage};
use echoes_kernel::file::{self, exact::Color};
use echoes_kernel::solid::{Revolve, revolve};
use echoes_kernel::{Axis, Body, Error, Frame, Matrix, Mesh, Result, Shapes, Vec3, moved};
use std::f64::consts::TAU;

/// A look of the file, and how it is drawn here.
#[derive(Clone, Copy, Debug)]
pub(super) struct Material {
    pub name: &'static str,
    pub drawn: Look,
    pub rgb: [f64; 3],
    pub opacity: f64,
    pub metalness: f64,
    pub roughness: f64,
}

/// A body that the file has once.
pub(super) struct Stored {
    pub name: &'static str,
    pub body: Body,
    /// The number of its material, and single faces with another one.
    pub look: usize,
    pub faces: Vec<(u32, usize)>,
}

/// Each body once, and the places where it stands.
#[derive(Default)]
pub(super) struct Model {
    pub materials: Vec<Material>,
    pub parts: Vec<Stored>,
    /// Name, number of the part and place.
    pub items: Vec<(String, usize, Matrix)>,
}

/// A body turned around the z axis from half of its outline, given as radius and height, counter-clockwise.
pub(super) fn turned(shapes: &mut Shapes, outline: &[(f64, f64)]) -> Result<Body> {
    let corners: Vec<Vec3> = outline.iter().map(|(r, z)| at(*r, *z)).collect();
    let place = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    revolve(shapes, &Revolve { place, borders: &[polygon(&corners)?], axis, start: 0.0, end: TAU, solid: true })
}

/// A move without a turn.
pub(super) fn shift(x: f64, y: f64, z: f64) -> Matrix {
    Matrix { origin: Vec3::new(x, y, z), ..Matrix::IDENTITY }
}

impl Material {
    /// Something dull that light does not go through.
    pub fn plain(name: &'static str, drawn: Look, rgb: [f64; 3]) -> Material {
        Material { name, drawn, rgb, opacity: 1.0, metalness: 0.0, roughness: 0.6 }
    }

    pub fn metal(name: &'static str, drawn: Look, rgb: [f64; 3]) -> Material {
        Material { metalness: 1.0, roughness: 0.3, ..Material::plain(name, drawn, rgb) }
    }
}

impl Model {
    pub fn material(&mut self, material: Material) -> usize {
        self.materials.push(material);
        self.materials.len() - 1
    }

    pub fn part(&mut self, name: &'static str, body: Body, material: usize) -> usize {
        self.parts.push(Stored { name, body, look: material, faces: Vec::new() });
        self.parts.len() - 1
    }

    /// Puts a part at a place, under its name and a number.
    pub fn place(&mut self, part: usize, place: Matrix) {
        let number = self.items.iter().filter(|item| item.1 == part).count() + 1;
        self.items.push((format!("{} {number}", self.parts[part].name), part, place));
    }

    /// What the writers of files take.
    pub fn scene<'a>(&'a self, title: &'a str, shapes: &'a Shapes) -> file::Scene<'a> {
        let look = |m: &Material| file::Look {
            color: Color { name: m.name.into(), rgb: m.rgb, opacity: m.opacity },
            metalness: m.metalness,
            roughness: m.roughness,
        };
        let part = |one: &'a Stored| file::Part {
            name: one.name,
            body: &one.body,
            look: Some(one.look),
            faces: one.faces.clone(),
        };
        let item =
            |(name, part, place): &'a (String, usize, Matrix)| file::Item { name, part: *part, place: Some(*place) };
        file::Scene {
            name: title,
            program: "rattle",
            shapes,
            looks: self.materials.iter().map(look).collect(),
            parts: self.parts.iter().map(part).collect(),
            items: self.items.iter().map(item).collect(),
        }
    }
}

/// Writes down what the file holds, beside what was put into it.
pub(super) fn proofs(stage: &mut Stage, model: &Model, size: usize, file: &Prim, found: &[Found]) {
    stage.note("Size of the file", size as f64, "bytes");
    stage.proof("Bodies that stand in the file", found.len() as f64, "", model.items.len() as f64);
    stage.proof("Meshes stored for them", file.count("Mesh") as f64, "", model.parts.len() as f64);
    let six = |mesh: &Mesh| {
        let corner = |t: &[u32; 3], k: usize| mesh.points[t[k] as usize];
        mesh.triangles.iter().map(|t| corner(t, 0).dot(corner(t, 1).cross(corner(t, 2)))).sum::<f64>()
    };
    let put: f64 = model.items.iter().map(|item| six(&model.parts[item.1].body.mesh) / 6.0).sum();
    stage.proof("Volume in the triangles of the file", found.iter().map(|one| one.volume).sum(), "mm³", put);
}

/// Shows every body where the file says, one part for each mesh, with the look that the file names.
pub(super) fn show(stage: &mut Stage, model: &Model, found: &[Found], names: &[&str]) -> Result<()> {
    for Stored { name, body, .. } in model.parts.iter().filter(|part| names.contains(&part.name)) {
        let mut all = Vec::new();
        let mut drawn = None;
        for one in found.iter().filter(|one| one.names.last().is_some_and(|last| last == name)) {
            all.push(moved(&mut stage.shapes, body, &one.place)?);
            drawn = one.looks.last().and_then(|look| model.materials.iter().find(|m| valid(m.name) == look.0));
        }
        let drawn = drawn.ok_or_else(|| Error::argument(format!("the file does not have {name}")))?;
        stage.show(*name, drawn.drawn, together(&all)?)?;
    }
    Ok(())
}

/// A name as USD has it.
pub(super) fn valid(name: &str) -> String {
    name.replace(' ', "_")
}
