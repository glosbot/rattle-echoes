// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! From exact bodies to triangles.

use super::{Fineness, Model, Placed, Triangles};
use crate::{Error, Part, Scene};
use body::{Coarse, Topology, light, topology};
use std::collections::BTreeMap;

impl Scene<'_> {
    /// The bodies as triangles, for the writers of the formats that hold those: with their names, looks and places, and with
    /// all triangles that they have. These stay within 0.002 mm of the exact surfaces.
    pub fn model(&self) -> Result<Model, Error> {
        self.model_with(|part| {
            let found = if part.faces.is_empty() { None } else { Some(faces(self, part)?) };
            let mesh = &part.body.mesh;
            let mut made = Triangles {
                name: part.name.to_string(),
                points: mesh.points.clone(),
                triangles: mesh.triangles.clone(),
                look: part.look,
                ..Triangles::default()
            };
            if let Some(found) = found {
                made.looks = vec![None; made.triangles.len()];
                for (face, look) in looks(part, &found)? {
                    for triangle in &found.faces[face as usize].triangles {
                        made.looks[*triangle as usize] = Some(look);
                    }
                }
            }
            Ok(made)
        })
    }

    /// The same with larger triangles, as `fineness` asks for them, and with the normals of the exact surfaces at their
    /// corners. An error also when the faces of a body cannot be told apart.
    pub fn model_as(&self, fineness: &Fineness) -> Result<Model, Error> {
        fineness.check()?;
        let coarse = Coarse { distance: fineness.distance, angle: fineness.angle, normals: fineness.angle };
        self.model_with(|part| {
            let wrong = |text: String| Error::new(part.name, text);
            let found = faces(self, part)?;
            let light = light(self.shapes, part.body, &found, &coarse).map_err(|e| wrong(e.to_string()))?;
            let light = light.ok_or_else(|| wrong("its faces do not belong to it".into()))?;
            let face_looks = looks(part, &found)?;
            let mut numbers: Vec<u32> = vec![u32::MAX; part.body.mesh.points.len()];
            let mut made = Triangles { name: part.name.to_string(), look: part.look, ..Triangles::default() };
            for corners in &light.triangles {
                let seen = corners.map(|corner| light.points[corner as usize]);
                made.triangles.push(seen.map(|seen| {
                    let number = &mut numbers[seen.point as usize];
                    if *number == u32::MAX {
                        *number = made.points.len() as u32;
                        made.points.push(part.body.mesh.points[seen.point as usize]);
                    }
                    *number
                }));
                made.normals.push(seen.map(|seen| [seen.normal.x as f32, seen.normal.y as f32, seen.normal.z as f32]));
                if !face_looks.is_empty() {
                    made.looks.push(face_looks.get(&seen[0].face).copied());
                }
            }
            if part.body.solid
                && let Err(what) = made.mesh().check()
            {
                return Err(wrong(format!("so few triangles do not close it: {what}")));
            }
            fineness.divide(&mut made)?;
            Ok(made)
        })
    }

    fn model_with(&self, make: impl Fn(&Part) -> Result<Triangles, Error>) -> Result<Model, Error> {
        self.check()?;
        Ok(Model {
            name: self.name.to_string(),
            program: self.program.to_string(),
            looks: self.looks.clone(),
            parts: self.parts.iter().map(make).collect::<Result<_, _>>()?,
            items: self
                .items
                .iter()
                .map(|item| Placed { name: item.name.to_string(), part: item.part, place: item.place })
                .collect(),
            ..Model::default()
        })
    }
}

fn faces(scene: &Scene, part: &Part) -> Result<Topology, Error> {
    topology(scene.shapes, part.body).map_err(|e| Error::new(part.name, e.to_string()))
}

/// The looks of single faces by the numbers of the faces.
fn looks(part: &Part, found: &Topology) -> Result<BTreeMap<u32, u32>, Error> {
    if let Some((face, _)) = part.faces.iter().find(|(face, _)| *face as usize >= found.faces.len()) {
        return Err(Error::new(part.name, format!("there is no face {face} that could have a look")));
    }
    Ok(part.faces.iter().map(|&(face, look)| (face, look as u32)).collect())
}
