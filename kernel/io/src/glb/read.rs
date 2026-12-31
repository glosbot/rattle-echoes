// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Reading glTF 2.0: GLB files, and `.gltf` files with their numbers inside or beside them.

use super::values::Values;
use crate::json::Json;
use crate::model::{Files, MOST_PLACES, Model, Picture, Placed, Triangles, Y_UP, settled};
use crate::{Error, Look};
use num::{Matrix, Vec3};
use std::collections::BTreeMap;

/// Extensions that may be needed: they are read, or without them a body only looks different.
const KNOWN: [&str; 4] =
    ["KHR_mesh_quantization", "KHR_texture_transform", "KHR_lights_punctual", "KHR_materials_unlit"];

/// The bodies of a GLB or glTF file, in millimetres with z up: plain glTF means metres with y up, and a file of
/// [`write`](super::write) says that it does not.
///
/// `files` finds what lies beside the file: numbers in `.bin` files, and pictures. Everything in the first scene is read,
/// each mesh once and with all its places. Movements, bones and other shapes of a mesh are named in `Model::left_out`,
/// and so is what glTF says about light. Packed numbers (Draco, meshopt) are refused.
pub fn read(data: &[u8], files: &Files) -> Result<Model, Error> {
    let (json, inside) = if data.starts_with(b"glTF") { chunks(data)? } else { (data, None) };
    let json =
        Json::read(json).map_err(|error| Error::new(format!("the JSON part, {}", error.place), error.message))?;
    let version = json.get("asset").and_then(|asset| asset.get("version")).and_then(Json::as_text);
    match version {
        Some(version) if version.starts_with("2.") => {}
        Some(version) => return Err(Error::new("the glTF file", format!("version {version} is not read, only 2"))),
        None => return Err(Error::new("the glTF file", "it does not say its version, so it is none")),
    }
    let list = |of: &str, key: &str| -> Vec<String> {
        let names = json.get(key).and_then(Json::as_list).unwrap_or_default().iter().filter_map(Json::as_text);
        names.filter(|name| name.starts_with(of)).map(str::to_string).collect()
    };
    for name in list("", "extensionsRequired") {
        if !KNOWN.contains(&name.as_str()) && !name.starts_with("KHR_materials_") {
            return Err(Error::new("the glTF file", format!("it needs {name}, which is not read")));
        }
    }
    let mut reader = Reader { values: Values::new(&json, inside, files), json: &json, model: Model::default() };
    reader.materials(files)?;
    reader.meshes()?;
    reader.scene()?;
    let model = &mut reader.model;
    for (key, what) in [("animations", "movements"), ("skins", "bones"), ("cameras", "cameras")] {
        if json.get(key).and_then(Json::as_list).is_some_and(|list| !list.is_empty()) {
            model.leave_out(what);
        }
    }
    for name in list("KHR_materials_", "extensionsUsed") {
        model.leave_out(format!("the looks of {name}"));
    }
    if model.items.is_empty() {
        return Err(Error::new("the glTF file", "it has no triangles"));
    }
    // Large numbers can make places without an end
    model.check()?;
    Ok(reader.model)
}

/// The JSON part of a GLB file, and its numbers.
fn chunks(data: &[u8]) -> Result<(&[u8], Option<&[u8]>), Error> {
    let wrong = |what: &str| Error::new("the GLB file", what);
    let number = |at: usize| -> Result<usize, Error> {
        let bytes = data.get(at..at + 4).ok_or_else(|| wrong("it ends too early"))?;
        Ok(bytes.iter().rev().fold(0, |sum, &byte| sum << 8 | usize::from(byte)))
    };
    if number(4)? != 2 {
        return Err(wrong(&format!("version {} is not read, only 2", number(4)?)));
    }
    if number(8)? > data.len() {
        return Err(wrong("it is shorter than it says"));
    }
    let (mut json, mut inside) = (None, None);
    let mut at = 12;
    while at + 8 <= number(8)? {
        let (length, kind) = (number(at)?, number(at + 4)?);
        let chunk = data.get(at + 8..at + 8 + length).ok_or_else(|| wrong("a part of it ends too late"))?;
        match kind {
            0x4e4f_534a => json = json.or(Some(chunk)),
            0x004e_4942 => inside = inside.or(Some(chunk)),
            _ => {}
        }
        at += 8 + length.next_multiple_of(4);
    }
    Ok((json.ok_or_else(|| wrong("it has no JSON part"))?, inside))
}

