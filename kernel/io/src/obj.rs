// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! OBJ files with their materials (MTL), after the appendix B1 "Object files" of Wavefront's Advanced Visualizer Manual:
//! points, normals and places on pictures as lists, and faces that name them by their numbers.

use crate::model::{Corners, Files, Picture, Unit, Welder};
use crate::text::{self, Words, count, decimal, number, one_line};
use crate::{Error, Look, Model, Triangles};
use num::{Matrix, Vec3};
use std::collections::BTreeMap;

/// The two texts of a model.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Obj {
    /// The OBJ file.
    pub object: Vec<u8>,
    /// The MTL file, for a model with looks; it goes beside the other one under the name that was given.
    pub materials: Option<Vec<u8>>,
}

/// The parts in a file, in millimetres where its numbers are in `unit`: the format does not say which one it is, nor which
/// way is up. `Model::placed` with [`Y_UP`](crate::model::Y_UP) turns a file with y up.
///
/// Each `o` begins a part, and each `g` in a file without `o`. Faces with more than three corners become triangles,
/// `usemtl` gives them looks, and `l` becomes lines. `files` finds the MTL files and the pictures that they name; without
/// one the looks have their names and are grey, and `Model::left_out` says so. Curves and free surfaces are left out as
/// well.
pub fn read(data: &[u8], unit: Unit, files: &Files) -> Result<Model, Error> {
    let mut reader = Reader { files, has_objects: false, ..Reader::new(files) };
    // Only a file without "o" is divided by its groups
    let mut words = Words::new(data);
    while words.at < data.len() && !reader.has_objects {
        reader.has_objects = matches!(words.line(), [b'o', b' ' | b'\t', ..]);
    }
    let mut words = Words::new(data);
    while words.at < data.len() {
        // A backslash at the end of a line says that the next one goes on
        let start = words.at;
        let line = words.line();
        if line.ends_with(b"\\") {
            let mut whole = Vec::new();
            let mut line = line;
            while let Some(part) = line.strip_suffix(b"\\") {
                whole.extend_from_slice(part);
                whole.push(b' ');
                line = if words.at < data.len() { words.line() } else { b"" };
            }
            whole.extend_from_slice(line);
            reader.line(&whole, unit).map_err(|what| text::error_at(data, start, what))?;
        } else {
            reader.line(line, unit).map_err(|what| text::error_at(data, start, what))?;
        }
    }
    reader.finish()
}

struct Reader<'a> {
    files: &'a Files<'a>,
    has_objects: bool,
    points: Vec<Vec3>,
    colours: Vec<Option<[u8; 4]>>,
    places: Vec<[f32; 2]>,
    normals: Vec<[f32; 3]>,
    model: Model,
    /// The names of the looks with their numbers.
    looks: BTreeMap<String, u32>,
    look: Option<u32>,
    /// The part that is being read; its points are those of the file.
    part: Triangles,
    corners: Corners,
    ring: Vec<[u32; 3]>,
    around: Vec<Vec3>,
}

/// Stands for a corner without a normal or a place on a picture.
const NONE: u32 = u32::MAX;

