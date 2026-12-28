// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Reads GLB files, only as far as the tests need it.

use io::glb::{Glb, Mesh, Node, Shape};
use io::json::Json;
use num::{Matrix, Vec3};
use std::collections::BTreeMap;

pub fn list<'a>(json: &'a Json, key: &str) -> &'a [Json] {
    json.get(key).and_then(Json::as_list).unwrap_or(&[])
}

pub fn text<'a>(json: &'a Json, key: &str) -> &'a str {
    json.get(key).and_then(Json::as_text).unwrap()
}

pub fn number(json: &Json, key: &str) -> Option<usize> {
    json.get(key).and_then(Json::as_number).map(|n| n as usize)
}

/// A whole file; good enough for files that `Glb` can hold.
pub fn read(file: &[u8]) -> Glb {
    let long = |at: usize| u32::from_le_bytes([file[at], file[at + 1], file[at + 2], file[at + 3]]) as usize;
    assert_eq!((&file[..4], long(4), long(8)), (&b"glTF"[..], 2, file.len()));
    let end = 20 + long(12);
    let json = Json::read(&file[20..end]).unwrap();
    let binary = &file[end + 8..];
    let numbers = |accessor: usize| -> Vec<[u8; 4]> {
        let accessor = &list(&json, "accessors")[accessor];
        let view = &list(&json, "bufferViews")[number(accessor, "bufferView").unwrap()];
        let start = number(view, "byteOffset").unwrap();
        let bytes = &binary[start..start + number(view, "byteLength").unwrap()];
        bytes.chunks(4).map(|b| [b[0], b[1], b[2], b[3]]).collect()
    };
    let floats = |part: &Json, name: &str| -> Vec<f32> {
        let accessor = part.get("attributes").and_then(|a| number(a, name));
        accessor.map_or_else(Vec::new, |a| numbers(a).into_iter().map(f32::from_le_bytes).collect())
    };
    let points = |part: &Json, name: &str| -> Vec<[f32; 3]> {
        floats(part, name).chunks(3).map(|p| [p[0], p[1], p[2]]).collect()
    };
    let mut glb = Glb {
        program: text(json.get("asset").unwrap(), "generator").into(),
        about: json.get("asset").unwrap().get("extras").unwrap().clone(),
        materials: list(&json, "materials").to_vec(),
        shapes: Vec::new(),
        meshes: Vec::new(),
        nodes: Vec::new(),
    };
    let mut shapes: BTreeMap<usize, usize> = BTreeMap::new();
    for mesh in list(&json, "meshes") {
        let parts = list(mesh, "primitives");
        let corners = number(&parts[0], "indices").unwrap();
        let shape = *shapes.entry(corners).or_insert_with(|| {
            let empty = Json::Null;
            let lines = parts.get(1).unwrap_or(&empty);
            glb.shapes.push(Shape {
                points: points(&parts[0], "POSITION"),
                normals: points(&parts[0], "NORMAL"),
                faces: floats(&parts[0], "_FACE"),
                triangles: numbers(corners).into_iter().map(u32::from_le_bytes).collect(),
                lines: points(lines, "POSITION"),
                edges: floats(lines, "_EDGE"),
            });
            glb.shapes.len() - 1
        });
        let topology = mesh.get("extras").and_then(|extras| extras.get("topology")).cloned();
        let material = number(&parts[0], "material");
        glb.meshes.push(Mesh { name: text(mesh, "name").into(), shape, material, topology });
    }
    for node in list(&json, "nodes") {
        let m: Vec<f64> = list(node, "matrix").iter().filter_map(Json::as_number).collect();
        let column = |k: usize| Vec3::new(m[4 * k], m[4 * k + 1], m[4 * k + 2]);
        let place = (m.len() == 16).then(|| Matrix { x: column(0), y: column(1), z: column(2), origin: column(3) });
        let extras = node.get("extras").unwrap().clone();
        glb.nodes.push(Node { name: text(node, "name").into(), mesh: number(node, "mesh").unwrap(), place, extras });
    }
    glb
}
