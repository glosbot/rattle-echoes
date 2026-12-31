// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! GLB.

mod back;
mod chess;
mod dining_set;
mod robot_arm;
mod robot_file;
mod table_lamp;

use crate::draw::{at, polygon};
use crate::{Example, Look};

use echoes_kernel::{
    Axis, Body, Frame, Matrix, Result, Shapes, Vec3,
    file::{self, exact::Color},
    solid::{Revolve, revolve},
};
use std::f64::consts::TAU;

pub(super) const ABOUT: &str = "Writes the bodies of a design with their names, colours and places into one GLB file \
                                for a 3D viewer. A body that stands at many places is stored once. The numbers in it \
                                stay in millimetres with z up, and the file says so. Reads GLB and glTF files of \
                                other programs too.";

pub(super) const EXAMPLES: &[Example] = &[chess::EXAMPLE, dining_set::EXAMPLE, table_lamp::EXAMPLE, robot_arm::EXAMPLE];

/// A body turned around the z axis from half of its outline, given as radius and height.
fn turned(shapes: &mut Shapes, outline: &[(f64, f64)]) -> Result<Body> {
    let corners: Vec<Vec3> = outline.iter().map(|(r, z)| at(*r, *z)).collect();
    let place = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    let borders = [polygon(&corners)?];
    revolve(shapes, &Revolve { place, borders: &borders, axis, start: 0.0, end: TAU, solid: true })
}

/// A look of the file, and how the part is drawn here.
#[derive(Clone, Copy, Debug)]
struct Material {
    name: &'static str,
    drawn: Look,
    rgb: [f64; 3],
    opacity: f64,
    metalness: f64,
    roughness: f64,
}

/// What goes into a file: each body once, and each place where one of them stands.
#[derive(Default)]
struct Model {
    materials: Vec<Material>,
    /// Name, body and number of the material.
    parts: Vec<(&'static str, Body, usize)>,
    /// Name, number of the part and place.
    items: Vec<(String, usize, Matrix)>,
}

impl Model {
    fn material(&mut self, material: Material) -> usize {
        self.materials.push(material);
        self.materials.len() - 1
    }

    fn part(&mut self, name: &'static str, body: Body, material: usize) -> usize {
        self.parts.push((name, body, material));
        self.parts.len() - 1
    }

    fn place(&mut self, part: usize, at: Matrix) {
        let number = self.items.iter().filter(|item| item.1 == part).count() + 1;
        self.items.push((format!("{} {number}", self.parts[part].0), part, at));
    }

    fn write(&self, title: &str, shapes: &Shapes) -> Result<Vec<u8>> {
        let look = |m: &Material| file::Look {
            color: Color { name: m.name.into(), rgb: m.rgb, opacity: m.opacity },
            metalness: m.metalness,
            roughness: m.roughness,
        };
        let scene = file::Scene {
            name: title,
            program: "rattle",
            shapes,
            looks: self.materials.iter().map(look).collect(),
            parts: self
                .parts
                .iter()
                .map(|(name, body, material)| file::Part { name, body, look: Some(*material), faces: Vec::new() })
                .collect(),
            items: self
                .items
                .iter()
                .map(|(name, part, place)| file::Item { name, part: *part, place: Some(*place) })
                .collect(),
        };
        Ok(file::glb::write(&scene)?)
    }
}
