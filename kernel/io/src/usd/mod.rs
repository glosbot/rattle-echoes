// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! USD files, for programs that show and light scenes: as text (`.usda`) and packed (`.usdz`).
//!
//! Written after the published documentation of OpenUSD: its pages on the text form, on `UsdGeomMesh`, `UsdGeomSubset`
//! and `UsdPreviewSurface`, and the specification of `.usdz`.
//!
//! - Lengths are in millimetres (`metersPerUnit = 0.001`), z is up.
//! - A body is one mesh of triangles, whose neighbours share their points. Every corner of a triangle has the normal of
//!   the exact surface there. Subdivision is off; without that word a viewer would round the body.
//! - A body that stands in one place is written there. One that stands in several is written once, under `Parts`, and
//!   each place is an instance of it with a matrix. A place may mirror and enlarge.
//! - Looks are materials of the kind `UsdPreviewSurface`, beside the mesh that uses them, so that a body can be taken
//!   out of the file with its looks. Faces with a look of their own are a `GeomSubset`.
//! - Names in USD are made of a few letters only and differ among neighbours. The real name stands beside such a name as
//!   `displayName` wherever the two are not the same.
//!
//! Points have 32 bits for each number there. A body far from the origin therefore gets its points around its own middle,
//! and a move in 64 bits: up to a size of 16 m the points stay within 0.0005 mm.

mod mesh;
mod pack;
mod text;

use crate::{Assembly, Error, Item, Scene};
use num::Matrix;
use text::{Names, Text, quoted, real};

pub use pack::{File, pack};

/// Components inside each other: more than this is no design but a damaged file.
const DEEPEST: usize = 256;
/// Where the bodies are that stand in several places.
const PARTS: &str = "Parts";

/// The scene as text, the content of a `.usda` file. The same scene gives the same bytes. A part that no item names is
/// left out.
///
/// A body whose faces cannot be told apart gets the normals of its triangles, and the entry `note` of the file says why.
///
/// An error when there is nothing to write, when the scene does not hold together, or when a look belongs to a face that
/// the body does not have.
pub fn write(scene: &Scene) -> Result<Vec<u8>, Error> {
    whole(scene, None)
}

/// The same with the components of a document: each use of one is a group with its name and place, and the bodies stand
/// inside of theirs. An error also when the two do not fit together, or for components more than 256 deep.
pub fn write_assembly(scene: &Scene, assembly: &Assembly) -> Result<Vec<u8>, Error> {
    whole(scene, Some(assembly))
}

/// The scene as a `.usdz` file: an archive with the text of `write` in it. `pack` does the same for the text of an
/// assembly.
pub fn write_packed(scene: &Scene) -> Result<Vec<u8>, Error> {
    let data = write(scene)?;
    let name = format!("{}.usda", text::identifier(scene.name, "Scene"));
    pack(&[File { name: &name, data: &data }])
}

fn whole(scene: &Scene, assembly: Option<&Assembly>) -> Result<Vec<u8>, Error> {
    scene.check()?;
    if let Some(assembly) = assembly {
        assembly.check(scene)?;
    }
    let root = text::identifier(scene.name, "Scene");
    let mut writer = Writer { scene, out: Text::default(), notes: Vec::new(), parts: vec![None; scene.parts.len()] };
    writer.out.open("def Xform", &root, scene.name, &["kind = \"assembly\"".to_string()]);
    let mut names = Names::default();
    names.take(PARTS, "");
    writer.parts(&format!("/{root}/{PARTS}"))?;
    match assembly {
        None => {
            for item in &scene.items {
                writer.item(item, &format!("/{root}"), &mut names, true)?;
            }
        }
        Some(assembly) => writer.component(assembly, 0, &format!("/{root}"), names, 1)?,
    }
    writer.out.close();
    let mut head =
        format!("#usda 1.0\n(\n    customLayerData = {{\n        string creator = {}\n", quoted(scene.program));
    if !writer.notes.is_empty() {
        head += &format!("        string note = {}\n", quoted(&writer.notes.join("\n")));
    }
    head += &format!(
        "    }}\n    defaultPrim = \"{root}\"\n    doc = {}\n    metersPerUnit = 0.001\n    upAxis = \"Z\"\n)\n\n",
        quoted(scene.name)
    );
    head += &writer.out.text;
    Ok(head.into_bytes())
}