impl<'a> Reader<'a> {
    fn new(files: &'a Files<'a>) -> Reader<'a> {
        Reader {
            files,
            has_objects: false,
            points: Vec::new(),
            colours: Vec::new(),
            places: Vec::new(),
            normals: Vec::new(),
            model: Model::default(),
            looks: BTreeMap::new(),
            look: None,
            part: Triangles::default(),
            corners: Corners::default(),
            ring: Vec::new(),
            around: Vec::new(),
        }
    }

    fn line(&mut self, line: &[u8], unit: Unit) -> Result<(), String> {
        let mut words = Words::new(line);
        let Some(word) = words.next() else { return Ok(()) };
        let rest = line[words.at..].trim_ascii();
        match word {
            b"v" => {
                let mut values = [0.0; 7];
                let mut found = 0;
                while let Some(word) = words.next().filter(|word| !word.starts_with(b"#")) {
                    let value = number(word).ok_or("a point with something that is no number")?;
                    *values.get_mut(found).ok_or("a point with more than seven numbers")? = value;
                    found += 1;
                }
                if found < 3 {
                    return Err("a point with fewer than three numbers".into());
                }
                let point = Vec3::new(values[0], values[1], values[2]) * unit.size();
                if !point.is_finite() {
                    return Err("a point that is too far away".into());
                }
                self.points.push(point);
                // Some programs write the colour of the point behind its place
                let colour = match found {
                    6 => Some([values[3], values[4], values[5]]),
                    7 => Some([values[4], values[5], values[6]]),
                    _ => None,
                };
                if colour.is_some() {
                    self.colours.resize(self.points.len() - 1, None);
                    self.colours.push(colour.map(|rgb| {
                        let byte = |part: f64| (part.clamp(0.0, 1.0) * 255.0).round() as u8;
                        [byte(rgb[0]), byte(rgb[1]), byte(rgb[2]), 255]
                    }));
                }
            }
            b"vn" => {
                let mut normal = [0.0; 3];
                for value in &mut normal {
                    *value = words.number().ok_or("a normal without three numbers")? as f32;
                }
                self.normals.push(normal);
            }
            b"vt" => {
                let u = words.number().ok_or("a place on a picture without a number")? as f32;
                self.places.push([u, words.number().unwrap_or(0.0) as f32]);
            }
            b"f" | b"fo" => self.face(&mut words)?,
            b"l" => {
                let mut line = Vec::new();
                while let Some(word) = words.next() {
                    let first = word.split(|&b| b == b'/').next().unwrap_or_default();
                    line.push(index(first, self.points.len()).ok_or("a line names a point that is not there")?);
                }
                if line.len() < 2 {
                    return Err("a line with fewer than two points".into());
                }
                self.part.lines.push(line);
            }
            b"o" => self.next_part(rest),
            b"g" if !self.has_objects => self.next_part(rest),
            b"usemtl" => {
                let name = text::text(rest);
                let number = self.model.looks.len() as u32;
                let look = *self.looks.entry(name.clone()).or_insert(number);
                if look == number {
                    self.model.looks.push(Look::plain(&name, [200, 200, 200, 255]));
                    self.model.leave_out(format!("the material \"{name}\", which no MTL file describes"));
                }
                self.look = Some(look);
            }
            b"mtllib" => {
                // Several names stand in one line, but many programs write one with spaces in it
                let whole = text::text(rest);
                let names: Vec<&str> =
                    if (self.files)(&whole).is_some() { vec![&whole] } else { whole.split_whitespace().collect() };
                for name in names {
                    match (self.files)(name) {
                        Some(data) => {
                            let found = materials(&data, self.files).map_err(|error| format!("{name}: {error}"))?;
                            for (look, picture) in found {
                                let number = self.model.looks.len();
                                self.looks.entry(look.color.name.clone()).or_insert(number as u32);
                                self.model.looks.push(look);
                                self.model.pictures.extend(picture.map(|(name, data)| Picture {
                                    look: number,
                                    name,
                                    data,
                                }));
                            }
                        }
                        None => self
                            .model
                            .leave_out(format!("the file \"{name}\" with the materials, which is not at hand")),
                    }
                }
            }
            b"p" => self.model.leave_out("single points"),
            b"vp" | b"cstype" | b"deg" | b"bmat" | b"step" | b"curv" | b"curv2" | b"surf" | b"parm" | b"trim"
            | b"hole" | b"scrv" | b"sp" | b"end" | b"con" => self.model.leave_out("curves and free surfaces"),
            _ if word.starts_with(b"#") => {}
            // Smoothing, levels of detail and how a picture is made say nothing about the shape
            b"g" | b"s" | b"mg" | b"lod" | b"bevel" | b"c_interp" | b"d_interp" | b"usemap" | b"maplib"
            | b"shadow_obj" | b"trace_obj" | b"ctech" | b"stech" => {}
            _ => {
                return Err(format!(
                    "{:?} begins no line of an OBJ file",
                    text::text(word).chars().take(20).collect::<String>()
                ));
            }
        }
        Ok(())
    }

    fn face(&mut self, words: &mut Words) -> Result<(), String> {
        self.ring.clear();
        while let Some(word) = words.next().filter(|word| !word.starts_with(b"#")) {
            let mut parts = word.split(|&b| b == b'/');
            let point = index(parts.next().unwrap_or_default(), self.points.len());
            let mut other = |count: usize, what: &str| match parts.next() {
                None | Some(b"") => Ok(NONE),
                Some(word) => index(word, count).ok_or_else(|| format!("a face names a {what} that is not there")),
            };
            let place = other(self.places.len(), "place on a picture")?;
            let normal = other(self.normals.len(), "normal")?;
            self.ring.push([point.ok_or("a face names a point that is not there")?, place, normal]);
        }
        self.around.clear();
        self.around.extend(self.ring.iter().map(|corner| self.points[corner[0] as usize]));
        self.corners.cut(&self.around)?;
        let has = |i: usize| self.ring.iter().all(|corner| corner[i] != NONE);
        let (has_places, has_normals, part) = (has(1), has(2), &mut self.part);
        // A list begins with the first face that has something for it; those before it get nothing
        let before = part.triangles.len();
        if has_places {
            part.places.resize(before, [[0.0; 2]; 3]);
        }
        if has_normals {
            part.normals.resize(before, [[0.0; 3]; 3]);
        }
        if self.look.is_some() {
            part.looks.resize(before, None);
        }
        for triangle in &self.corners.triangles {
            let corners = triangle.map(|i| self.ring[i as usize]);
            part.triangles.push(corners.map(|corner| corner[0]));
            if has_places {
                part.places.push(corners.map(|corner| self.places[corner[1] as usize]));
            }
            if has_normals {
                part.normals.push(corners.map(|corner| self.normals[corner[2] as usize]));
            }
            if self.look.is_some() {
                part.looks.push(self.look);
            }
        }
        Ok(())
    }

    /// Ends the part of now, and begins one with this name.
    fn next_part(&mut self, name: &[u8]) {
        let mut part = std::mem::replace(&mut self.part, Triangles { name: text::text(name), ..Triangles::default() });
        if part.triangles.is_empty() && part.lines.is_empty() {
            return;
        }
        let count = part.triangles.len();
        let corner_normal = |points: [Vec3; 3]| {
            let n = (points[1] - points[0]).cross(points[2] - points[0]).unit().unwrap_or(Vec3::Z);
            [[n.x as f32, n.y as f32, n.z as f32]; 3]
        };
        if !part.normals.is_empty() {
            part.normals.resize(count, [[0.0; 3]; 3]);
            // Where the file has none the flat triangle has one
            for (normals, corners) in part.normals.iter_mut().zip(&part.triangles) {
                if *normals == [[0.0; 3]; 3] {
                    *normals = corner_normal(corners.map(|corner| self.points[corner as usize]));
                }
            }
        }
        if !part.places.is_empty() {
            part.places.resize(count, [[0.0; 2]; 3]);
        }
        if !part.looks.is_empty() {
            part.looks.resize(count, None);
        }
        // One look for all is the look of the part
        if let Some(first) = part.looks.first().copied().flatten()
            && part.looks.iter().all(|look| *look == Some(first))
        {
            part.look = Some(first as usize);
            part.looks.clear();
        }
        if !self.colours.is_empty() {
            self.colours.resize(self.points.len(), None);
            let named = part.triangles.iter().flatten().any(|&corner| self.colours[corner as usize].is_some());
            if named {
                let colour = |corner: u32| self.colours[corner as usize].unwrap_or([255; 4]);
                part.colours = part.triangles.iter().map(|corners| corners.map(colour)).collect();
            }
        }
        // Its own points, in the order in which its triangles name them
        let (low, high) = part
            .triangles
            .iter()
            .flatten()
            .chain(part.lines.iter().flatten())
            .fold((u32::MAX, 0), |(low, high), &corner| (low.min(corner), high.max(corner)));
        let mut numbers = vec![NONE; (high - low) as usize + 1];
        let points = &mut part.points;
        for corner in part.triangles.iter_mut().flatten().chain(part.lines.iter_mut().flatten()) {
            let number = &mut numbers[(*corner - low) as usize];
            if *number == NONE {
                *number = points.len() as u32;
                points.push(self.points[*corner as usize]);
            }
            *corner = *number;
        }
        self.model.add(part, None);
    }

    fn finish(mut self) -> Result<Model, Error> {
        self.next_part(b"");
        if self.model.items.is_empty() {
            return Err(Error::new("the OBJ file", "it has no faces"));
        }
        self.model.name.clone_from(&self.model.parts[0].name);
        // Large numbers can make places without an end
        if !self.model.items.is_empty() {
            self.model.check()?;
        }
        Ok(self.model)
    }
}