struct Reader<'a> {
    json: &'a Json,
    values: Values<'a>,
    model: Model,
}

/// What an entry of the file says under a key, as the number of another entry.
fn index(entry: &Json, key: &str) -> Option<usize> {
    let number = entry.get(key)?.as_number()?;
    (number >= 0.0 && number.fract() == 0.0 && number < 1e9).then_some(number as usize)
}

fn numbers<const N: usize>(entry: &Json, key: &str) -> Result<Option<[f64; N]>, Error> {
    let Some(list) = entry.get(key) else { return Ok(None) };
    let values: Option<Vec<f64>> = list.as_list().and_then(|list| list.iter().map(Json::as_number).collect());
    let wrong = || Error::new("the glTF file", format!("\"{key}\" is no list of {N} numbers"));
    values.and_then(|values| values.try_into().ok()).map(Some).ok_or_else(wrong)
}

fn name(entry: &Json, kind: &str, number: usize) -> String {
    let own = entry.get("name").and_then(Json::as_text).filter(|name| !name.is_empty());
    own.map_or_else(|| format!("{kind} {number}"), str::to_string)
}

/// From light to the numbers of a screen (sRGB).
fn screen(part: f64) -> f64 {
    let part = part.clamp(0.0, 1.0);
    if part <= 0.003_130_8 { part * 12.92 } else { 1.055 * part.powf(1.0 / 2.4) - 0.055 }
}

