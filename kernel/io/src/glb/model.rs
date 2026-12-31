// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! glTF files of plain triangles.

use super::{CORNERS, FLOAT, Numbers, POINTS, WHOLE, material};
use crate::json::Json;
use crate::{Error, Model, Triangles};
use num::{Matrix, Vec3};
use std::collections::BTreeMap;

/// The two forms of a glTF file.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Form {
    /// `.glb`: a short text, and the numbers as bytes.
    #[default]
    Binary,
    /// `.gltf`: all of it text, with the numbers as letters (base64) inside.
    Text,
}

/// A glTF file of a model as other programs expect it, in metres with y up: a node above all others turns and scales the
/// millimetres. Normals, colours at the corners, pictures and lines are in it. The same model gives the same bytes.
///
/// [`write`](super::write) is for exact bodies: it says in the file that it counts in millimetres, and tells the sizes of
/// faces and edges.
pub fn write_model(model: &Model, form: Form) -> Result<Vec<u8>, Error> {
    model.check()?;
    let number = |n: usize| Json::Number(n as f64);
    let mut numbers = Numbers::default();
    let mut json =
        vec![("asset", Json::object([("version", Json::text("2.0")), ("generator", Json::text(&model.program))]))];
    let mut materials: Vec<Json> = model.looks.iter().map(material).collect();
    let (mut textures, mut images) = (Vec::new(), Vec::new());
    for picture in model.pictures.iter().filter(|picture| !picture.data.is_empty()) {
        let kind = if picture.data.starts_with(b"\xff\xd8") { "image/jpeg" } else { "image/png" };
        let view = numbers.bytes(&picture.data);
        textures.push(Json::object([("source", number(images.len()))]));
        images.push(Json::object([
            ("name", Json::text(&picture.name)),
            ("mimeType", Json::text(kind)),
            ("bufferView", view),
        ]));
        let texture = Json::object([("index", number(textures.len() - 1))]);
        if let Json::Object(entries) = &mut materials[picture.look]
            && let Some((_, Json::Object(surface))) = entries.iter_mut().find(|entry| entry.0 == "pbrMetallicRoughness")
        {
            surface.push(("baseColorTexture".into(), texture));
        }
    }
    // Colours at the corners are multiplied with that of the material, so theirs is white
    let white = materials.len();
    let mut meshes = Vec::new();
    for part in &model.parts {
        let mut primitives = Vec::new();
        let mut looks: BTreeMap<Option<usize>, Vec<usize>> = BTreeMap::new();
        for i in 0..part.triangles.len() {
            let look = if part.colours.is_empty() { part.look_at(i) } else { Some(white) };
            looks.entry(look).or_default().push(i);
        }
        for (look, triangles) in looks {
            let mut entry = surface(&mut numbers, part, &triangles)?;
            entry.extend(look.map(|look| ("material", number(look))));
            primitives.push(Json::object(entry));
        }
        if !part.lines.is_empty() {
            let place = |point: u32| single(part.points[point as usize]);
            let pairs = part.lines.iter().flat_map(|line| line.windows(2)).flatten();
            let points: Vec<[f32; 3]> = pairs.map(|point| place(*point)).collect();
            let attributes = Json::object([("POSITION", numbers.points(&points))]);
            primitives.push(Json::object([("attributes", attributes), ("mode", Json::Number(1.0))]));
        }
        meshes.push(Json::object([("name", Json::text(&part.name)), ("primitives", Json::List(primitives))]));
    }
    if model.parts.iter().any(|part| !part.colours.is_empty()) {
        let surface = Json::object([("metallicFactor", number(0)), ("roughnessFactor", Json::Number(0.5))]);
        let mut entry = vec![("name", Json::text("colours")), ("pbrMetallicRoughness", surface)];
        if model.parts.iter().flat_map(|part| &part.colours).flatten().any(|colour| colour[3] < 255) {
            entry.push(("alphaMode", Json::text("BLEND")));
        }
        materials.push(Json::object(entry));
    }
    let mut nodes = Vec::new();
    for item in &model.items {
        let part = &model.parts[item.part];
        if part.triangles.is_empty() && part.lines.is_empty() {
            return Err(Error::new(&item.name, "the part has no triangles"));
        }
        let mut entry = vec![("name", Json::text(&item.name)), ("mesh", number(item.part))];
        entry.extend(item.place.map(|place| ("matrix", matrix(&place))));
        nodes.push(Json::object(entry));
    }
    let children = Json::List((0..nodes.len()).map(number).collect());
    // From millimetres with z up to metres with y up
    let list = |numbers: &[f64]| Json::List(numbers.iter().map(|&number| Json::Number(number)).collect());
    let half = std::f64::consts::FRAC_1_SQRT_2;
    let name = if model.name.is_empty() { "model" } else { &model.name };
    nodes.push(Json::object([
        ("name", Json::text(name)),
        ("rotation", list(&[-half, 0.0, 0.0, half])),
        ("scale", list(&[0.001; 3])),
        ("children", children),
    ]));
    let top = Json::List(vec![number(nodes.len() - 1)]);
    json.push(("scene", number(0)));
    json.push(("scenes", Json::List(vec![Json::object([("name", Json::text(&model.name)), ("nodes", top)])])));
    json.push(("nodes", Json::List(nodes)));
    json.push(("meshes", Json::List(meshes)));
    for (key, list) in [("materials", materials), ("textures", textures), ("images", images)] {
        if !list.is_empty() {
            json.push((key, Json::List(list)));
        }
    }
    json.push(("accessors", Json::List(numbers.accessors)));
    json.push(("bufferViews", Json::List(numbers.views)));
    let mut buffer = vec![("byteLength", number(numbers.data.len()))];
    if form == Form::Text {
        let text = format!("data:application/octet-stream;base64,{}", base64(&numbers.data));
        buffer.push(("uri", Json::text(text)));
        json.push(("buffers", Json::List(vec![Json::object(buffer)])));
        return Ok(Json::object(json).write()?.into_bytes());
    }
    json.push(("buffers", Json::List(vec![Json::object(buffer)])));
    super::file(&Json::object(json), &numbers.data)
}