/// The number of an entry in a list, counted from 1 as the format does, or from the end below 0.
fn index(word: &[u8], count: usize) -> Option<u32> {
    let place = match word.strip_prefix(b"-") {
        Some(word) => count.checked_sub(text::whole(word).filter(|&back| back > 0)?)?,
        None => text::whole(word)?.checked_sub(1)?,
    };
    if place < count { u32::try_from(place).ok().filter(|&place| place != NONE) } else { None }
}

type Material = (Look, Option<(String, Vec<u8>)>);

/// The materials of an MTL file, each with the picture on it. The values of glTF count where a program wrote them (`Pm`,
/// `Pr`); otherwise the sharpness of the highlight says how rough it is.
fn materials(data: &[u8], files: &Files) -> Result<Vec<Material>, Error> {
    let mut all: Vec<Material> = Vec::new();
    let mut words = Words::new(data);
    while words.at < data.len() {
        let start = words.at;
        let line = words.line();
        let mut words = Words::new(line);
        let Some(word) = words.next() else { continue };
        let rest = line[words.at..].trim_ascii();
        if word == b"newmtl" {
            all.push((Look::plain(&text::text(rest), [200, 200, 200, 255]), None));
            continue;
        }
        let Some((look, picture)) = all.last_mut() else { continue };
        let mut value = || {
            let value = words.number().filter(|value| value.is_finite());
            value.ok_or_else(|| text::error_at(data, start, "a value of a material that is no number"))
        };
        match word {
            // The colour can also be given as a spectrum or in another space, which no program for shapes writes
            b"Kd" if rest.first().is_some_and(|b| !b.is_ascii_alphabetic()) => {
                let red = value()?.clamp(0.0, 1.0);
                // Green and blue are those of red where they are missing
                let green = value().unwrap_or(red).clamp(0.0, 1.0);
                look.color.rgb = [red, green, value().unwrap_or(green).clamp(0.0, 1.0)];
            }
            b"d" if rest.first().is_some_and(|b| *b != b'-') => look.color.opacity = value()?.clamp(0.0, 1.0),
            b"Tr" => look.color.opacity = 1.0 - value()?.clamp(0.0, 1.0),
            b"Pm" => look.metalness = value()?.clamp(0.0, 1.0),
            b"Pr" => look.roughness = value()?.clamp(0.0, 1.0),
            // The width of the highlight after Walter and others, Microfacet Models for Refraction, 2007
            b"Ns" => look.roughness = (2.0 / (value()?.max(0.0) + 2.0)).powf(0.25),
            b"map_Kd" => {
                // Options with their values can stand before the name, which can have spaces itself
                let mut name = text::text(rest);
                while name.starts_with('-') {
                    let mut parts = name.splitn(2, char::is_whitespace);
                    parts.next();
                    let rest = parts.next().unwrap_or_default().trim_start();
                    let is_value = |word: &str| word.parse::<f64>().is_ok() || word == "on" || word == "off";
                    let mut rest = rest;
                    while let Some((word, behind)) =
                        rest.split_once(char::is_whitespace).filter(|(word, _)| is_value(word))
                    {
                        let _ = word;
                        rest = behind.trim_start();
                    }
                    name = rest.to_string();
                }
                let data = files(&name).unwrap_or_default();
                *picture = Some((name, data));
            }
            _ => {}
        }
    }
    Ok(all)
}