impl<'a> Reader<'a> {
    fn list(&self, key: &str) -> &'a [Json] {
        let json: &'a Json = self.json;
        json.get(key).and_then(Json::as_list).unwrap_or_default()
    }

    fn materials(&mut self, files: &Files) -> Result<(), Error> {
        for (number, material) in self.list("materials").iter().enumerate() {
            let own = material.get("pbrMetallicRoughness").unwrap_or(&Json::Null);
            let [r, g, b, cover] = numbers(own, "baseColorFactor")?.unwrap_or([1.0; 4]);
            let part = |key: &str| own.get(key).and_then(Json::as_number).unwrap_or(1.0).clamp(0.0, 1.0);
            let mut look = Look::plain(&name(material, "material", number), [255; 4]);
            look.color.rgb = [r, g, b].map(screen);
            // Without a mode the surface covers all, whatever the fourth number says
            let covers = material.get("alphaMode").and_then(Json::as_text).unwrap_or("OPAQUE") == "OPAQUE";
            look.color.opacity = if covers { 1.0 } else { cover.clamp(0.0, 1.0) };
            (look.metalness, look.roughness) = (part("metallicFactor"), part("roughnessFactor"));
            self.model.looks.push(look);
            if let Some(texture) = own.get("baseColorTexture") {
                self.picture(number, texture, files)?;
            }
            let more = ["normalTexture", "occlusionTexture", "emissiveTexture"];
            if more.iter().any(|key| material.get(key).is_some()) || own.get("metallicRoughnessTexture").is_some() {
                self.model.leave_out("pictures that are no colours");
            }
        }
        Ok(())
    }

    /// The picture on a material. One that is not at hand has no bytes.
    fn picture(&mut self, look: usize, texture: &Json, files: &Files) -> Result<(), Error> {
        let source = index(texture, "index").and_then(|texture| self.list("textures").get(texture));
        let Some(number) = source.and_then(|source| index(source, "source")) else {
            self.model.leave_out("pictures of kinds that are not known");
            return Ok(());
        };
        let wrong = |what: &str| Error::new(format!("picture {number}"), what);
        let image = self.list("images").get(number).ok_or_else(|| wrong("it is not there"))?;
        let uri = image.get("uri").and_then(Json::as_text);
        let data = match (index(image, "bufferView"), uri) {
            (Some(view), _) => self.values.view(view)?.0.to_vec(),
            (None, Some(uri)) => super::values::fetch(uri, files).unwrap_or_default(),
            (None, None) => return Err(wrong("it has neither numbers nor a file")),
        };
        let outside = uri.filter(|uri| !uri.starts_with("data:")).map(str::to_string);
        let name = outside.unwrap_or_else(|| name(image, "picture", number));
        self.model.pictures.push(Picture { look, name, data });
        Ok(())
    }

    /// All meshes as parts with the same numbers, also those without triangles.
    fn meshes(&mut self) -> Result<(), Error> {
        for (number, mesh) in self.list("meshes").iter().enumerate() {
            let mut part = Triangles { name: name(mesh, "mesh", number), ..Triangles::default() };
            for primitive in mesh.get("primitives").and_then(Json::as_list).unwrap_or_default() {
                self.primitive(&mut part, primitive)
                    .map_err(|error| Error::new(format!("mesh {number}, {}", error.place), error.message))?;
            }
            let count = part.triangles.len();
            if part.looks.iter().all(|look| *look == part.looks[0]) {
                part.look = part.looks.first().copied().flatten().map(|look| look as usize);
                part.looks.clear();
            }
            part.colours.truncate(count);
            let empty = settled(&mut part);
            self.model.left_out_empty(empty);
            self.model.parts.push(part);
        }
        Ok(())
    }

    fn primitive(&mut self, part: &mut Triangles, primitive: &Json) -> Result<(), Error> {
        let wrong = |what: String| Error::new("a primitive", what);
        if primitive.get("targets").is_some() {
            self.model.leave_out("other shapes of meshes (morph targets)");
        }
        let attributes = primitive.get("attributes").unwrap_or(&Json::Null);
        let packed = ["KHR_draco_mesh_compression", "EXT_meshopt_compression"];
        let extensions = primitive.get("extensions").unwrap_or(&Json::Null);
        let Some(position) = index(attributes, "POSITION") else {
            if let Some(name) = packed.iter().find(|name| extensions.get(name).is_some()) {
                return Err(wrong(format!("its numbers are packed with {name}, which is not read")));
            }
            return Ok(());
        };
        let points = self.values.read::<3>(position)?;
        if !points.iter().flatten().all(|v| v.is_finite()) {
            return Err(wrong("a point is not a number".into()));
        }
        let corners: Vec<u32> = match index(primitive, "indices") {
            Some(indices) => self.values.whole(indices)?,
            None => (0..points.len() as u32).collect(),
        };
        if let Some(corner) = corners.iter().find(|&&corner| corner as usize >= points.len()) {
            return Err(wrong(format!("there is no point {corner}")));
        }
        let before = part.points.len() as u32;
        if points.len() + part.points.len() > u32::MAX as usize {
            return Err(wrong("too many points for one mesh".into()));
        }
        let mode = primitive.get("mode").and_then(Json::as_number).unwrap_or(4.0);
        let line = |corners: &[u32]| corners.iter().map(|corner| corner + before).collect::<Vec<u32>>();
        let mut triangles: Vec<[u32; 3]> = Vec::new();
        match mode as i64 {
            1 => part.lines.extend(corners.as_chunks::<2>().0.iter().map(|pair| line(pair))),
            2 if corners.len() > 1 => part.lines.push(line(&[&corners[..], &corners[..1]].concat())),
            3 if corners.len() > 1 => part.lines.push(line(&corners)),
            4 if !corners.len().is_multiple_of(3) => return Err(wrong("its last triangle is not whole".into())),
            4 => triangles = corners.as_chunks::<3>().0.to_vec(),
            // Every second triangle of a strip goes the other way round
            5 => triangles.extend(corners.windows(3).enumerate().map(|(i, c)| [c[i % 2], c[1 - i % 2], c[2]])),
            6 => triangles.extend(corners.windows(2).skip(1).map(|pair| [corners[0], pair[0], pair[1]])),
            0 => self.model.leave_out("single points"),
            2 | 3 => {}
            mode => return Err(wrong(format!("the mode {mode} is not known"))),
        }
        part.points.extend(points.iter().map(|&[x, y, z]| Vec3::new(x, y, z)));
        self.dress(part, primitive, attributes, &triangles, &points)?;
        part.triangles.extend(triangles.iter().map(|triangle| triangle.map(|corner| corner + before)));
        Ok(())
    }

    /// Looks, normals, colours and places on pictures for the next triangles of a part.
    fn dress(
        &mut self,
        part: &mut Triangles,
        primitive: &Json,
        attributes: &Json,
        triangles: &[[u32; 3]],
        points: &[[f64; 3]],
    ) -> Result<(), Error> {
        let (before, now) = (part.triangles.len(), part.triangles.len() + triangles.len());
        if triangles.is_empty() {
            return Ok(());
        }
        let material = index(primitive, "material");
        if material.is_some_and(|material| material >= self.model.looks.len()) {
            return Err(Error::new("a primitive", "its material is not there"));
        }
        part.looks.resize(now, material.map(|material| material as u32));
        let checked = |key: &str| -> Result<Option<usize>, Error> {
            let Some(accessor) = index(attributes, key) else { return Ok(None) };
            if self.values.count(accessor)? != points.len() {
                return Err(Error::new("a primitive", format!("{key} has not one value for each point")));
            }
            Ok(Some(accessor))
        };
        let (normals, colours) = (checked("NORMAL")?, checked("COLOR_0")?);
        let own = material.and_then(|material| self.list("materials").get(material));
        let texture = own.and_then(|own| own.get("pbrMetallicRoughness")).and_then(|own| own.get("baseColorTexture"));
        let moved = texture.and_then(|texture| texture.get("extensions")).and_then(|e| e.get("KHR_texture_transform"));
        let texture = moved.filter(|moved| moved.get("texCoord").is_some()).or(texture);
        let set = texture.map(|texture| index(texture, "texCoord").unwrap_or(0));
        let checked = |key: &str| {
            index(attributes, key).filter(|&accessor| self.values.count(accessor).ok() == Some(points.len()))
        };
        let places = checked(&format!("TEXCOORD_{}", set.unwrap_or(0)));

        // Triangles without normals are flat (glTF 2.0, 3.7.2.1)
        let flat = |part: &Triangles, i: usize| {
            let [a, b, c] = part.triangles[i].map(|corner| part.points[corner as usize]);
            [flat_normal(a, b, c); 3]
        };
        if normals.is_some() || !part.normals.is_empty() {
            for i in part.normals.len()..before {
                let normal = flat(part, i);
                part.normals.push(normal);
            }
            let found = normals.map(|normals| self.values.read::<3>(normals)).transpose()?;
            for triangle in triangles {
                part.normals.push(match &found {
                    Some(found) => triangle.map(|corner| found[corner as usize].map(|part| part as f32)),
                    None => {
                        let [a, b, c] = triangle.map(|corner| {
                            let [x, y, z] = points[corner as usize];
                            Vec3::new(x, y, z)
                        });
                        [flat_normal(a, b, c); 3]
                    }
                });
            }
            if part.normals.iter().flatten().flatten().any(|v| !v.is_finite()) {
                return Err(Error::new("a primitive", "a normal is not a number"));
            }
        }
        if colours.is_some() || !part.colours.is_empty() {
            // Those without colours of their own have that of their look
            let of =
                |model: &Model, look: Option<u32>| look.map_or([255; 4], |look| model.looks[look as usize].bytes());
            for i in part.colours.len()..before {
                part.colours.push([of(&self.model, part.looks[i]); 3]);
            }
            let found = colours.map(|colours| self.values.colours(colours)).transpose()?;
            let factor: [f64; 4] = match own.and_then(|own| own.get("pbrMetallicRoughness")) {
                Some(own) => numbers(own, "baseColorFactor")?.unwrap_or([1.0; 4]),
                None => [1.0; 4],
            };
            let plain = of(&self.model, material.map(|material| material as u32));
            for triangle in triangles {
                part.colours.push(triangle.map(|corner| match &found {
                    Some(found) => {
                        let light: [f64; 4] = std::array::from_fn(|i| found[corner as usize][i] * factor[i]);
                        let [r, g, b, a] = light;
                        [screen(r), screen(g), screen(b), a.clamp(0.0, 1.0)].map(|part| (part * 255.0).round() as u8)
                    }
                    None => plain,
                }));
            }
        }
        if (places.is_some() && set.is_some()) || !part.places.is_empty() {
            part.places.resize(before, [[0.0; 2]; 3]);
            let found = places.map(|places| self.values.read::<2>(places)).transpose()?;
            let turn = moved.map(texture_place).transpose()?;
            for triangle in triangles {
                part.places.push(triangle.map(|corner| {
                    let Some([u, v]) = found.as_ref().map(|found| found[corner as usize]) else { return [0.0; 2] };
                    let [u, v] =
                        turn.map_or([u, v], |[a, b, c]| [a[0] * u + b[0] * v + c[0], a[1] * u + b[1] * v + c[1]]);
                    // glTF counts from the top of the picture down
                    [u as f32, (1.0 - v) as f32]
                }));
            }
            if part.places.iter().flatten().flatten().any(|v| !v.is_finite()) {
                return Err(Error::new("a primitive", "a place on a picture is not a number"));
            }
        }
        Ok(())
    }

    /// What stands in the scene: every node with a mesh, at the place to which the nodes above it bring it.
    fn scene(&mut self) -> Result<(), Error> {
        let nodes = self.list("nodes");
        let wrong = |node: usize, what: &str| Error::new(format!("node {node}"), what);
        let children = |entry: &Json, key: &str| -> Vec<usize> {
            let list = entry.get(key).and_then(Json::as_list).unwrap_or_default();
            list.iter().filter_map(Json::as_number).map(|number| number as usize).collect()
        };
        let scenes = self.list("scenes");
        let roots: Vec<usize> = match scenes.get(index(self.json, "scene").unwrap_or(0)) {
            Some(scene) => children(scene, "nodes"),
            None => {
                let mut below = vec![false; nodes.len()];
                for child in nodes.iter().flat_map(|node| children(node, "children")) {
                    *below.get_mut(child).ok_or_else(|| wrong(child, "it is not there"))? = true;
                }
                (0..nodes.len()).filter(|&node| !below[node]).collect()
            }
        };
        if scenes.len() > 1 {
            self.model.leave_out(format!("{} further scenes", scenes.len() - 1));
        }
        let about = self.json.get("asset").and_then(|asset| asset.get("extras")).unwrap_or(&Json::Null);
        let says = |key: &str, value: &str| about.get(key).and_then(Json::as_text) == Some(value);
        let mut whole = if says("up", "Z") { Matrix::IDENTITY } else { Y_UP };
        if !says("units", "mm") {
            (whole.x, whole.y, whole.z) = (whole.x * 1000.0, whole.y * 1000.0, whole.z * 1000.0);
        }
        let generator = self.json.get("asset").and_then(|asset| asset.get("generator")).and_then(Json::as_text);
        self.model.program = generator.unwrap_or_default().to_string();
        let title = scenes.get(index(self.json, "scene").unwrap_or(0)).and_then(|scene| scene.get("name"));
        self.model.name = title.and_then(Json::as_text).unwrap_or_default().to_string();
        let mut seen = vec![false; nodes.len()];
        let mut left: Vec<(usize, Matrix)> = roots.into_iter().rev().map(|node| (node, whole)).collect();
        while let Some((number, above)) = left.pop() {
            let node = nodes.get(number).ok_or_else(|| wrong(number, "it is not there"))?;
            if std::mem::replace(&mut seen[number], true) {
                return Err(wrong(number, "it hangs below two others, or below itself"));
            }
            let place = own_place(node)?.then(&above);
            left.extend(children(node, "children").into_iter().rev().map(|child| (child, place)));
            let Some(mesh) = index(node, "mesh") else { continue };
            let part = self.model.parts.get(mesh).ok_or_else(|| wrong(number, "its mesh is not there"))?;
            if part.triangles.is_empty() && part.lines.is_empty() {
                continue;
            }
            let name = node.get("name").and_then(Json::as_text).filter(|name| !name.is_empty());
            let name = name.unwrap_or(&part.name).to_string();
            if !(place.determinant().is_finite() && place.determinant() != 0.0) {
                self.model.leave_out(format!("\"{name}\", which its place makes flat"));
                continue;
            }
            if node.get("extensions").is_some_and(|all| all.get("EXT_mesh_gpu_instancing").is_some()) {
                self.model.leave_out(format!("further places of \"{name}\""));
            }
            self.model.items.push(Placed {
                name,
                part: mesh,
                place: Some(tidy(place)).filter(|p| *p != Matrix::IDENTITY),
            });
            if self.model.items.len() > MOST_PLACES {
                return Err(Error::new("the glTF file", "its meshes stand at more than a million places"));
            }
        }
        self.tidy_parts();
        Ok(())
    }

    /// Where a mesh of a file in metres always stands enlarged, its points are given in millimetres instead.
    fn tidy_parts(&mut self) {
        let mut scales: BTreeMap<usize, Option<f64>> = BTreeMap::new();
        for item in &self.model.items {
            let scale = item.place.unwrap_or(Matrix::IDENTITY).even_scale().filter(|scale| *scale > 0.0);
            let known = scales.entry(item.part).or_insert(scale);
            let same = known.zip(scale).is_some_and(|(a, b)| (a - b).abs() <= 1e-9 * b);
            *known = known.filter(|_| same);
        }
        for (part, scale) in &scales {
            let Some(scale) = scale.filter(|scale| *scale != 1.0) else { continue };
            // 1000.0000000000001 is a thousand
            let round = scale.round();
            let scale = if (scale - round).abs() < 1e-9 * scale { round } else { scale };
            self.model.parts[*part].points.iter_mut().for_each(|p| *p = *p * scale);
            for item in self.model.items.iter_mut().filter(|item| item.part == *part) {
                let Matrix { x, y, z, origin } = item.place.unwrap_or(Matrix::IDENTITY);
                let place = tidy(Matrix { x: x / scale, y: y / scale, z: z / scale, origin });
                item.place = (place != Matrix::IDENTITY).then_some(place);
            }
        }
    }
}

