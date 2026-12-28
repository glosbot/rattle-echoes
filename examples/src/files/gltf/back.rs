// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What the designs read back from the bytes of a GLB file, and what they write down about it.

use super::Model;
use crate::Stage;
use crate::draw::together;
use echoes_kernel::{Error, Matrix, Result, Vec3, file::json::Json, moved};

/// What is read back from the bytes of a GLB file.
pub(super) struct File {
    pub json: Json,
    binary: Vec<u8>,
    size: usize,
}

fn broken() -> Error {
    Error::argument("the file does not say what a GLB file has to say")
}

fn number(json: &Json, key: &str) -> Result<usize> {
    Ok(json.get(key).and_then(Json::as_number).ok_or_else(broken)? as usize)
}

/// A file is a header of 12 bytes and two parts, each with its length and its kind: the text and the numbers.
pub(super) fn read(data: &[u8]) -> Result<File> {
    let word = |at: usize| -> Result<usize> {
        let bytes = data.get(at..at + 4).ok_or_else(broken)?;
        Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as usize)
    };
    if data.get(..4) != Some(b"glTF") || word(8)? != data.len() {
        return Err(broken());
    }
    let text = word(12)?;
    let json = Json::read(data.get(20..20 + text).ok_or_else(broken)?)?;
    let binary = data.get(28 + text..).ok_or_else(broken)?.to_vec();
    Ok(File { json, binary, size: data.len() })
}

impl File {
    pub fn list(&self, key: &str) -> &[Json] {
        self.json.get(key).and_then(Json::as_list).unwrap_or(&[])
    }

    /// The numbers of an accessor: where they start, and how many.
    fn accessor(&self, number_of: usize) -> Result<(usize, usize)> {
        let accessor = self.list("accessors").get(number_of).ok_or_else(broken)?;
        let view = self.list("bufferViews").get(number(accessor, "bufferView")?).ok_or_else(broken)?;
        Ok((number(view, "byteOffset")?, number(accessor, "count")?))
    }

    fn four(&self, at: usize) -> Result<[u8; 4]> {
        let bytes = self.binary.get(at..at + 4).ok_or_else(broken)?;
        Ok([bytes[0], bytes[1], bytes[2], bytes[3]])
    }

    /// The points and the corners of the triangles of a mesh.
    fn triangles(&self, mesh: usize) -> Result<(Vec<Vec3>, Vec<usize>)> {
        let mesh = self.list("meshes").get(mesh).ok_or_else(broken)?;
        let first = mesh.get("primitives").and_then(Json::as_list).and_then(<[Json]>::first).ok_or_else(broken)?;
        let position = number(first.get("attributes").ok_or_else(broken)?, "POSITION")?;
        let (start, count) = self.accessor(position)?;
        let value = |i: usize| Ok::<f64, Error>(f64::from(f32::from_le_bytes(self.four(start + 4 * i)?)));
        let points = (0..count)
            .map(|p| Ok(Vec3::new(value(3 * p)?, value(3 * p + 1)?, value(3 * p + 2)?)))
            .collect::<Result<Vec<_>>>()?;
        let (start, count) = self.accessor(number(first, "indices")?)?;
        let corners = (0..count)
            .map(|i| Ok(u32::from_le_bytes(self.four(start + 4 * i)?) as usize))
            .collect::<Result<Vec<_>>>()?;
        Ok((points, corners))
    }

    /// Name, mesh and place of everything that stands in the scene. A matrix is written column by column.
    pub fn nodes(&self) -> Result<Vec<(String, usize, Matrix)>> {
        self.list("nodes")
            .iter()
            .map(|node| {
                let name = node.get("name").and_then(Json::as_text).ok_or_else(broken)?;
                let list = node.get("matrix").and_then(Json::as_list).ok_or_else(broken)?;
                let m = list.iter().map(|x| x.as_number().ok_or_else(broken)).collect::<Result<Vec<_>>>()?;
                let column = |k: usize| Vec3::new(m[4 * k], m[4 * k + 1], m[4 * k + 2]);
                let place = Matrix { x: column(0), y: column(1), z: column(2), origin: column(3) };
                Ok((name.to_string(), number(node, "mesh")?, place))
            })
            .collect()
    }

    /// The box around everything, from the points of the meshes at the places of the nodes.
    pub fn bounds(&self) -> Result<[Vec3; 2]> {
        let (mut low, mut high) = ([f64::MAX; 3], [f64::MIN; 3]);
        for (_, mesh, place) in self.nodes()? {
            for point in self.triangles(mesh)?.0 {
                let p = place.point(point);
                for (k, x) in [p.x, p.y, p.z].into_iter().enumerate() {
                    low[k] = low[k].min(x);
                    high[k] = high[k].max(x);
                }
            }
        }
        Ok([Vec3::new(low[0], low[1], low[2]), Vec3::new(high[0], high[1], high[2])])
    }

    /// The volume inside the triangles of a mesh: the sum of the pyramids from the origin to each of them.
    pub fn volume(&self, mesh: usize) -> Result<f64> {
        let (points, corners) = self.triangles(mesh)?;
        let pyramid = |t: &[usize]| points[t[0]].dot(points[t[1]].cross(points[t[2]])) / 6.0;
        Ok(corners.as_chunks::<3>().0.iter().map(|t| pyramid(t)).sum())
    }

    /// Writes down what the file holds, beside what was put into it.
    pub fn proofs(&self, stage: &mut Stage, model: &Model) -> Result<()> {
        stage.note("Size of the file", self.size as f64, "bytes");
        let pairs = [
            ("Places in the file (nodes)", "nodes", model.items.len()),
            ("Bodies stored once (meshes)", "meshes", model.parts.len()),
            ("Looks (materials)", "materials", model.materials.len()),
        ];
        for (name, key, expected) in pairs {
            stage.proof(name, self.list(key).len() as f64, "", expected as f64);
        }
        let mut drawn = 0;
        for (_, mesh, _) in self.nodes()? {
            drawn += self.triangles(mesh)?.1.len() / 3;
        }
        let put: usize = model.items.iter().map(|item| model.parts[item.1].1.mesh.triangles.len()).sum();
        stage.proof("Triangles that a viewer draws", drawn as f64, "", put as f64);
        let extras = self.json.get("asset").and_then(|asset| asset.get("extras"));
        let millimetres = extras.and_then(|e| e.get("units")).and_then(Json::as_text) == Some("mm");
        let up = extras.and_then(|e| e.get("up")).and_then(Json::as_text) == Some("Z");
        stage.proof("The file says millimetres, z up", f64::from(u8::from(millimetres && up)), "", 1.0);
        Ok(())
    }

    /// Shows every body at the places that the file gives, one part for each mesh.
    pub fn show(&self, stage: &mut Stage, model: &Model) -> Result<()> {
        let nodes = self.nodes()?;
        for (mesh, (name, body, material)) in model.parts.iter().enumerate() {
            let mut all = Vec::new();
            for (_, _, place) in nodes.iter().filter(|node| node.1 == mesh) {
                all.push(moved(&mut stage.shapes, body, place)?);
            }
            stage.show(*name, model.materials[*material].drawn, together(&all)?)?;
        }
        Ok(())
    }
}