/// A model with every part at its place as an `o` with its name, lengths in `unit`, and a file with the materials where the
/// model has looks. `materials` is the name that this second file will have. In the names of looks `_` stands for a space,
/// because a space ends a name in these files. Points are written to a millionth of a
/// millimetre, normals and places on pictures to six decimals. Pictures are named; whoever writes the files puts them
/// beside.
pub fn write(model: &Model, unit: Unit, materials: &str) -> Result<Obj, Error> {
    model.check()?;
    let names = look_names(model);
    let mut out = Vec::new();
    let mut remark = |text: String| out.extend_from_slice(format!("{text}\n").as_bytes());
    remark(format!("# {}", one_line(&format!("{} {} units={}", model.program, model.name, unit.short()))));
    if !model.looks.is_empty() {
        let name = one_line(materials);
        if name.is_empty() {
            return Err(Error::new(&model.name, "the file with the materials needs a name"));
        }
        remark(format!("mtllib {name}"));
    }
    // All numbers of the format begin with 1
    let (mut points, mut normals, mut places) = (1, 1, 1);
    for item in &model.items {
        let part = &model.parts[item.part];
        let place = item.place.unwrap_or(Matrix::IDENTITY);
        let mirrored = place.determinant() < 0.0;
        out.extend_from_slice(format!("o {}\n", one_line(&item.name)).as_bytes());
        let colours = part.point_colours();
        for (i, p) in part.points.iter().enumerate() {
            let p = place.point(*p) / unit.size();
            out.push(b'v');
            for value in [p.x, p.y, p.z] {
                out.push(b' ');
                decimal(&mut out, value, unit.decimals());
            }
            if let Some(colours) = &colours {
                for part in &colours[i][..3] {
                    out.push(b' ');
                    decimal(&mut out, f64::from(*part) / 255.0, 6);
                }
            }
            out.push(b'\n');
        }
        // Each normal and each place on a picture once
        let turn = Turn::new(&place);
        let mut welder = Welder::default();
        let normal_numbers: Vec<[u32; 3]> =
            part.normals.iter().map(|three| three.map(|normal| welder.add(rounded(turn.normal(normal))))).collect();
        list(&mut out, b"vn", &welder.points, 3);
        let own_normals = welder.points.len();
        let mut welder = Welder::default();
        let flat = |[u, v]: [f32; 2]| rounded(Vec3::new(f64::from(u), f64::from(v), 0.0));
        let place_numbers: Vec<[u32; 3]> =
            part.places.iter().map(|three| three.map(|place| welder.add(flat(place)))).collect();
        list(&mut out, b"vt", &welder.points, 2);
        let own_places = welder.points.len();
        let mut look = None;
        for (i, corners) in part.triangles.iter().enumerate() {
            let now = part.look_at(i);
            if now != look
                && let Some(now) = now
            {
                out.extend_from_slice(format!("usemtl {}\n", names[now]).as_bytes());
                look = Some(now);
            }
            out.push(b'f');
            for k in if mirrored { [0, 2, 1] } else { [0, 1, 2] } {
                out.push(b' ');
                count(&mut out, corners[k] as usize + points);
                let place = place_numbers.get(i).map(|numbers| numbers[k] as usize + places);
                let normal = normal_numbers.get(i).map(|numbers| numbers[k] as usize + normals);
                if place.is_some() || normal.is_some() {
                    out.push(b'/');
                }
                if let Some(place) = place {
                    count(&mut out, place);
                }
                if let Some(normal) = normal {
                    out.push(b'/');
                    count(&mut out, normal);
                }
            }
            out.push(b'\n');
        }
        for line in &part.lines {
            out.push(b'l');
            for point in line {
                out.push(b' ');
                count(&mut out, *point as usize + points);
            }
            out.push(b'\n');
        }
        points += part.points.len();
        normals += own_normals;
        places += own_places;
    }
    let materials = (!model.looks.is_empty()).then(|| material_text(model, &names));
    Ok(Obj { object: out, materials })
}