/// A place without the last digits that come from turning there and back.
fn tidy(place: Matrix) -> Matrix {
    let axis = |v: Vec3| {
        let round = |x: f64| if (x - x.round()).abs() < 1e-14 { x.round() + 0.0 } else { x };
        Vec3::new(round(v.x), round(v.y), round(v.z))
    };
    Matrix { x: axis(place.x), y: axis(place.y), z: axis(place.z), origin: place.origin }
}

/// The normal of a triangle without normals of its own.
fn flat_normal(a: Vec3, b: Vec3, c: Vec3) -> [f32; 3] {
    let normal = (b - a).cross(c - a);
    let length = normal.length();
    if length > 0.0 { [normal.x, normal.y, normal.z].map(|part| (part / length) as f32) } else { [0.0, 0.0, 1.0] }
}

/// How KHR_texture_transform moves the places on a picture: the ways of u and v, and the origin.
fn texture_place(moved: &Json) -> Result<[[f64; 2]; 3], Error> {
    let offset = numbers(moved, "offset")?.unwrap_or([0.0; 2]);
    let [su, sv] = numbers(moved, "scale")?.unwrap_or([1.0; 2]);
    let (sin, cos) = moved.get("rotation").and_then(Json::as_number).unwrap_or(0.0).sin_cos();
    Ok([[cos * su, -sin * su], [sin * sv, cos * sv], offset])
}