/// Some triangles of a part, with one point for all corners that look the same.
fn surface(numbers: &mut Numbers, part: &Triangles, triangles: &[usize]) -> Result<Vec<(&'static str, Json)>, Error> {
    // Everything about a corner, as bits, so that equal ones are found
    let mut known: BTreeMap<[u32; 9], u32> = BTreeMap::new();
    let mut corners: Vec<[u8; 4]> = Vec::with_capacity(3 * triangles.len());
    let mut from: Vec<(usize, usize)> = Vec::new();
    for &i in triangles {
        for k in 0..3 {
            let mut key = [0; 9];
            key[0] = part.triangles[i][k];
            if let Some(normals) = part.normals.get(i) {
                key[1..4].copy_from_slice(&normals[k].map(f32::to_bits));
            }
            if let Some(colours) = part.colours.get(i) {
                key[4] = u32::from_le_bytes(colours[k]);
            }
            if let Some(places) = part.places.get(i) {
                key[5..7].copy_from_slice(&places[k].map(f32::to_bits));
            }
            let next = from.len() as u32;
            let corner = *known.entry(key).or_insert(next);
            if corner == next {
                from.push((i, k));
            }
            corners.push(corner.to_le_bytes());
        }
    }
    let points: Vec<[f32; 3]> = from.iter().map(|&(i, k)| single(part.points[part.triangles[i][k] as usize])).collect();
    if !points.iter().flatten().all(|v| v.is_finite()) {
        return Err(Error::new(&part.name, "a point is too far away"));
    }
    let mut attributes = vec![("POSITION", numbers.points(&points))];
    let words = |values: Vec<f32>| -> Vec<[u8; 4]> { values.into_iter().map(f32::to_le_bytes).collect() };
    if !part.normals.is_empty() {
        let values = words(from.iter().flat_map(|&(i, k)| part.normals[i][k]).collect());
        attributes.push(("NORMAL", numbers.put::<3>(&values, [FLOAT, POINTS], None)));
    }
    if !part.places.is_empty() {
        let values =
            words(from.iter().flat_map(|&(i, k)| [part.places[i][k][0], 1.0 - part.places[i][k][1]]).collect());
        attributes.push(("TEXCOORD_0", numbers.put::<2>(&values, [FLOAT, POINTS], None)));
    }
    if !part.colours.is_empty() {
        let light = |byte: u8| super::light(f64::from(byte) / 255.0) as f32;
        let colour = |[r, g, b, a]: [u8; 4]| [light(r), light(g), light(b), f32::from(a) / 255.0];
        let values = words(from.iter().flat_map(|&(i, k)| colour(part.colours[i][k])).collect());
        attributes.push(("COLOR_0", numbers.put::<4>(&values, [FLOAT, POINTS], None)));
    }
    Ok(vec![
        ("attributes", Json::object(attributes)),
        ("indices", numbers.put::<1>(&corners, [WHOLE, CORNERS], None)),
        ("mode", Json::Number(4.0)),
    ])
}

fn single(p: Vec3) -> [f32; 3] {
    [p.x as f32, p.y as f32, p.z as f32]
}

fn matrix(place: &Matrix) -> Json {
    let columns = [(place.x, 0.0), (place.y, 0.0), (place.z, 0.0), (place.origin, 1.0)];
    Json::List(columns.iter().flat_map(|(v, last)| [v.x, v.y, v.z, *last]).map(Json::Number).collect())
}

/// Bytes as letters (RFC 4648).
fn base64(data: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for three in data.chunks(3) {
        let bits = (0..3).fold(0, |sum, i| sum << 8 | usize::from(three.get(i).copied().unwrap_or(0)));
        for i in 0..4 {
            let letter = char::from(LETTERS[bits >> (18 - 6 * i) & 63]);
            out.push(if i <= three.len() { letter } else { '=' });
        }
    }
    out
}