/// How normals turn when a body goes to its place.
pub(crate) struct Turn {
    columns: [Vec3; 3],
}

impl Turn {
    pub fn new(place: &Matrix) -> Turn {
        // A normal is square to two directions in the surface, so it goes with the cross products of the axes. For a mirror
        // they point inwards, which the sign puts right
        let Matrix { x, y, z, .. } = *place;
        let sign = if place.determinant() < 0.0 { -1.0 } else { 1.0 };
        Turn { columns: [y.cross(z) * sign, z.cross(x) * sign, x.cross(y) * sign] }
    }

    pub fn normal(&self, [x, y, z]: [f32; 3]) -> Vec3 {
        let [a, b, c] = self.columns;
        let normal = a * f64::from(x) + b * f64::from(y) + c * f64::from(z);
        normal.unit().unwrap_or(Vec3::ZERO)
    }
}

/// As it is written, so that what looks alike in the file is there once.
fn rounded(p: Vec3) -> Vec3 {
    let round = |x: f64| (x * 1e6).round() / 1e6;
    Vec3::new(round(p.x), round(p.y), round(p.z))
}

fn list(out: &mut Vec<u8>, word: &[u8], values: &[Vec3], count: usize) {
    for v in values {
        out.extend_from_slice(word);
        for value in &[v.x, v.y, v.z][..count] {
            out.push(b' ');
            decimal(out, *value, 6);
        }
        out.push(b'\n');
    }
}