/// The place that a node says itself: twelve of sixteen numbers, or a step, a turn and a scale.
fn own_place(node: &Json) -> Result<Matrix, Error> {
    if let Some(m) = numbers::<16>(node, "matrix")? {
        let axis = |i: usize| Vec3::new(m[i], m[i + 1], m[i + 2]);
        return Ok(Matrix { x: axis(0), y: axis(4), z: axis(8), origin: axis(12) });
    }
    let [x, y, z] = numbers(node, "translation")?.unwrap_or([0.0; 3]);
    let origin = Vec3::new(x, y, z);
    let [a, b, c] = numbers(node, "scale")?.unwrap_or([1.0; 3]);
    let [x, y, z, w] = numbers(node, "rotation")?.unwrap_or([0.0, 0.0, 0.0, 1.0]);
    // The turn of a quaternion, which need not have the length 1 to the last digit
    let square = x * x + y * y + z * z + w * w;
    let s = if square > 0.0 { 2.0 / square } else { 0.0 };
    Ok(Matrix {
        x: Vec3::new(1.0 - s * (y * y + z * z), s * (x * y + z * w), s * (x * z - y * w)) * a,
        y: Vec3::new(s * (x * y - z * w), 1.0 - s * (x * x + z * z), s * (y * z + x * w)) * b,
        z: Vec3::new(s * (x * z + y * w), s * (y * z - x * w), 1.0 - s * (x * x + y * y)) * c,
        origin,
    })
}