struct Writer<'a> {
    scene: &'a Scene<'a>,
    out: Text,
    notes: Vec<String>,
    /// Where a part is that stands in several places.
    parts: Vec<Option<String>>,
}

impl Writer<'_> {
    /// Writes each part that several items name.
    fn parts(&mut self, path: &str) -> Result<(), Error> {
        let mut uses = vec![0; self.scene.parts.len()];
        self.scene.items.iter().for_each(|item| uses[item.part] += 1);
        if uses.iter().all(|&count| count < 2) {
            return Ok(());
        }
        let mut names = Names::default();
        // What is of the kind `class` stands nowhere by itself
        self.out.open("class Scope", PARTS, PARTS, &[]);
        for (number, part) in self.scene.parts.iter().enumerate().filter(|(number, _)| uses[*number] > 1) {
            let own = names.take(part.name, "Body");
            let own_path = format!("{path}/{own}");
            // Its real name is only at the mesh: here, places without one would take it over
            self.out.open("def Xform", &own, &own, &[]);
            self.notes.extend(mesh::write(&mut self.out, self.scene, part, &own_path)?);
            self.out.close();
            self.parts[number] = Some(own_path);
        }
        self.out.close();
        Ok(())
    }

    /// A body at its place. `placed` is false where a component around it has moved it there already.
    fn item(&mut self, item: &Item, path: &str, names: &mut Names, placed: bool) -> Result<(), Error> {
        let own = names.take(item.name, "Body");
        let mut about = vec!["kind = \"component\"".to_string()];
        let shared = self.parts[item.part].clone();
        if let Some(part) = &shared {
            about.push("instanceable = true".to_string());
            about.push(format!("prepend references = <{part}>"));
        }
        self.out.open("def Xform", &own, item.name, &about);
        if let (true, Some(place)) = (placed, &item.place) {
            self.place(place);
        }
        if shared.is_none() {
            let part = &self.scene.parts[item.part];
            self.notes.extend(mesh::write(&mut self.out, self.scene, part, &format!("{path}/{own}"))?);
        }
        self.out.close();
        Ok(())
    }

    /// What stands in one use of a component: its bodies, then the components in it.
    fn component(
        &mut self,
        assembly: &Assembly,
        number: usize,
        path: &str,
        mut names: Names,
        depth: usize,
    ) -> Result<(), Error> {
        if depth > DEEPEST {
            let place = format!("component {number}, {}", assembly.uses[number].name);
            return Err(Error::new(place, format!("components more than {DEEPEST} deep in each other")));
        }
        let scene = self.scene;
        for (item, _) in scene.items.iter().zip(&assembly.items).filter(|(_, owner)| **owner == number) {
            self.item(item, path, &mut names, false)?;
        }
        for (inner, one) in assembly.uses.iter().enumerate().filter(|(_, one)| one.around == Some(number)) {
            let real = if one.name.is_empty() { &assembly.components[one.component] } else { &one.name };
            let own = names.take(real, "Component");
            self.out.open("def Xform", &own, real, &["kind = \"group\"".to_string()]);
            self.place(&one.place);
            self.component(assembly, inner, &format!("{path}/{own}"), Names::default(), depth + 1)?;
            self.out.close();
        }
        Ok(())
    }

    /// USD writes a point as a row before the matrix, so the images of the axes are its rows.
    fn place(&mut self, place: &Matrix) {
        if *place == Matrix::IDENTITY {
            return;
        }
        let Matrix { x, y, z, origin } = place;
        let rows = [(x, 0), (y, 0), (z, 0), (origin, 1)];
        let rows = rows.map(|(v, last)| format!("({}, {}, {}, {last})", real(v.x), real(v.y), real(v.z)));
        self.out.line(&format!("matrix4d xformOp:transform = ( {} )", rows.join(", ")));
        self.out.line("uniform token[] xformOpOrder = [\"xformOp:transform\"]");
    }
}