/// The names of the looks without spaces, each one once.
fn look_names(model: &Model) -> Vec<String> {
    let mut names: Vec<String> = Vec::with_capacity(model.looks.len());
    for (i, look) in model.looks.iter().enumerate() {
        let name: String =
            one_line(&look.color.name).chars().map(|c| if c.is_whitespace() { '_' } else { c }).collect();
        let name = if name.is_empty() || name.starts_with('#') { format!("look{name}") } else { name };
        names.push(if names.contains(&name) { format!("{name}_{}", i + 1) } else { name });
    }
    names
}

fn material_text(model: &Model, names: &[String]) -> Vec<u8> {
    let mut out = Vec::new();
    for (i, (look, name)) in model.looks.iter().zip(names).enumerate() {
        out.extend_from_slice(format!("newmtl {name}\n").as_bytes());
        // The light of a highlight has the width that belongs to the roughness, the other way round than in `materials`
        let sharp = (2.0 / look.roughness.clamp(0.01, 1.0).powi(4) - 2.0).clamp(0.0, 1000.0);
        let [r, g, b] = look.color.rgb;
        for (word, values) in [
            ("Kd", vec![r, g, b]),
            ("Ns", vec![sharp]),
            ("d", vec![look.color.opacity]),
            ("Pm", vec![look.metalness]),
            ("Pr", vec![look.roughness]),
        ] {
            out.extend_from_slice(word.as_bytes());
            for value in values {
                out.push(b' ');
                decimal(&mut out, value, 6);
            }
            out.push(b'\n');
        }
        if let Some(picture) = model.pictures.iter().find(|picture| picture.look == i) {
            out.extend_from_slice(format!("map_Kd {}\n", one_line(&picture.name)).as_bytes());
        }
        out.push(b'\n');
    }
    out
}
